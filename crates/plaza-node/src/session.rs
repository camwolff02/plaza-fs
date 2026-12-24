// SPDX-License-Identifier: AGPL-3.0-only
//! PXP session manager: dialing, accepting, cluster config, index and ACL exchange,
//! block requests and lease requests (pxp-v1 sections 4 to 10).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use plaza_net::pxp::Session;
use plaza_net::{ALPN_FLEET, ALPN_LINK, ALPN_PXP, Connection};
use plaza_proto::ids::{DeviceId, FolderId, OpId, PersonaId};
use plaza_proto::v1::{self, frame::Message};
use plaza_store::{DeviceRecord, IndexState};
use plaza_sync::{AclView, BlockSource, SourceError, SyncError, filter_incoming, filter_outgoing};
use prost::Message as _;
use serde_json::json;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio_util::sync::CancellationToken;

use crate::error::Result;
use crate::folders::{FolderRt, has_any_role};
use crate::identity::{profile_name, verify_peer_cert};
use crate::node::{Node, Signal, blocking, lock, now};

const INDEX_BATCH: usize = 1000;
const DIAL_TICK: Duration = Duration::from_secs(2);
const FIRST_BACKOFF: Duration = Duration::from_secs(1);
const MAX_BACKOFF: Duration = Duration::from_secs(30);
const MAX_REQUEST: u32 = 16 * 1024 * 1024;
const MAX_INFLIGHT_REQUESTS: usize = 64;
const MAX_INFLIGHT_BYTES: u32 = 64 * 1024 * 1024;
const _: () = assert!(MAX_INFLIGHT_BYTES >= MAX_REQUEST);

#[derive(Clone, Copy, Debug, Default)]
struct PeerFolder {
    sent: i64,
    full: bool,
    active: bool,
}

/// One connected peer device and its session state.
pub(crate) struct Peer {
    pub(crate) device: DeviceId,
    pub(crate) persona: PersonaId,
    dialer: DeviceId,
    pub(crate) session: Session,
    cancel: CancellationToken,
    folders: Mutex<HashMap<FolderId, PeerFolder>>,
    theirs: Mutex<HashMap<FolderId, v1::ClusterFolder>>,
    send_lock: tokio::sync::Mutex<()>,
    budget: RequestBudget,
}

impl Peer {
    pub(crate) async fn close(&self, reason: &str) {
        self.cancel.cancel();
        self.session.close(reason).await;
    }

    fn is_active(&self, folder: FolderId) -> bool {
        lock(&self.folders).get(&folder).is_some_and(|f| f.active)
    }
}

/// The requests from one peer that are being answered, bounded by count and by bytes.
struct RequestBudget {
    count: Arc<Semaphore>,
    bytes: Arc<Semaphore>,
}

struct Admitted {
    _count: OwnedSemaphorePermit,
    _bytes: OwnedSemaphorePermit,
}

impl RequestBudget {
    fn new() -> Self {
        Self {
            count: Arc::new(Semaphore::new(MAX_INFLIGHT_REQUESTS)),
            bytes: Arc::new(Semaphore::new(
                usize::try_from(MAX_INFLIGHT_BYTES).unwrap_or(usize::MAX),
            )),
        }
    }

    async fn admit(&self, size: u32) -> Option<Admitted> {
        let count = Arc::clone(&self.count).acquire_owned().await.ok()?;
        let bytes = Arc::clone(&self.bytes)
            .acquire_many_owned(size.min(MAX_REQUEST))
            .await
            .ok()?;
        Some(Admitted {
            _count: count,
            _bytes: bytes,
        })
    }
}

/// A [`BlockSource`] that asks the connected peers sharing a folder.
pub(crate) struct PeerSource {
    node: Node,
    folder: FolderId,
}

impl PeerSource {
    pub(crate) fn new(node: Node, folder: FolderId) -> Self {
        Self { node, folder }
    }
}

impl BlockSource for PeerSource {
    fn fetch(
        &self,
        folder: FolderId,
        name: &str,
        offset: u64,
        size: u32,
        hash: [u8; 32],
    ) -> impl std::future::Future<Output = std::result::Result<Vec<u8>, SourceError>> + Send {
        let mut peers = self.node.active_peers(self.folder);
        let store = self.node.store().clone();
        peers.sort_by_key(|p| store.file(folder, p.device, name).ok().flatten().is_none());
        let name = name.to_owned();
        async move {
            let mut forbidden = false;
            for p in peers {
                let req = v1::Request {
                    id: 0,
                    folder: folder.as_bytes().to_vec(),
                    name: name.clone(),
                    offset,
                    size,
                    hash: hash.to_vec(),
                };
                match p.session.request(req).await {
                    Ok(r) if r.code == i32::from(v1::ErrorCode::None) => return Ok(r.data),
                    Ok(r) if r.code == i32::from(v1::ErrorCode::Forbidden) => forbidden = true,
                    Ok(_) => {}
                    Err(e) => tracing::debug!(error = %e, "block request failed"),
                }
            }
            Err(if forbidden {
                SourceError::Forbidden
            } else {
                SourceError::Unavailable
            })
        }
    }
}

struct NoSource;

impl BlockSource for NoSource {
    fn fetch(
        &self,
        _folder: FolderId,
        _name: &str,
        _offset: u64,
        _size: u32,
        _hash: [u8; 32],
    ) -> impl std::future::Future<Output = std::result::Result<Vec<u8>, SourceError>> + Send {
        std::future::ready(Err(SourceError::Unavailable))
    }
}

impl Node {
    pub(crate) fn active_peers(&self, folder: FolderId) -> Vec<Arc<Peer>> {
        lock(&self.inner.peers)
            .values()
            .filter(|p| p.is_active(folder))
            .cloned()
            .collect()
    }

    pub(crate) fn peer(&self, device: DeviceId) -> Option<Arc<Peer>> {
        lock(&self.inner.peers).get(&device).cloned()
    }

    pub(crate) fn hello(&self) -> v1::Hello {
        let persona = self.persona();
        v1::Hello {
            device_name: self.config().device_name,
            client_name: "plaza".to_owned(),
            client_version: env!("CARGO_PKG_VERSION").to_owned(),
            timestamp: now(),
            device_certificate: persona.certificate,
            persona_profile: persona.profile,
        }
    }

    fn should_dial(&self, rec: &DeviceRecord) -> bool {
        match rec.persona {
            None => true,
            Some(p) if p == self.persona_id() => true,
            Some(p) => self
                .runtimes()
                .iter()
                .any(|rt| has_any_role(&rt.view(), p, now())),
        }
    }
}

/// Accepts connections and routes them by ALPN.
pub(crate) async fn accept_loop(node: Node) {
    let Some(net) = node.net().cloned() else {
        return;
    };
    while let Some(inc) = net.accept().await {
        let conn = inc.connection;
        match inc.alpn.as_slice() {
            a if a == ALPN_PXP => node.spawn(accept_pxp(node.clone(), conn)),
            a if a == ALPN_FLEET => node.spawn(crate::fleet::serve(node.clone(), conn)),
            a if a == ALPN_LINK => node.spawn(crate::link::serve(node.clone(), conn)),
            _ => conn.close("unknown protocol"),
        }
    }
}

async fn accept_pxp(node: Node, conn: Connection) {
    match Session::accept(conn, node.hello()).await {
        Ok((session, hello)) => {
            let remote = session.remote();
            establish(&node, session, &hello, remote);
        }
        Err(e) => tracing::debug!(error = %e, "pxp accept failed"),
    }
}

/// Dials known member devices that have no session, with back-off per device.
// REQ-NET-005
pub(crate) async fn dial_loop(node: Node) {
    let mut signals = node.inner.signals.subscribe();
    let mut tick = tokio::time::interval(DIAL_TICK);
    let dialing: Arc<Mutex<HashSet<DeviceId>>> = Arc::default();
    let mut backoff: HashMap<DeviceId, (Instant, Duration)> = HashMap::new();
    loop {
        tokio::select! {
            _ = tick.tick() => {}
            s = signals.recv() => if matches!(s, Err(RecvError::Closed)) { return },
        }
        let devices = match node.store().devices() {
            Ok(d) => d,
            Err(e) => {
                tracing::warn!(error = %e, "cannot list devices");
                continue;
            }
        };
        let at = Instant::now();
        for rec in devices {
            if rec.id == node.device_id() || node.peer(rec.id).is_some() {
                backoff.remove(&rec.id);
                continue;
            }
            if lock(&dialing).contains(&rec.id) || !node.should_dial(&rec) {
                continue;
            }
            let (next, delay) = backoff.get(&rec.id).copied().unwrap_or((at, FIRST_BACKOFF));
            if at < next {
                continue;
            }
            let later = at.checked_add(delay).unwrap_or(at);
            backoff.insert(rec.id, (later, delay.saturating_mul(2).min(MAX_BACKOFF)));
            lock(&dialing).insert(rec.id);
            let (n, d) = (node.clone(), Arc::clone(&dialing));
            node.spawn(async move {
                dial_one(&n, &rec).await;
                lock(&d).remove(&rec.id);
            });
        }
    }
}

async fn dial_one(node: &Node, rec: &DeviceRecord) {
    let Some(net) = node.net() else { return };
    let conn = match net.connect(rec.id, &rec.addresses, ALPN_PXP).await {
        Ok(c) => c,
        Err(e) => {
            tracing::debug!(device = %rec.id, error = %e, "dial failed");
            return;
        }
    };
    match Session::dial(conn, node.hello()).await {
        Ok((session, hello)) => establish(node, session, &hello, node.device_id()),
        Err(e) => tracing::debug!(device = %rec.id, error = %e, "pxp handshake failed"),
    }
}

// REQ-SEC-001
fn establish(node: &Node, session: Session, hello: &v1::Hello, dialer: DeviceId) {
    let remote = session.remote();
    let cert = match verify_peer_cert(&hello.device_certificate, remote, now()) {
        Ok(c) => c,
        Err(e) => {
            tracing::debug!(device = %remote, error = %e, "peer certificate refused");
            node.spawn(async move { session.close("bad device certificate").await });
            return;
        }
    };
    let Ok(persona) = PersonaId::from_bytes(&cert.persona) else {
        return;
    };
    if let Some(name) = profile_name(&hello.persona_profile, persona) {
        lock(&node.inner.persona_names).insert(persona, name);
    }
    let mut rec = node
        .store()
        .device(remote)
        .ok()
        .flatten()
        .unwrap_or(DeviceRecord {
            id: remote,
            name: String::new(),
            persona: None,
            certificate: None,
            addresses: Vec::new(),
            last_seen: 0,
        });
    rec.name.clone_from(&cert.device_name);
    rec.persona = Some(persona);
    rec.certificate = Some(hello.device_certificate.clone());
    rec.last_seen = now();
    if let Err(e) = node.store().put_device(&rec) {
        tracing::warn!(error = %e, "cannot store device record");
    }
    let peer = Arc::new(Peer {
        device: remote,
        persona,
        dialer,
        session,
        cancel: node.inner.cancel.child_token(),
        folders: Mutex::default(),
        theirs: Mutex::default(),
        send_lock: tokio::sync::Mutex::new(()),
        budget: RequestBudget::new(),
    });
    let winner = node.device_id().min(remote);
    let replaced = {
        let mut peers = lock(&node.inner.peers);
        match peers.get(&remote) {
            Some(old) if old.dialer == winner && dialer != winner => None,
            Some(_) | None => Some(peers.insert(remote, Arc::clone(&peer))),
        }
    };
    let Some(old) = replaced else {
        node.spawn(async move { peer.close("duplicate session").await });
        return;
    };
    if let Some(old) = old {
        node.spawn(async move { old.close("replaced by a new session").await });
    }
    node.inner.telemetry.emit(
        "device_connected",
        None,
        json!({ "device": remote.to_string() }),
    );
    node.inner.telemetry.incr("sessions_opened", 1);
    node.spawn(run_peer(node.clone(), peer));
}

async fn run_peer(node: Node, peer: Arc<Peer>) {
    let mut signals = node.inner.signals.subscribe();
    send_cluster_config(&node, &peer).await;
    loop {
        tokio::select! {
            () = peer.cancel.cancelled() => break,
            frame = peer.session.next_inbound() => match frame {
                Some(f) => if !handle_frame(&node, &peer, f).await { break },
                None => break,
            },
            s = signals.recv() => match s {
                Ok(Signal::LocalIndex(f)) => if peer.is_active(f) { spawn_send(&node, &peer, f) },
                Ok(Signal::Acl(f)) => {
                    if let Ok(rt) = node.runtime(f) {
                        activate(&node, &peer, &rt);
                    }
                    send_cluster_config(&node, &peer).await;
                }
                Ok(Signal::Folders) | Err(RecvError::Lagged(_)) => send_cluster_config(&node, &peer).await,
                Ok(Signal::Identity) | Err(RecvError::Closed) => break,
            },
        }
    }
    peer.close("session ended").await;
    let removed = {
        let mut peers = lock(&node.inner.peers);
        let ours = peers
            .get(&peer.device)
            .is_some_and(|p| Arc::ptr_eq(p, &peer));
        if ours {
            peers.remove(&peer.device);
        }
        ours
    };
    if removed {
        if let Ok(Some(mut rec)) = node.store().device(peer.device) {
            rec.last_seen = now();
            if let Err(e) = node.store().put_device(&rec) {
                tracing::debug!(error = %e, "cannot update last seen");
            }
        }
        node.inner.telemetry.emit(
            "device_disconnected",
            None,
            json!({ "device": peer.device.to_string() }),
        );
    }
}

async fn handle_frame(node: &Node, peer: &Arc<Peer>, frame: v1::Frame) -> bool {
    match frame.message {
        Some(Message::ClusterConfig(cc)) => handle_cluster_config(node, peer, cc).await,
        Some(Message::Index(i)) => {
            handle_index(
                node,
                peer,
                &i.folder,
                i.files,
                true,
                i.index_id,
                i.last_sequence,
            )
            .await;
        }
        Some(Message::IndexUpdate(u)) => {
            handle_index(
                node,
                peer,
                &u.folder,
                u.files,
                false,
                u.index_id,
                u.last_sequence,
            )
            .await;
        }
        Some(Message::Request(r)) => {
            let Some(admitted) = peer.budget.admit(r.size).await else {
                return false;
            };
            let (n, p) = (node.clone(), Arc::clone(peer));
            node.spawn(async move {
                answer_request(&n, &p, r).await;
                drop(admitted);
            });
        }
        Some(Message::LeaseRequest(r)) => answer_lease(node, peer, r).await,
        Some(Message::AclSync(s)) => handle_acl_sync(node, &s).await,
        Some(Message::AclWant(w)) => handle_acl_want(node, peer, &w).await,
        Some(Message::Close(c)) => {
            tracing::debug!(device = %peer.device, reason = %c.reason, "peer closed the session");
            return false;
        }
        Some(
            Message::Hello(_) | Message::Response(_) | Message::LeaseResponse(_) | Message::Ping(_),
        )
        | None => {}
    }
    true
}

// REQ-SHR-005
async fn send_cluster_config(node: &Node, peer: &Peer) {
    let (n, persona, device) = (node.clone(), peer.persona, peer.device);
    let cc = match blocking(move || cluster_config(&n, persona, device)).await {
        Ok(cc) => cc,
        Err(e) => {
            tracing::warn!(error = %e, "cannot build cluster config");
            return;
        }
    };
    send(peer, Message::ClusterConfig(cc)).await;
}

fn cluster_config(
    node: &Node,
    persona: PersonaId,
    peer_device: DeviceId,
) -> Result<v1::ClusterConfig> {
    let t = now();
    let store = node.store();
    let devices = store.devices()?;
    let mut folders = Vec::new();
    for rt in node.runtimes() {
        let view = rt.view();
        if !has_any_role(&view, persona, t) {
            continue;
        }
        let rec = rt.record();
        let mut states = vec![v1::FolderIndexState {
            device: node.device_id().as_bytes().to_vec(),
            index_id: rec.local_index_id,
            max_sequence: store.local_sequence(rec.id)?,
        }];
        for d in store.remote_devices(rec.id)? {
            if let Some(s) = store.remote_state(rec.id, d)? {
                states.push(v1::FolderIndexState {
                    device: d.as_bytes().to_vec(),
                    index_id: s.index_id,
                    max_sequence: s.max_sequence,
                });
            }
        }
        let hints = devices
            .iter()
            .filter(|d| d.id != peer_device && d.id != node.device_id())
            .filter(|d| d.persona.is_some_and(|p| has_any_role(&view, p, t)))
            .filter_map(|d| {
                d.certificate.clone().map(|certificate| v1::DeviceHint {
                    certificate,
                    addresses: d.addresses.clone(),
                })
            })
            .collect();
        folders.push(v1::ClusterFolder {
            id: rec.id.as_bytes().to_vec(),
            genesis: rec.genesis.clone(),
            acl_heads: view.heads().iter().map(|h| h.as_bytes().to_vec()).collect(),
            kind: i32::from(rec.kind.to_wire()),
            index_states: states,
            devices: hints,
        });
    }
    Ok(v1::ClusterConfig { folders })
}

async fn handle_cluster_config(node: &Node, peer: &Arc<Peer>, cc: v1::ClusterConfig) {
    for cf in cc.folders {
        let Ok(id) = FolderId::from_bytes(&cf.id) else {
            continue;
        };
        let Ok(rt) = node.runtime(id) else { continue };
        if has_any_role(&rt.view(), peer.persona, now()) {
            acl_exchange(peer, &rt, &cf).await;
            store_hints(node, &rt, &cf.devices);
        } else {
            ask_for_claim(peer, id).await;
        }
        lock(&peer.theirs).insert(id, cf);
        activate(node, peer, &rt);
    }
}

// REQ-SHR-004
async fn acl_exchange(peer: &Peer, rt: &FolderRt, cf: &v1::ClusterFolder) {
    let view = rt.view();
    let ours: BTreeSet<OpId> = view.heads().into_iter().collect();
    let theirs: Vec<OpId> = cf
        .acl_heads
        .iter()
        .filter_map(|h| OpId::from_bytes(h).ok())
        .collect();
    if ours == theirs.iter().copied().collect::<BTreeSet<_>>() {
        return;
    }
    let folder = rt.id.as_bytes().to_vec();
    let heads = ours.iter().map(|h| h.as_bytes().to_vec()).collect();
    send(
        peer,
        Message::AclWant(v1::AclWant {
            folder: folder.clone(),
            heads,
        }),
    )
    .await;
    let missing = view.ops_not_in(&theirs);
    if !missing.is_empty() {
        send(
            peer,
            Message::AclSync(v1::AclSync {
                folder,
                ops: missing,
            }),
        )
        .await;
    }
}

async fn ask_for_claim(peer: &Peer, folder: FolderId) {
    let want = v1::AclWant {
        folder: folder.as_bytes().to_vec(),
        heads: Vec::new(),
    };
    send(peer, Message::AclWant(want)).await;
}

// pxp-v1 section 4.2
fn store_hints(node: &Node, rt: &FolderRt, hints: &[v1::DeviceHint]) {
    let view = rt.view();
    let t = now();
    for h in hints {
        let Ok(signed) = v1::Signed::decode(h.certificate.as_slice()) else {
            continue;
        };
        let Ok(cert) = plaza_proto::identity::verify_device_cert(&signed, t) else {
            continue;
        };
        let (Ok(device), Ok(persona)) = (
            DeviceId::from_bytes(&cert.device),
            PersonaId::from_bytes(&cert.persona),
        ) else {
            continue;
        };
        if device == node.device_id() || !has_any_role(&view, persona, t) {
            continue;
        }
        let known = node.store().device(device).ok().flatten();
        let mut rec = known.unwrap_or(DeviceRecord {
            id: device,
            name: cert.device_name.clone(),
            persona: Some(persona),
            certificate: Some(h.certificate.clone()),
            addresses: Vec::new(),
            last_seen: 0,
        });
        for a in &h.addresses {
            if !rec.addresses.contains(a) {
                rec.addresses.push(a.clone());
            }
        }
        if let Err(e) = node.store().put_device(&rec) {
            tracing::debug!(error = %e, "cannot store hinted device");
        }
    }
}

// REQ-SYN-003, REQ-SHR-006
fn activate(node: &Node, peer: &Arc<Peer>, rt: &FolderRt) {
    let Some(cf) = lock(&peer.theirs).get(&rt.id).cloned() else {
        return;
    };
    let view = rt.view();
    if !has_any_role(&view, peer.persona, now()) {
        lock(&peer.folders).insert(rt.id, PeerFolder::default());
        return;
    }
    let rec = rt.record();
    let me = node.device_id();
    let reported = cf
        .index_states
        .iter()
        .find(|s| s.device == me.as_bytes().as_slice());
    let pending = lock(&peer.folders)
        .get(&rt.id)
        .is_some_and(|f| f.active && f.full);
    let widened = grants_changed(node, rt.id, peer.device, read_grants(&view, peer.persona));
    let full = pending || widened || reported.is_none_or(|s| s.index_id != rec.local_index_id);
    let sent = if full {
        0
    } else {
        reported.map_or(0, |s| s.max_sequence)
    };
    lock(&peer.folders).insert(
        rt.id,
        PeerFolder {
            sent,
            full,
            active: true,
        },
    );
    spawn_send(node, peer, rt.id);
}

fn read_grants(view: &AclView, persona: PersonaId) -> BTreeSet<OpId> {
    view.members()
        .into_iter()
        .filter(|m| !m.invite && m.persona == persona)
        .map(|m| m.op)
        .collect()
}

fn grants_changed(node: &Node, folder: FolderId, device: DeviceId, grants: BTreeSet<OpId>) -> bool {
    let mut known = lock(&node.inner.sent_grants);
    known
        .insert((folder, device), grants.clone())
        .is_some_and(|old| old != grants)
}

fn spawn_send(node: &Node, peer: &Arc<Peer>, folder: FolderId) {
    let (n, p) = (node.clone(), Arc::clone(peer));
    node.spawn(async move {
        if let Err(e) = send_index(&n, &p, folder).await {
            tracing::warn!(folder = %folder, error = %e, "index send failed");
        }
    });
}

// REQ-SYN-003, REQ-SHR-005
async fn send_index(node: &Node, peer: &Peer, folder: FolderId) -> Result<()> {
    let _guard = peer.send_lock.lock().await;
    let Some(state) = lock(&peer.folders)
        .get(&folder)
        .copied()
        .filter(|f| f.active)
    else {
        return Ok(());
    };
    let rt = node.runtime(folder)?;
    let index_id = rt.record().local_index_id;
    let (mut after, mut full) = (state.sent, state.full);
    loop {
        let store = node.store().clone();
        let batch = blocking(move || Ok(store.local_since(folder, after, INDEX_BATCH)?)).await?;
        let Some(last) = batch.last().map(|f| f.sequence) else {
            if full {
                let index = v1::Index {
                    folder: folder.as_bytes().to_vec(),
                    files: Vec::new(),
                    last_sequence: after,
                    index_id,
                };
                send(peer, Message::Index(index)).await;
            }
            break;
        };
        let files = filter_outgoing(&rt.view(), peer.persona, batch, now());
        let msg = if full {
            Message::Index(v1::Index {
                folder: folder.as_bytes().to_vec(),
                files,
                last_sequence: last,
                index_id,
            })
        } else {
            Message::IndexUpdate(v1::IndexUpdate {
                folder: folder.as_bytes().to_vec(),
                files,
                prev_sequence: after,
                last_sequence: last,
                index_id,
            })
        };
        send(peer, msg).await;
        full = false;
        after = last;
    }
    if let Some(f) = lock(&peer.folders).get_mut(&folder) {
        f.sent = after;
        f.full = false;
    }
    Ok(())
}

// REQ-SHR-005, REQ-SYN-003
async fn handle_index(
    node: &Node,
    peer: &Peer,
    folder: &[u8],
    files: Vec<v1::FileInfo>,
    full: bool,
    index_id: u64,
    last_sequence: i64,
) {
    let Ok(id) = FolderId::from_bytes(folder) else {
        return;
    };
    let Ok(rt) = node.runtime(id) else { return };
    let view = rt.view();
    let t = now();
    if !has_any_role(&view, peer.persona, t) {
        node.inner.telemetry.incr("index_dropped_no_role", 1);
        return;
    }
    let (accepted, rejected) = filter_incoming(&view, peer.persona, files, t);
    if rejected > 0 {
        node.inner.telemetry.incr(
            "index_records_rejected",
            u64::try_from(rejected).unwrap_or(u64::MAX),
        );
    }
    let store = node.store().clone();
    let device = peer.device;
    let state = IndexState {
        index_id,
        max_sequence: last_sequence,
    };
    let applied =
        blocking(move || Ok(store.apply_remote_index(id, device, &accepted, full, state)?)).await;
    match applied {
        Ok(()) => rt.wake.notify_one(),
        Err(e) => tracing::warn!(folder = %id, error = %e, "cannot store remote index"),
    }
}

// pxp-v1 section 10
async fn answer_request(node: &Node, peer: &Peer, r: v1::Request) {
    let (data, code) = serve_block(node, peer, &r).await;
    let resp = v1::Response {
        id: r.id,
        data,
        code: i32::from(code),
    };
    send(peer, Message::Response(resp)).await;
}

async fn serve_block(node: &Node, peer: &Peer, r: &v1::Request) -> (Vec<u8>, v1::ErrorCode) {
    let Ok(id) = FolderId::from_bytes(&r.folder) else {
        return (Vec::new(), v1::ErrorCode::Generic);
    };
    let Ok(rt) = node.runtime(id) else {
        return (Vec::new(), v1::ErrorCode::NoSuchFile);
    };
    if !rt.view().role_of(peer.persona, &r.name, now()).can_read() {
        node.inner.telemetry.incr("requests_forbidden", 1);
        return (Vec::new(), v1::ErrorCode::Forbidden);
    }
    if r.size > MAX_REQUEST {
        return (Vec::new(), v1::ErrorCode::Generic);
    }
    let engine = rt.engine();
    let (name, offset, size, hash) = (r.name.clone(), r.offset, u64::from(r.size), r.hash.clone());
    let handle = tokio::runtime::Handle::current();
    let read = blocking(move || {
        let read = handle.block_on(engine.read_range(&name, offset, size, &NoSource));
        Ok(read.map(|data| {
            let matches =
                hash.is_empty() || blake3::hash(&data).as_bytes().as_slice() == hash.as_slice();
            (data, matches)
        }))
    })
    .await;
    match read {
        Ok(Ok((_, false))) => {
            rt.rescan.notify_one();
            (Vec::new(), v1::ErrorCode::HashMismatch)
        }
        Ok(Ok((data, true))) => {
            node.inner.telemetry.incr("blocks_served", 1);
            (data, v1::ErrorCode::None)
        }
        Ok(Err(SyncError::NoSuchFile(_) | SyncError::Source(_))) => {
            (Vec::new(), v1::ErrorCode::NoSuchFile)
        }
        Ok(Err(e)) => {
            tracing::debug!(error = %e, "block read failed");
            (Vec::new(), v1::ErrorCode::Generic)
        }
        Err(e) => {
            tracing::debug!(error = %e, "block read failed");
            (Vec::new(), v1::ErrorCode::Generic)
        }
    }
}

// REQ-SYN-009
async fn answer_lease(node: &Node, peer: &Peer, r: v1::LeaseRequest) {
    let decided = decide_lease(node, peer, &r).await;
    let (decision, transfer) = decided;
    let granted = decision == v1::LeaseDecision::Granted;
    let resp = v1::LeaseResponse {
        id: r.id,
        decision: i32::from(decision),
        transfer,
    };
    send(peer, Message::LeaseResponse(resp)).await;
    if granted && let Ok(id) = FolderId::from_bytes(&r.folder) {
        node.signal(Signal::LocalIndex(id));
        let data = json!({ "path": r.name, "holder": peer.device.to_string() });
        node.inner
            .telemetry
            .emit("lease_changed", Some(&id.to_string()), data);
    }
}

async fn decide_lease(
    node: &Node,
    peer: &Peer,
    r: &v1::LeaseRequest,
) -> (v1::LeaseDecision, Vec<u8>) {
    let Ok(id) = FolderId::from_bytes(&r.folder) else {
        return (v1::LeaseDecision::NotHolder, Vec::new());
    };
    let Ok(rt) = node.runtime(id) else {
        return (v1::LeaseDecision::NotHolder, Vec::new());
    };
    if !rt.view().role_of(peer.persona, &r.name, now()).can_write() {
        return (v1::LeaseDecision::Forbidden, Vec::new());
    }
    let engine = rt.engine();
    let (name, device) = (r.name.clone(), peer.device);
    match blocking(move || Ok(engine.handle_lease_request(&name, device)?)).await {
        Ok((d, t)) => (d, t.map(|s| s.encode_to_vec()).unwrap_or_default()),
        Err(e) => {
            tracing::debug!(error = %e, "lease request failed");
            (v1::LeaseDecision::NotHolder, Vec::new())
        }
    }
}

// pxp-v1 section 4.1
async fn handle_acl_sync(node: &Node, s: &v1::AclSync) {
    let Ok(id) = FolderId::from_bytes(&s.folder) else {
        return;
    };
    let Ok(rt) = node.runtime(id) else { return };
    let ops = s.ops.clone();
    let rt2 = Arc::clone(&rt);
    match blocking(move || Ok(lock(&rt2.acl).add_ops(ops)?)).await {
        Ok(0) => {}
        Ok(n) => {
            node.inner
                .telemetry
                .incr("acl_ops_received", u64::try_from(n).unwrap_or(u64::MAX));
            node.inner
                .telemetry
                .emit("share_changed", Some(&id.to_string()), json!({}));
            node.signal(Signal::Acl(id));
        }
        Err(e) => tracing::warn!(folder = %id, error = %e, "cannot store acl ops"),
    }
}

async fn handle_acl_want(node: &Node, peer: &Peer, w: &v1::AclWant) {
    let Ok(id) = FolderId::from_bytes(&w.folder) else {
        return;
    };
    let Ok(rt) = node.runtime(id) else { return };
    let theirs: Vec<OpId> = w
        .heads
        .iter()
        .filter_map(|h| OpId::from_bytes(h).ok())
        .collect();
    let ops = ops_for_peer(&rt.view(), peer.persona, &theirs, now());
    if !ops.is_empty() {
        send(
            peer,
            Message::AclSync(v1::AclSync {
                folder: w.folder.clone(),
                ops,
            }),
        )
        .await;
    }
}

// REQ-SHR-005
fn ops_for_peer(view: &AclView, persona: PersonaId, theirs: &[OpId], t: i64) -> Vec<Vec<u8>> {
    if has_any_role(view, persona, t) {
        view.ops_not_in(theirs)
    } else {
        Vec::new()
    }
}

pub(crate) async fn send(peer: &Peer, msg: Message) {
    if let Err(e) = peer.session.send(v1::Frame { message: Some(msg) }).await {
        tracing::debug!(device = %peer.device, error = %e, "send failed");
    }
}

#[cfg(test)]
mod tests {
    use futures_util::FutureExt;
    use plaza_core::role::Role;
    use plaza_store::{FolderKind, WriteMode};

    use super::*;
    use crate::config::NodeConfig;

    async fn node_with_folder() -> (tempfile::TempDir, Node, Arc<FolderRt>) {
        let dir = tempfile::tempdir().unwrap();
        let node = Node::open(&dir.path().join("state"), NodeConfig::default_for("a")).unwrap();
        let f = node
            .create_folder(
                "Docs",
                &dir.path().join("docs"),
                FolderKind::SendReceive,
                WriteMode::Open,
            )
            .await
            .unwrap();
        let rt = node.runtime(f.id.parse().unwrap()).unwrap();
        (dir, node, rt)
    }

    // verifies REQ-NET-005
    #[test]
    fn request_budget_holds_requests_past_the_count_and_byte_limits() {
        let budget = RequestBudget::new();
        let mut held: Vec<Admitted> = (0..MAX_INFLIGHT_REQUESTS)
            .map(|_| budget.admit(0).now_or_never().flatten().unwrap())
            .collect();
        assert!(
            budget.admit(0).now_or_never().is_none(),
            "count limit not held"
        );
        held.clear();
        let full = MAX_INFLIGHT_BYTES / MAX_REQUEST;
        let big: Vec<Admitted> = (0..full)
            .map(|_| budget.admit(MAX_REQUEST).now_or_never().flatten().unwrap())
            .collect();
        assert!(
            budget.admit(1).now_or_never().is_none(),
            "byte limit not held"
        );
        drop(big);
        assert!(budget.admit(1).now_or_never().flatten().is_some());
    }

    // verifies REQ-SHR-005
    #[tokio::test]
    async fn acl_ops_are_sent_only_to_members() {
        let (_dir, node, rt) = node_with_folder().await;
        let stranger = PersonaId::new([7; 32]);
        assert!(ops_for_peer(&rt.view(), stranger, &[], now()).is_empty());
        node.share(rt.id, Role::Viewer, "", 0, Some(stranger))
            .await
            .unwrap();
        assert!(!ops_for_peer(&rt.view(), stranger, &[], now()).is_empty());
    }

    // verifies REQ-SHR-005
    #[tokio::test]
    async fn a_widened_grant_forces_a_full_index() {
        let (_dir, node, rt) = node_with_folder().await;
        let bo = PersonaId::new([7; 32]);
        let device = DeviceId::new([8; 32]);
        node.share(rt.id, Role::Viewer, "docs", 0, Some(bo))
            .await
            .unwrap();
        let narrow = read_grants(&rt.view(), bo);
        assert!(!grants_changed(&node, rt.id, device, narrow.clone()));
        assert!(!grants_changed(&node, rt.id, device, narrow));
        node.share(rt.id, Role::Viewer, "", 0, Some(bo))
            .await
            .unwrap();
        assert!(grants_changed(
            &node,
            rt.id,
            device,
            read_grants(&rt.view(), bo)
        ));
    }
}
