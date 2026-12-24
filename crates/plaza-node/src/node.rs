// SPDX-License-Identifier: AGPL-3.0-only
//! The `Node`: one Plaza installation with its store, network, folders and sessions.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, RwLock};
use std::time::{Duration, Instant};

use plaza_net::{DEFAULT_DISCOVERY_PORT, Net, NetConfig, RelayChoice};
use plaza_proto::ids::{DeviceId, FolderId, OpId, PersonaId};
use plaza_proto::keys::SecretKey;
use plaza_store::{DeviceRecord, Store};
use tokio::sync::{broadcast, watch};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::api::{DeviceSummary, System};
use crate::config::{NodeConfig, RelaySetting};
use crate::error::{NodeError, Result};
use crate::folders::FolderRt;
use crate::identity::{self, Persona};
use crate::link::IssuedLink;
use crate::session::Peer;
use crate::telemetry::{Event, Telemetry, unix_now};
use crate::update;

/// File name of the index database in the state directory.
pub const STORE_FILE: &str = "index.redb";
/// The longest wait of an events long poll.
pub const MAX_EVENT_WAIT: Duration = Duration::from_secs(60);
const SIGNAL_QUEUE: usize = 256;
const RECENT_ERRORS: usize = 20;
const TELEMETRY_EVENTS: usize = 100;

/// Settings of a node that are not in its config file.
#[derive(Clone, Debug)]
pub struct NodeOptions {
    /// The telemetry ring to use, for example the one the logging layer writes to.
    pub telemetry: Option<Telemetry>,
    /// The UDP port of local discovery.
    pub discovery_port: u16,
}

impl Default for NodeOptions {
    fn default() -> Self {
        Self {
            telemetry: None,
            discovery_port: DEFAULT_DISCOVERY_PORT,
        }
    }
}

/// A change that sessions and loops react to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Signal {
    LocalIndex(FolderId),
    Acl(FolderId),
    Folders,
    Identity,
}

pub(crate) struct NodeInner {
    pub(crate) state_dir: PathBuf,
    pub(crate) config: Mutex<NodeConfig>,
    pub(crate) opts: NodeOptions,
    pub(crate) store: Store,
    pub(crate) telemetry: Telemetry,
    pub(crate) device_sk: SecretKey,
    pub(crate) device: DeviceId,
    pub(crate) persona: RwLock<Persona>,
    pub(crate) net: OnceLock<Net>,
    pub(crate) folders: Mutex<BTreeMap<FolderId, Arc<FolderRt>>>,
    pub(crate) peers: Mutex<HashMap<DeviceId, Arc<Peer>>>,
    pub(crate) sent_grants: Mutex<HashMap<(FolderId, DeviceId), BTreeSet<OpId>>>,
    pub(crate) persona_names: Mutex<HashMap<PersonaId, String>>,
    pub(crate) links: Mutex<Vec<IssuedLink>>,
    pub(crate) signals: broadcast::Sender<Signal>,
    pub(crate) started: Instant,
    pub(crate) cancel: CancellationToken,
    pub(crate) exit: watch::Sender<Option<i32>>,
    pub(crate) tasks: Mutex<Vec<JoinHandle<()>>>,
}

/// A Plaza node. Clones share one node.
#[derive(Clone)]
pub struct Node {
    pub(crate) inner: Arc<NodeInner>,
}

impl std::fmt::Debug for Node {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Node")
            .field("device", &self.inner.device)
            .finish_non_exhaustive()
    }
}

impl Node {
    /// Opens the node in `state_dir` with `config`, creating keys and the store on first use.
    ///
    /// Nothing is sent on the network until [`Node::start`]. Fails when the config is
    /// invalid or the state directory, keys or store cannot be opened.
    pub fn open(state_dir: &Path, config: NodeConfig) -> Result<Self> {
        Self::open_with(state_dir, config, NodeOptions::default())
    }

    /// Like [`Node::open`] with explicit options.
    ///
    /// Fails like [`Node::open`].
    pub fn open_with(state_dir: &Path, config: NodeConfig, opts: NodeOptions) -> Result<Self> {
        config.validate()?;
        fs::create_dir_all(state_dir)
            .map_err(NodeError::io(format!("create {}", state_dir.display())))?;
        let device_sk = identity::load_device_key(state_dir)?;
        let device = DeviceId::new(device_sk.public());
        let persona = identity::load_persona(state_dir, device, &config.device_name)?;
        let store = Store::open(&state_dir.join(STORE_FILE))?;
        let telemetry = opts.telemetry.clone().unwrap_or_default();
        let (signals, _) = broadcast::channel(SIGNAL_QUEUE);
        let (exit, _) = watch::channel(None);
        let node = Self {
            inner: Arc::new(NodeInner {
                state_dir: state_dir.to_path_buf(),
                config: Mutex::new(config),
                opts,
                store,
                telemetry,
                device_sk,
                device,
                persona: RwLock::new(persona),
                net: OnceLock::new(),
                folders: Mutex::new(BTreeMap::new()),
                peers: Mutex::new(HashMap::new()),
                sent_grants: Mutex::new(HashMap::new()),
                persona_names: Mutex::new(HashMap::new()),
                links: Mutex::new(Vec::new()),
                signals,
                started: Instant::now(),
                cancel: CancellationToken::new(),
                exit,
                tasks: Mutex::new(Vec::new()),
            }),
        };
        node.load_folders()?;
        Ok(node)
    }

    /// Binds the network, then starts folder loops, the accept loop and the dial loop.
    ///
    /// Only the relays and discovery servers named in the config are contacted
    /// (REQ-FLT-004). Fails when the network cannot be bound or the node already started.
    // REQ-FLT-004, REQ-NET-001
    pub async fn start(&self) -> Result<()> {
        if self.inner.net.get().is_some() {
            return Ok(());
        }
        let cfg = self.config();
        let net = Net::bind(NetConfig {
            secret: self.inner.device_sk.clone(),
            bind_port: cfg.network.listen_port,
            relay: relay_choice(&cfg.network.relay),
            local_discovery: cfg.network.local_discovery,
            discovery_port: self.inner.opts.discovery_port,
            discovery_servers: cfg.network.discovery_servers.clone(),
        })
        .await?;
        if self.inner.net.set(net).is_err() {
            return Ok(());
        }
        let folders: Vec<Arc<FolderRt>> = lock(&self.inner.folders).values().cloned().collect();
        for rt in folders {
            self.spawn_folder_loop(rt);
        }
        let accept = tokio::spawn(crate::session::accept_loop(self.clone()));
        let dial = tokio::spawn(crate::session::dial_loop(self.clone()));
        lock(&self.inner.tasks).extend([accept, dial]);
        tracing::info!(device = %self.inner.device, "node started");
        Ok(())
    }

    /// Stops every loop and session and closes the network.
    pub async fn stop(&self) {
        self.inner.cancel.cancel();
        let peers: Vec<Arc<Peer>> = lock(&self.inner.peers).drain().map(|(_, p)| p).collect();
        for p in peers {
            p.close("node stopping").await;
        }
        if let Some(net) = self.inner.net.get() {
            net.close().await;
        }
        for task in lock(&self.inner.tasks).drain(..) {
            task.abort();
        }
    }

    /// Asks the process that runs the node to exit with `code`.
    pub fn request_exit(&self, code: i32) {
        self.inner.exit.send_replace(Some(code));
    }

    /// Waits until [`Node::request_exit`] is called and returns the code.
    pub async fn wait_exit(&self) -> i32 {
        let mut rx = self.inner.exit.subscribe();
        loop {
            if let Some(code) = *rx.borrow_and_update() {
                return code;
            }
            if rx.changed().await.is_err() {
                return 0;
            }
        }
    }

    /// The state directory.
    pub fn state_dir(&self) -> &Path {
        &self.inner.state_dir
    }

    /// This device's id.
    pub fn device_id(&self) -> DeviceId {
        self.inner.device
    }

    /// The persona this device acts for.
    pub fn persona_id(&self) -> PersonaId {
        self.persona().id
    }

    /// The network, once started.
    pub fn net(&self) -> Option<&Net> {
        self.inner.net.get()
    }

    /// The telemetry ring.
    pub fn telemetry(&self) -> &Telemetry {
        &self.inner.telemetry
    }

    /// A copy of the current config.
    pub fn config(&self) -> NodeConfig {
        lock(&self.inner.config).clone()
    }

    /// The node's identity and status.
    pub fn system(&self) -> System {
        let cfg = self.config();
        let persona = self.persona();
        System {
            device_id: self.inner.device.to_string(),
            device_name: cfg.device_name.clone(),
            persona_id: persona.id.to_string(),
            display_name: persona.display_name.clone(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            release_number: update::installed_release(&self.inner.state_dir),
            addresses: self.net().map(Net::addresses).unwrap_or_default(),
            uptime_s: self.inner.started.elapsed().as_secs(),
            fleet_enabled: cfg.fleet_enabled(),
        }
    }

    /// Changes the device name and the persona display name; `None` keeps a value.
    ///
    /// Fails when a name is empty or the config, certificate or profile cannot be saved.
    pub fn update_system(
        &self,
        device_name: Option<&str>,
        display_name: Option<&str>,
    ) -> Result<System> {
        if let Some(name) = device_name {
            let mut cfg = self.config();
            name.clone_into(&mut cfg.device_name);
            cfg.save(&self.inner.state_dir)?;
            *lock(&self.inner.config) = cfg;
            let mut persona = self.persona();
            identity::reissue_cert(&self.inner.state_dir, &mut persona, self.inner.device, name)?;
            *write(&self.inner.persona) = persona;
        }
        if let Some(name) = display_name {
            if name.trim().is_empty() {
                return Err(NodeError::BadRequest(
                    "display_name must not be empty".into(),
                ));
            }
            let mut persona = self.persona();
            identity::set_display_name(&self.inner.state_dir, &mut persona, name)?;
            *write(&self.inner.persona) = persona;
        }
        Ok(self.system())
    }

    /// Every known device other than this one.
    ///
    /// Fails when the store cannot be read.
    pub fn devices(&self) -> Result<Vec<DeviceSummary>> {
        let me = self.persona_id();
        let connected: Vec<DeviceId> = lock(&self.inner.peers).keys().copied().collect();
        Ok(self
            .inner
            .store
            .devices()?
            .into_iter()
            .filter(|d| d.id != self.inner.device)
            .map(|d| self.device_summary(&d, connected.contains(&d.id), me))
            .collect())
    }

    /// Records a device to dial at `addresses`.
    ///
    /// Fails when the id is this device or the store cannot be written.
    // REQ-NET-005
    pub fn add_device(
        &self,
        id: DeviceId,
        name: &str,
        addresses: Vec<String>,
    ) -> Result<DeviceSummary> {
        if id == self.inner.device {
            return Err(NodeError::BadRequest("that is this device".into()));
        }
        let mut rec = self
            .inner
            .store
            .device(id)?
            .unwrap_or_else(|| DeviceRecord {
                id,
                name: String::new(),
                persona: None,
                certificate: None,
                addresses: Vec::new(),
                last_seen: 0,
            });
        if !name.is_empty() {
            name.clone_into(&mut rec.name);
        }
        for a in addresses {
            if !rec.addresses.contains(&a) {
                rec.addresses.push(a);
            }
        }
        self.inner.store.put_device(&rec)?;
        self.signal(Signal::Folders);
        let connected = lock(&self.inner.peers).contains_key(&id);
        Ok(self.device_summary(&rec, connected, self.persona_id()))
    }

    /// Events with `seq > since`, waiting up to `timeout` (at most 60 s) when there are none.
    pub async fn events(&self, since: u64, timeout: Duration) -> Vec<Event> {
        self.inner
            .telemetry
            .wait_since(since, timeout.min(MAX_EVENT_WAIT))
            .await
    }

    /// Counters, recent errors and recent events, as `GET /v1/telemetry` returns them.
    pub fn telemetry_json(&self) -> serde_json::Value {
        let t = &self.inner.telemetry;
        let since = t
            .last_seq()
            .saturating_sub(u64::try_from(TELEMETRY_EVENTS).unwrap_or(u64::MAX));
        serde_json::json!({
            "counters": t.counters(),
            "recent_errors": t.recent_errors(RECENT_ERRORS),
            "events": t.since(since, TELEMETRY_EVENTS),
        })
    }

    pub(crate) fn persona(&self) -> Persona {
        read(&self.inner.persona).clone()
    }

    pub(crate) fn set_persona(&self, persona: Persona) {
        *write(&self.inner.persona) = persona;
        self.signal(Signal::Identity);
    }

    pub(crate) fn signal(&self, s: Signal) {
        // No receiver means no session or loop is listening, which is fine.
        let _ = self.inner.signals.send(s);
    }

    pub(crate) fn store(&self) -> &Store {
        &self.inner.store
    }

    pub(crate) fn require_net(&self) -> Result<&Net> {
        self.net().ok_or(NodeError::NotRunning)
    }

    pub(crate) fn spawn(&self, fut: impl std::future::Future<Output = ()> + Send + 'static) {
        let cancel = self.inner.cancel.clone();
        let task = tokio::spawn(async move {
            tokio::select! {
                () = cancel.cancelled() => {}
                () = fut => {}
            }
        });
        let mut tasks = lock(&self.inner.tasks);
        tasks.retain(|t| !t.is_finished());
        tasks.push(task);
    }

    pub(crate) fn persona_name(&self, p: PersonaId) -> String {
        if p == self.persona_id() {
            return self.persona().display_name;
        }
        lock(&self.inner.persona_names)
            .get(&p)
            .cloned()
            .unwrap_or_default()
    }

    pub(crate) fn device_name(&self, d: DeviceId) -> String {
        if d == self.inner.device {
            return self.config().device_name;
        }
        self.inner
            .store
            .device(d)
            .ok()
            .flatten()
            .map(|r| r.name)
            .unwrap_or_default()
    }

    fn device_summary(&self, d: &DeviceRecord, connected: bool, me: PersonaId) -> DeviceSummary {
        DeviceSummary {
            id: d.id.to_string(),
            name: d.name.clone(),
            persona_id: d.persona.map(|p| p.to_string()).unwrap_or_default(),
            persona_name: d.persona.map(|p| self.persona_name(p)).unwrap_or_default(),
            connected,
            addresses: d.addresses.clone(),
            last_seen: d.last_seen,
            mine: d.persona == Some(me),
        }
    }
}

/// Runs `f` on a blocking thread. Fails when the task panics or `f` fails.
pub(crate) async fn blocking<T, F>(f: F) -> Result<T>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T> + Send + 'static,
{
    tokio::task::spawn_blocking(f).await?
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn read<T>(m: &RwLock<T>) -> std::sync::RwLockReadGuard<'_, T> {
    m.read().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn write<T>(m: &RwLock<T>) -> std::sync::RwLockWriteGuard<'_, T> {
    m.write().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn now() -> i64 {
    unix_now()
}

fn relay_choice(setting: &RelaySetting) -> RelayChoice {
    match setting {
        RelaySetting::Urls(urls) => RelayChoice::Custom(urls.clone()),
        RelaySetting::Word(_) if setting.is_disabled() => RelayChoice::Disabled,
        RelaySetting::Word(_) => RelayChoice::Default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // verifies REQ-FLT-004
    #[test]
    fn relay_setting_maps_to_net_choice() {
        assert_eq!(
            relay_choice(&RelaySetting::Word("disabled".into())),
            RelayChoice::Disabled
        );
        assert_eq!(relay_choice(&RelaySetting::builtin()), RelayChoice::Default);
        let urls = vec!["https://relay.example".to_owned()];
        assert_eq!(
            relay_choice(&RelaySetting::Urls(urls.clone())),
            RelayChoice::Custom(urls)
        );
    }

    #[tokio::test]
    async fn open_creates_identity_and_reports_system() {
        let dir = tempfile::tempdir().unwrap();
        let node = Node::open(dir.path(), NodeConfig::default_for("laptop")).unwrap();
        let sys = node.system();
        assert_eq!(sys.device_name, "laptop");
        assert_eq!(sys.device_id, node.device_id().to_string());
        assert!(!sys.fleet_enabled);
        let again = node.update_system(Some("desk"), Some("Ada")).unwrap();
        assert_eq!(
            (again.device_name.as_str(), again.display_name.as_str()),
            ("desk", "Ada")
        );
        assert_eq!(NodeConfig::load(dir.path()).unwrap().device_name, "desk");
    }
}
