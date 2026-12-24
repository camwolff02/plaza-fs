// SPDX-License-Identifier: AGPL-3.0-only
//! The transport endpoint: one iroh endpoint per node, keyed by the device key.

use std::collections::BTreeSet;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use iroh::endpoint::{PortmapperConfig, RelayMode, presets};
use iroh::{Endpoint, RelayMap, RelayUrl, Watcher};
use plaza_proto::ids::DeviceId;
use plaza_proto::keys::SecretKey;
use tokio::sync::{Mutex, Semaphore, mpsc};
use tokio::task::JoinHandle;

use crate::addr::{endpoint_addr, local_addresses};
use crate::discovery::global;
use crate::discovery::local::{AddressSource, LocalDiscovery};
use crate::error::{NetError, Result};
use crate::util::lock;

pub use iroh::endpoint::{RecvStream, SendStream};

/// ALPN of the PXP sync protocol.
pub const ALPN_PXP: &[u8] = b"plaza/pxp/1";
/// ALPN of fleet administration.
pub const ALPN_FLEET: &[u8] = b"plaza/fleet/1";
/// ALPN of device linking.
pub const ALPN_LINK: &[u8] = b"plaza/link/1";
/// The default UDP port of local discovery.
pub const DEFAULT_DISCOVERY_PORT: u16 = 21029;

const GLOBAL_REANNOUNCE: Duration = Duration::from_secs(30 * 60);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
const ADDRESS_SETTLE: Duration = Duration::from_secs(2);
const MAX_PENDING_HANDSHAKES: usize = 128;
const INCOMING_QUEUE: usize = 64;

/// Which relay servers a node uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RelayChoice {
    /// No relay: direct connections only, and no traffic to any outside host.
    Disabled,
    /// The relay servers that iroh ships.
    Default,
    /// These relay server URLs.
    Custom(Vec<String>),
}

/// Settings of a [`Net`].
#[derive(Clone, Debug)]
pub struct NetConfig {
    /// The device key. The transport identity is derived from the same seed.
    pub secret: SecretKey,
    /// The UDP port of the transport; 0 picks any free port.
    pub bind_port: u16,
    /// The relay servers to use.
    pub relay: RelayChoice,
    /// Whether to announce on and listen to the LAN.
    pub local_discovery: bool,
    /// The UDP port of local discovery.
    pub discovery_port: u16,
    /// Global discovery server base URLs; empty means none is contacted.
    pub discovery_servers: Vec<String>,
}

impl NetConfig {
    /// A config for `secret` with default relays, local discovery on and no global servers.
    pub fn new(secret: SecretKey) -> Self {
        Self {
            secret,
            bind_port: 0,
            relay: RelayChoice::Default,
            local_discovery: true,
            discovery_port: DEFAULT_DISCOVERY_PORT,
            discovery_servers: Vec::new(),
        }
    }
}

/// An authenticated QUIC connection to one peer.
#[derive(Clone, Debug)]
pub struct Connection {
    inner: iroh::endpoint::Connection,
    remote: DeviceId,
}

impl Connection {
    fn new(inner: iroh::endpoint::Connection) -> Self {
        let remote = DeviceId::new(*inner.remote_id().as_bytes());
        Self { inner, remote }
    }

    /// Opens a bidirectional stream; the peer sees it once data is written.
    ///
    /// Fails when the connection is closed.
    pub async fn open_bi(&self) -> Result<(SendStream, RecvStream)> {
        self.inner
            .open_bi()
            .await
            .map_err(|e| NetError::Stream(e.to_string()))
    }

    /// Waits for the peer to open a bidirectional stream.
    ///
    /// Fails when the connection is closed.
    pub async fn accept_bi(&self) -> Result<(SendStream, RecvStream)> {
        self.inner
            .accept_bi()
            .await
            .map_err(|e| NetError::Stream(e.to_string()))
    }

    /// The device that the TLS handshake authenticated.
    pub fn remote(&self) -> DeviceId {
        self.remote
    }

    /// The ALPN that was negotiated.
    pub fn alpn(&self) -> &[u8] {
        self.inner.alpn()
    }

    /// Closes the connection with `reason`.
    pub fn close(&self, reason: &str) {
        self.inner.close(0u8.into(), reason.as_bytes());
    }
}

/// An accepted connection.
#[derive(Debug)]
pub struct Incoming {
    /// The negotiated ALPN.
    pub alpn: Vec<u8>,
    /// The TLS-authenticated remote device.
    pub remote: DeviceId,
    /// The connection.
    pub connection: Connection,
}

struct Inner {
    endpoint: Endpoint,
    device: DeviceId,
    secret: SecretKey,
    servers: Vec<String>,
    relays: RelayMap,
    local: Option<LocalDiscovery>,
    incoming: Mutex<mpsc::Receiver<Incoming>>,
    tasks: std::sync::Mutex<Vec<JoinHandle<()>>>,
}

impl Drop for Inner {
    fn drop(&mut self) {
        for task in lock(&self.tasks).iter() {
            task.abort();
        }
    }
}

/// One node's network presence: the QUIC endpoint plus discovery. Cloning shares it.
#[derive(Clone)]
pub struct Net {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for Net {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Net")
            .field("device", &self.inner.device)
            .finish_non_exhaustive()
    }
}

fn relay_mode(choice: &RelayChoice) -> Result<RelayMode> {
    match choice {
        RelayChoice::Disabled => Ok(RelayMode::Disabled),
        RelayChoice::Default => Ok(RelayMode::Default),
        RelayChoice::Custom(urls) => {
            if urls.is_empty() {
                return Err(NetError::Config("custom relay list is empty".into()));
            }
            let parsed = urls
                .iter()
                .map(|u| {
                    u.parse::<RelayUrl>()
                        .map_err(|e| NetError::Config(format!("relay url {u}: {e}")))
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(RelayMode::custom(parsed))
        }
    }
}

impl Net {
    /// Binds the endpoint and starts accepting, discovery and re-announcing.
    ///
    /// Fails on a bad config, when the socket cannot be bound, or when local discovery cannot
    /// listen. Only the configured relays and discovery servers are ever contacted.
    // REQ-NET-001, REQ-NET-002, REQ-SEC-001
    pub async fn bind(cfg: NetConfig) -> Result<Self> {
        let mode = relay_mode(&cfg.relay)?;
        let relays = mode.relay_map();
        let relay_enabled = cfg.relay != RelayChoice::Disabled;
        let device = DeviceId::new(cfg.secret.public());
        let mut builder = Endpoint::builder(presets::Minimal)
            .secret_key(iroh::SecretKey::from_bytes(&cfg.secret.seed()))
            .alpns(vec![
                ALPN_PXP.to_vec(),
                ALPN_FLEET.to_vec(),
                ALPN_LINK.to_vec(),
            ])
            .relay_mode(mode);
        if !relay_enabled {
            builder = builder.portmapper_config(PortmapperConfig::Disabled);
        }
        if cfg.bind_port != 0 {
            builder = builder
                .clear_ip_transports()
                .bind_addr(SocketAddr::from(([0, 0, 0, 0], cfg.bind_port)))
                .map_err(|e| NetError::Bind(e.to_string()))?
                .bind_addr(SocketAddr::from(([0u16; 8], cfg.bind_port)))
                .map_err(|e| NetError::Bind(e.to_string()))?;
        }
        let endpoint = builder
            .bind()
            .await
            .map_err(|e| NetError::Bind(e.to_string()))?;
        if endpoint.id().as_bytes() != device.as_bytes() {
            return Err(NetError::KeyMismatch);
        }

        let source: AddressSource = {
            let ep = endpoint.clone();
            Arc::new(move || local_addresses(&ep))
        };
        let local = if cfg.local_discovery {
            Some(LocalDiscovery::start(
                &cfg.secret,
                cfg.discovery_port,
                Arc::clone(&source),
            )?)
        } else {
            None
        };

        let (tx, rx) = mpsc::channel(INCOMING_QUEUE);
        let mut tasks = vec![tokio::spawn(accept_loop(endpoint.clone(), tx))];
        if !cfg.discovery_servers.is_empty() {
            tasks.push(tokio::spawn(global_loop(
                cfg.secret.clone(),
                cfg.discovery_servers.clone(),
                source,
                endpoint.clone(),
            )));
        }
        Ok(Self {
            inner: Arc::new(Inner {
                endpoint,
                device,
                secret: cfg.secret,
                servers: cfg.discovery_servers,
                relays,
                local,
                incoming: Mutex::new(rx),
                tasks: std::sync::Mutex::new(tasks),
            }),
        })
    }

    /// This node's device id; equal to the transport endpoint id.
    pub fn device_id(&self) -> DeviceId {
        self.inner.device
    }

    /// The addresses peers can dial: `ip:port` for direct, `relay:<url>` for a relay.
    pub fn addresses(&self) -> Vec<String> {
        local_addresses(&self.inner.endpoint)
    }

    /// The local discovery handle, when local discovery is on.
    pub fn local_discovery(&self) -> Option<&LocalDiscovery> {
        self.inner.local.as_ref()
    }

    /// Connects to `device` on `alpn`, using `hints` plus addresses from local discovery. When
    /// both are empty the configured global servers are asked.
    ///
    /// Fails when there is no address, when the peer does not prove it is `device`, or on timeout.
    // REQ-NET-001, REQ-SEC-001
    pub async fn connect(
        &self,
        device: DeviceId,
        hints: &[String],
        alpn: &[u8],
    ) -> Result<Connection> {
        let mut addresses: BTreeSet<String> = hints.iter().cloned().collect();
        if let Some(local) = &self.inner.local {
            addresses.extend(local.lookup(&device));
        }
        if addresses.is_empty() {
            for server in &self.inner.servers {
                match global::lookup(server, device).await {
                    Ok(found) => addresses.extend(found),
                    Err(e) => tracing::debug!(error = %e, "global lookup failed"),
                }
            }
        }
        if addresses.is_empty() {
            return Err(NetError::NoAddress(device));
        }
        let addresses: Vec<String> = addresses.into_iter().collect();
        let target = endpoint_addr(device, &addresses, &self.inner.relays)?;
        if target.is_empty() {
            return Err(NetError::NoAddress(device));
        }
        let connecting =
            tokio::time::timeout(CONNECT_TIMEOUT, self.inner.endpoint.connect(target, alpn)).await;
        match connecting {
            Ok(Ok(conn)) => Ok(Connection::new(conn)),
            Ok(Err(e)) => Err(NetError::Connect {
                device,
                reason: e.to_string(),
            }),
            Err(_) => Err(NetError::Timeout { what: "connect" }),
        }
    }

    /// The next accepted connection, or `None` once the node is closed.
    pub async fn accept(&self) -> Option<Incoming> {
        self.inner.incoming.lock().await.recv().await
    }

    /// Closes the endpoint and stops background work.
    pub async fn close(&self) {
        for task in lock(&self.inner.tasks).iter() {
            task.abort();
        }
        self.inner.endpoint.close().await;
    }

    /// The device key this node was bound with.
    pub fn secret(&self) -> &SecretKey {
        &self.inner.secret
    }
}

async fn accept_loop(endpoint: Endpoint, tx: mpsc::Sender<Incoming>) {
    let slots = Arc::new(Semaphore::new(MAX_PENDING_HANDSHAKES));
    while let Some(incoming) = endpoint.accept().await {
        let Ok(permit) = Arc::clone(&slots).try_acquire_owned() else {
            incoming.refuse();
            continue;
        };
        let accepting = match incoming.accept() {
            Ok(a) => a,
            Err(e) => {
                tracing::debug!(error = %e, "incoming connection rejected");
                continue;
            }
        };
        let tx = tx.clone();
        tokio::spawn(async move {
            let _permit = permit;
            match tokio::time::timeout(HANDSHAKE_TIMEOUT, accepting).await {
                Ok(Ok(conn)) => {
                    let alpn = conn.alpn().to_vec();
                    let connection = Connection::new(conn);
                    let remote = connection.remote();
                    // A closed receiver means the node is closing; dropping the connection is right.
                    let _ = tx
                        .send(Incoming {
                            alpn,
                            remote,
                            connection,
                        })
                        .await;
                }
                Ok(Err(e)) => tracing::debug!(error = %e, "incoming handshake failed"),
                Err(_) => tracing::debug!("incoming handshake timed out"),
            }
        });
    }
}

// REQ-NET-004
async fn global_loop(
    secret: SecretKey,
    servers: Vec<String>,
    source: AddressSource,
    endpoint: Endpoint,
) {
    let mut watch = endpoint.watch_addr();
    loop {
        let addresses = source();
        if !addresses.is_empty() {
            for server in &servers {
                if let Err(e) = global::announce(server, &secret, &addresses).await {
                    tracing::debug!(error = %e, "global announce failed");
                }
            }
        }
        tokio::select! {
            () = tokio::time::sleep(GLOBAL_REANNOUNCE) => {}
            changed = watch.updated() => {
                if changed.is_ok() {
                    tokio::time::sleep(ADDRESS_SETTLE).await;
                } else {
                    tokio::time::sleep(GLOBAL_REANNOUNCE).await;
                }
            }
        }
    }
}
