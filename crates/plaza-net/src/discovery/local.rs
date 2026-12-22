// SPDX-License-Identifier: AGPL-3.0-only
//! Signed LAN announcements over UDP broadcast and multicast.

use std::collections::HashMap;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use plaza_proto::ids::DeviceId;
use plaza_proto::keys::SecretKey;
use plaza_proto::sign::{self, Context};
use plaza_proto::v1;
use prost::Message;
use socket2::{Domain, Protocol, Socket, Type};
use tokio::net::UdpSocket;
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use super::signed_announcement;
use crate::error::Result;
use crate::util::{lock, unix_now};

/// The first four bytes of every announcement packet: "PLZA".
pub const MAGIC: [u8; 4] = 0x504C_5A41_u32.to_be_bytes();
/// The largest accepted or sent packet, in bytes.
pub const MAX_PACKET: usize = 1400;
/// The time between announcements.
pub const ANNOUNCE_INTERVAL: Duration = Duration::from_secs(30);
/// How long a received announcement stays valid.
pub const ENTRY_TTL: Duration = Duration::from_secs(90);
/// The IPv6 multicast group of announcements.
pub const MULTICAST_V6: Ipv6Addr = Ipv6Addr::new(0xff12, 0, 0, 0, 0, 0, 0, 0x8384);

const RECV_BUF: usize = 1500;
const MAX_ENTRIES: usize = 4096;
const MAX_ADDRESSES: usize = 16;
const MAX_ADDRESS_LEN: usize = 128;
const MAX_CLOCK_SKEW_SECS: u64 = 600;

/// Supplies the current address strings of this node.
pub type AddressSource = Arc<dyn Fn() -> Vec<String> + Send + Sync>;

struct Entry {
    addresses: Vec<String>,
    instance_id: u64,
    timestamp: i64,
    seen: Instant,
}

struct Shared {
    own: DeviceId,
    cache: Mutex<HashMap<DeviceId, Entry>>,
    targets: Mutex<Vec<SocketAddr>>,
    rejected: AtomicU64,
    announce_now: Notify,
}

/// Announces this device on the LAN and caches verified announcements of others.
pub struct LocalDiscovery {
    shared: Arc<Shared>,
    port: u16,
    tasks: Vec<JoinHandle<()>>,
}

impl std::fmt::Debug for LocalDiscovery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalDiscovery")
            .field("port", &self.port)
            .finish_non_exhaustive()
    }
}

/// Encodes a signed announcement as a packet: the magic, then the encoded envelope.
pub fn encode_packet(signed: &v1::Signed) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(&signed.encode_to_vec());
    out
}

impl LocalDiscovery {
    /// Starts announcing to IPv4 broadcast and the IPv6 multicast group on `port`, and listens
    /// on `port`. Port 0 picks a free port, readable from [`Self::port`].
    ///
    /// Fails when no listening socket can be bound.
    // REQ-NET-003
    pub fn start(secret: &SecretKey, port: u16, addresses: AddressSource) -> Result<Self> {
        let targets = vec![
            SocketAddr::from((Ipv4Addr::BROADCAST, port)),
            SocketAddr::from((MULTICAST_V6, port)),
        ];
        Self::start_with_targets(secret, port, addresses, targets)
    }

    /// Like [`Self::start`] but announces only to `targets`, for tests and unusual networks.
    ///
    /// Fails when no listening socket can be bound.
    pub fn start_with_targets(
        secret: &SecretKey,
        port: u16,
        addresses: AddressSource,
        targets: Vec<SocketAddr>,
    ) -> Result<Self> {
        let v4 = bind_v4(port)?;
        let port = v4.local_addr()?.port();
        let v6 = match bind_v6(port) {
            Ok(s) => Some(s),
            Err(e) => {
                tracing::debug!(error = %e, "ipv6 local discovery unavailable");
                None
            }
        };
        let own = DeviceId::new(secret.public());
        let shared = Arc::new(Shared {
            own,
            cache: Mutex::new(HashMap::new()),
            targets: Mutex::new(targets),
            rejected: AtomicU64::new(0),
            announce_now: Notify::new(),
        });
        let v4 = Arc::new(v4);
        let v6 = v6.map(Arc::new);
        let mut tasks = vec![tokio::spawn(recv_loop(
            Arc::clone(&v4),
            Arc::clone(&shared),
        ))];
        if let Some(v6) = &v6 {
            tasks.push(tokio::spawn(recv_loop(Arc::clone(v6), Arc::clone(&shared))));
        }
        tasks.push(tokio::spawn(announce_loop(
            secret.clone(),
            addresses,
            Arc::clone(&shared),
            v4,
            v6,
        )));
        Ok(Self {
            shared,
            port,
            tasks,
        })
    }

    /// The UDP port this node listens on.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Adds a destination for announcements.
    pub fn add_target(&self, target: SocketAddr) {
        lock(&self.shared.targets).push(target);
    }

    /// Sends an announcement now instead of at the next interval.
    pub fn announce_now(&self) {
        self.shared.announce_now.notify_one();
    }

    /// The unexpired addresses learned for `device`, or an empty list.
    // REQ-NET-003
    pub fn lookup(&self, device: &DeviceId) -> Vec<String> {
        lock(&self.shared.cache)
            .get(device)
            .filter(|e| e.seen.elapsed() < ENTRY_TTL)
            .map(|e| e.addresses.clone())
            .unwrap_or_default()
    }

    /// How many received packets were dropped as invalid.
    pub fn rejected(&self) -> u64 {
        self.shared.rejected.load(Ordering::Relaxed)
    }
}

impl Drop for LocalDiscovery {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

impl Shared {
    fn reject(&self, why: &'static str) {
        self.rejected.fetch_add(1, Ordering::Relaxed);
        tracing::debug!(why, "dropped local announcement");
    }

    // REQ-NET-003
    fn ingest(&self, packet: &[u8]) {
        if packet.len() > MAX_PACKET {
            return self.reject("packet too large");
        }
        let Some(body) = packet.strip_prefix(MAGIC.as_slice()) else {
            return self.reject("bad magic");
        };
        let Ok(signed) = v1::Signed::decode(body) else {
            return self.reject("undecodable envelope");
        };
        let Ok((announcement, signer)) = sign::open::<v1::Announcement>(Context::Announce, &signed)
        else {
            return self.reject("bad signature");
        };
        if announcement.device != signer {
            return self.reject("signer is not the announced device");
        }
        let device = DeviceId::new(signer);
        if device == self.own {
            return;
        }
        if announcement.timestamp.abs_diff(unix_now()) > MAX_CLOCK_SKEW_SECS {
            return self.reject("timestamp out of range");
        }
        let addresses: Vec<String> = announcement
            .addresses
            .into_iter()
            .filter(|a| a.len() <= MAX_ADDRESS_LEN)
            .take(MAX_ADDRESSES)
            .collect();
        let mut cache = lock(&self.cache);
        if cache.len() >= MAX_ENTRIES && !cache.contains_key(&device) {
            cache.retain(|_, e| e.seen.elapsed() < ENTRY_TTL);
            if cache.len() >= MAX_ENTRIES {
                drop(cache);
                return self.reject("cache full");
            }
        }
        if let Some(old) = cache.get(&device)
            && old.instance_id == announcement.instance_id
            && old.timestamp > announcement.timestamp
        {
            drop(cache);
            return self.reject("stale replay");
        }
        cache.insert(
            device,
            Entry {
                addresses,
                instance_id: announcement.instance_id,
                timestamp: announcement.timestamp,
                seen: Instant::now(),
            },
        );
    }
}

fn bind_v4(port: u16) -> std::io::Result<UdpSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    #[cfg(unix)]
    socket.set_reuse_port(true)?;
    socket.set_broadcast(true)?;
    socket.set_nonblocking(true)?;
    socket.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)).into())?;
    UdpSocket::from_std(socket.into())
}

fn bind_v6(port: u16) -> std::io::Result<UdpSocket> {
    let socket = Socket::new(Domain::IPV6, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_only_v6(true)?;
    socket.set_reuse_address(true)?;
    #[cfg(unix)]
    socket.set_reuse_port(true)?;
    socket.set_nonblocking(true)?;
    socket.bind(&SocketAddr::from((Ipv6Addr::UNSPECIFIED, port)).into())?;
    if let Err(e) = socket.join_multicast_v6(&MULTICAST_V6, 0) {
        tracing::debug!(error = %e, "cannot join local discovery multicast group");
    }
    socket.set_multicast_loop_v6(true)?;
    UdpSocket::from_std(socket.into())
}

async fn recv_loop(socket: Arc<UdpSocket>, shared: Arc<Shared>) {
    let mut buf = [0u8; RECV_BUF];
    loop {
        match socket.recv_from(&mut buf).await {
            Ok((n, _from)) => {
                if let Some(packet) = buf.get(..n) {
                    shared.ingest(packet);
                }
            }
            Err(e) => {
                tracing::debug!(error = %e, "local discovery receive failed");
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
    }
}

async fn announce_loop(
    secret: SecretKey,
    addresses: AddressSource,
    shared: Arc<Shared>,
    v4: Arc<UdpSocket>,
    v6: Option<Arc<UdpSocket>>,
) {
    let instance_id: u64 = rand::random();
    loop {
        let packet = build_packet(&secret, &addresses, instance_id);
        let targets = lock(&shared.targets).clone();
        for target in targets {
            let socket = if target.is_ipv4() {
                Some(&v4)
            } else {
                v6.as_ref()
            };
            let Some(socket) = socket else { continue };
            if let Err(e) = socket.send_to(&packet, target).await {
                tracing::debug!(error = %e, "local announcement send failed");
            }
        }
        tokio::select! {
            () = tokio::time::sleep(ANNOUNCE_INTERVAL) => {}
            () = shared.announce_now.notified() => {}
        }
    }
}

fn build_packet(secret: &SecretKey, addresses: &AddressSource, instance_id: u64) -> Vec<u8> {
    let mut list = addresses();
    list.truncate(MAX_ADDRESSES);
    loop {
        let packet = encode_packet(&signed_announcement(secret, list.clone(), instance_id));
        if packet.len() <= MAX_PACKET || list.pop().is_none() {
            return packet;
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::indexing_slicing,
        clippy::panic,
        clippy::arithmetic_side_effects
    )]
    use super::*;

    const ADDR: &str = "192.0.2.7:4000";

    fn shared() -> Shared {
        Shared {
            own: DeviceId::new(SecretKey::from_seed([100; 32]).public()),
            cache: Mutex::new(HashMap::new()),
            targets: Mutex::new(Vec::new()),
            rejected: AtomicU64::new(0),
            announce_now: Notify::new(),
        }
    }

    fn announcement(device: &SecretKey, timestamp: i64, instance_id: u64) -> v1::Announcement {
        v1::Announcement {
            device: device.public().to_vec(),
            addresses: vec![ADDR.into()],
            instance_id,
            timestamp,
        }
    }

    fn packet(signer: &SecretKey, a: &v1::Announcement) -> Vec<u8> {
        encode_packet(&sign::sign_message(Context::Announce, signer, a))
    }

    fn lookup(shared: &Shared, key: &SecretKey) -> Vec<String> {
        lock(&shared.cache)
            .get(&DeviceId::new(key.public()))
            .map(|e| e.addresses.clone())
            .unwrap_or_default()
    }

    // verifies REQ-NET-003
    #[test]
    fn valid_announcement_is_cached() {
        let (shared, peer) = (shared(), SecretKey::from_seed([1; 32]));
        shared.ingest(&packet(&peer, &announcement(&peer, unix_now(), 1)));
        assert_eq!(lookup(&shared, &peer), vec![ADDR.to_string()]);
        assert_eq!(shared.rejected.load(Ordering::Relaxed), 0);
    }

    // verifies REQ-NET-003
    #[test]
    fn tampered_announcement_is_dropped_and_counted() {
        let (shared, peer) = (shared(), SecretKey::from_seed([1; 32]));
        let mut signed = sign::sign_message(
            Context::Announce,
            &peer,
            &announcement(&peer, unix_now(), 1),
        );
        let last = signed.body.len() - 1;
        signed.body[last] ^= 1;
        shared.ingest(&encode_packet(&signed));
        assert!(lookup(&shared, &peer).is_empty());
        assert_eq!(shared.rejected.load(Ordering::Relaxed), 1);
    }

    // verifies REQ-NET-003
    #[test]
    fn announcement_for_another_device_is_dropped() {
        let (shared, attacker, victim) = (
            shared(),
            SecretKey::from_seed([2; 32]),
            SecretKey::from_seed([3; 32]),
        );
        shared.ingest(&packet(&attacker, &announcement(&victim, unix_now(), 1)));
        assert!(lookup(&shared, &victim).is_empty());
        assert!(lookup(&shared, &attacker).is_empty());
        assert_eq!(shared.rejected.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn junk_oversized_and_skewed_packets_are_dropped() {
        let (shared, peer) = (shared(), SecretKey::from_seed([1; 32]));
        shared.ingest(b"not a packet");
        shared.ingest(&[0u8; MAX_PACKET + 1]);
        let skew = i64::try_from(MAX_CLOCK_SKEW_SECS).unwrap() + 60;
        shared.ingest(&packet(&peer, &announcement(&peer, unix_now() + skew, 1)));
        shared.ingest(&packet(&peer, &announcement(&peer, unix_now() - skew, 1)));
        assert!(lookup(&shared, &peer).is_empty());
        assert_eq!(shared.rejected.load(Ordering::Relaxed), 4);
    }

    #[test]
    fn own_announcement_is_ignored_and_replay_cannot_roll_back() {
        let shared = shared();
        let own = SecretKey::from_seed([100; 32]);
        shared.ingest(&packet(&own, &announcement(&own, unix_now(), 1)));
        assert!(lookup(&shared, &own).is_empty());
        assert_eq!(shared.rejected.load(Ordering::Relaxed), 0);

        let peer = SecretKey::from_seed([1; 32]);
        let now = unix_now();
        let mut newer = announcement(&peer, now, 5);
        newer.addresses = vec!["198.51.100.1:1".into()];
        shared.ingest(&packet(&peer, &newer));
        shared.ingest(&packet(&peer, &announcement(&peer, now - 10, 5)));
        assert_eq!(lookup(&shared, &peer), vec!["198.51.100.1:1".to_string()]);
        assert_eq!(shared.rejected.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn built_packets_fit_the_limit() {
        let secret = SecretKey::from_seed([1; 32]);
        let many: AddressSource = Arc::new(|| {
            (0..40)
                .map(|i| format!("203.0.113.{i}:{}", 40000 + i))
                .collect()
        });
        let packet = build_packet(&secret, &many, 1);
        assert!(packet.len() <= MAX_PACKET);
        assert_eq!(packet.get(..4), Some(MAGIC.as_slice()));
    }
}
