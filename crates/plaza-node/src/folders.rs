// SPDX-License-Identifier: AGPL-3.0-only
//! Folder runtimes: the engine, the ACL log, the scan and pull loop, and folder summaries.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use plaza_core::role::Role;
use plaza_proto::identity::create_folder;
use plaza_proto::ids::{FolderId, PersonaId};
use plaza_store::{FolderKind, FolderRecord, WriteMode};
use plaza_sync::{AclLog, AclView, FolderEngine};
use prost::Message;
use serde_json::json;
use tokio::sync::Notify;
use tokio::sync::mpsc::Receiver;
use tokio_util::sync::CancellationToken;

use crate::api::{FolderDetail, FolderSummary, kind_text, mode_text, role_text};
use crate::error::{NodeError, Result};
use crate::node::{Node, Signal, blocking, lock, now, read, write};
use crate::session::PeerSource;

/// A folder's run state as the Control API shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RunState {
    Idle,
    Scanning,
    Syncing,
    Paused,
    Error,
}

impl RunState {
    fn text(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Scanning => "scanning",
            Self::Syncing => "syncing",
            Self::Paused => "paused",
            Self::Error => "error",
        }
    }
}

/// Changes accepted by [`Node::patch_folder`].
#[derive(Clone, Debug, Default)]
pub struct FolderPatch {
    /// Pause or resume sync.
    pub paused: Option<bool>,
    /// A new folder kind.
    pub kind: Option<FolderKind>,
    /// Old versions kept per file.
    pub versions_keep: Option<u32>,
}

pub(crate) struct FolderRt {
    pub(crate) id: FolderId,
    engine: RwLock<FolderEngine>,
    pub(crate) acl: Mutex<AclLog>,
    state: Mutex<RunState>,
    pub(crate) wake: Notify,
    pub(crate) rescan: Notify,
    pub(crate) cancel: CancellationToken,
}

impl FolderRt {
    pub(crate) fn engine(&self) -> FolderEngine {
        read(&self.engine).clone()
    }

    pub(crate) fn record(&self) -> FolderRecord {
        read(&self.engine).record().clone()
    }

    pub(crate) fn view(&self) -> AclView {
        lock(&self.acl).view().clone()
    }
}

impl Node {
    /// Creates a folder at `path` owned by this persona and starts syncing it.
    ///
    /// `path` is created when missing. Fails when the label is empty, another folder
    /// uses the path, or the store or file system fails.
    pub async fn create_folder(
        &self,
        label: &str,
        path: &Path,
        kind: FolderKind,
        write_mode: WriteMode,
    ) -> Result<FolderSummary> {
        if label.trim().is_empty() {
            return Err(NodeError::BadRequest("label must not be empty".into()));
        }
        let root = self.prepare_root(path)?;
        let persona = self.persona();
        let (genesis, id) = create_folder(&persona.secret, label, now(), write_mode.to_wire());
        let rec = FolderRecord {
            id,
            label: label.to_owned(),
            path: root,
            kind,
            write_mode,
            genesis: genesis.encode_to_vec(),
            local_index_id: fresh_index_id(),
            versions_keep: self.config().sync.versions_keep,
            paused: false,
        };
        self.store().put_folder(&rec)?;
        let rt = self.add_runtime(rec)?;
        self.signal(Signal::Folders);
        self.summary(&rt).await
    }

    /// Every folder's summary.
    ///
    /// Fails when the store cannot be read.
    pub async fn folders(&self) -> Result<Vec<FolderSummary>> {
        let rts: Vec<Arc<FolderRt>> = lock(&self.inner.folders).values().cloned().collect();
        let mut out = Vec::with_capacity(rts.len());
        for rt in rts {
            out.push(self.summary(&rt).await?);
        }
        Ok(out)
    }

    /// One folder's summary with its members and member devices.
    ///
    /// Fails when the folder is unknown or the store cannot be read.
    pub async fn folder(&self, id: FolderId) -> Result<FolderDetail> {
        let rt = self.runtime(id)?;
        let summary = self.summary(&rt).await?;
        let members = self.members(id)?;
        let personas: BTreeSet<String> = members.iter().map(|m| m.persona_id.clone()).collect();
        let devices = self
            .devices()?
            .into_iter()
            .filter(|d| personas.contains(&d.persona_id))
            .collect();
        Ok(FolderDetail {
            summary,
            members,
            devices,
        })
    }

    /// Changes a folder's settings.
    ///
    /// Fails when the folder is unknown or the store cannot be written.
    pub async fn patch_folder(&self, id: FolderId, patch: FolderPatch) -> Result<FolderSummary> {
        let rt = self.runtime(id)?;
        let mut rec = rt.record();
        if let Some(p) = patch.paused {
            rec.paused = p;
        }
        if let Some(k) = patch.kind {
            rec.kind = k;
        }
        if let Some(v) = patch.versions_keep {
            rec.versions_keep = v;
        }
        self.store().put_folder(&rec)?;
        *write(&rt.engine) = FolderEngine::new(
            self.store().clone(),
            rec,
            self.inner.device,
            self.inner.device_sk.clone(),
        );
        rt.rescan.notify_one();
        self.signal(Signal::Folders);
        self.summary(&rt).await
    }

    /// Stops syncing a folder and forgets its index. Files on disk stay.
    ///
    /// Fails when the folder is unknown or the store cannot be written.
    pub fn remove_folder(&self, id: FolderId) -> Result<()> {
        let rt = lock(&self.inner.folders)
            .remove(&id)
            .ok_or_else(|| NodeError::NotFound(format!("folder {id}")))?;
        rt.cancel.cancel();
        self.store().remove_folder(id)?;
        self.signal(Signal::Folders);
        Ok(())
    }

    /// Asks a folder, or every folder when `id` is `None`, to rescan soon.
    ///
    /// Fails when the folder is unknown.
    pub fn rescan(&self, id: Option<FolderId>) -> Result<()> {
        match id {
            Some(id) => self.runtime(id)?.rescan.notify_one(),
            None => {
                for rt in lock(&self.inner.folders).values() {
                    rt.rescan.notify_one();
                }
            }
        }
        Ok(())
    }

    pub(crate) fn runtime(&self, id: FolderId) -> Result<Arc<FolderRt>> {
        lock(&self.inner.folders)
            .get(&id)
            .cloned()
            .ok_or_else(|| NodeError::NotFound(format!("folder {id}")))
    }

    pub(crate) fn runtimes(&self) -> Vec<Arc<FolderRt>> {
        lock(&self.inner.folders).values().cloned().collect()
    }

    pub(crate) fn load_folders(&self) -> Result<()> {
        for rec in self.store().folders()? {
            self.add_runtime(rec)?;
        }
        Ok(())
    }

    pub(crate) fn add_runtime(&self, rec: FolderRecord) -> Result<Arc<FolderRt>> {
        let acl = AclLog::load(self.store(), rec.id)?;
        let id = rec.id;
        let engine = FolderEngine::new(
            self.store().clone(),
            rec,
            self.inner.device,
            self.inner.device_sk.clone(),
        );
        let rt = Arc::new(FolderRt {
            id,
            engine: RwLock::new(engine),
            acl: Mutex::new(acl),
            state: Mutex::new(RunState::Idle),
            wake: Notify::new(),
            rescan: Notify::new(),
            cancel: self.inner.cancel.child_token(),
        });
        lock(&self.inner.folders).insert(id, Arc::clone(&rt));
        if self.net().is_some() {
            self.spawn_folder_loop(Arc::clone(&rt));
        }
        Ok(rt)
    }

    pub(crate) fn spawn_folder_loop(&self, rt: Arc<FolderRt>) {
        self.spawn(folder_loop(self.clone(), rt));
    }

    pub(crate) fn prepare_root(&self, path: &Path) -> Result<std::path::PathBuf> {
        if !path.is_absolute() {
            return Err(NodeError::BadRequest("folder path must be absolute".into()));
        }
        if path.components().any(|c| c == Component::ParentDir) {
            return Err(NodeError::BadRequest(
                "folder path must not contain ..".into(),
            ));
        }
        let root = canonical(path)?;
        let state = canonical(self.state_dir())?;
        if root.starts_with(&state) || state.starts_with(&root) {
            return Err(NodeError::BadRequest(
                "the path is inside, equal to or contains the node's state directory".into(),
            ));
        }
        let overlaps = self.runtimes().iter().any(|rt| {
            let other = rt.record().path;
            root.starts_with(&other) || other.starts_with(&root)
        });
        if overlaps {
            return Err(NodeError::Conflict(
                "the path is inside, equal to or contains another folder".into(),
            ));
        }
        fs::create_dir_all(&root).map_err(NodeError::io(format!("create {}", root.display())))?;
        Ok(root)
    }

    pub(crate) async fn summary(&self, rt: &Arc<FolderRt>) -> Result<FolderSummary> {
        let engine = rt.engine();
        let status = blocking(move || Ok(engine.status()?)).await?;
        let rec = rt.record();
        let view = rt.view();
        let me = self.persona_id();
        let members = view.members().iter().filter(|m| !m.invite).count();
        let connected = self.active_peers(rt.id).len();
        let state = if rec.paused {
            RunState::Paused
        } else {
            *lock(&rt.state)
        };
        Ok(FolderSummary {
            id: rec.id.to_string(),
            label: rec.label.clone(),
            path: rec.path.display().to_string(),
            kind: kind_text(rec.kind).to_owned(),
            write_mode: mode_text(rec.write_mode).to_owned(),
            role: role_text(best_role(&view, me, now())).to_owned(),
            state: state.text().to_owned(),
            local_files: count(status.local_files),
            global_files: count(status.global_files),
            global_bytes: status.global_bytes,
            need_files: count(status.need_files),
            need_bytes: status.need_bytes,
            conflicts: count(status.conflicts),
            members: count(members).saturating_add(1),
            devices_connected: count(connected),
            paused: rec.paused,
            last_error: status.last_error,
        })
    }

    fn set_state(&self, rt: &FolderRt, state: RunState) {
        let changed = {
            let mut s = lock(&rt.state);
            let changed = *s != state;
            *s = state;
            changed
        };
        if changed {
            let id = rt.id.to_string();
            self.inner
                .telemetry
                .emit("folder_state", Some(&id), json!({ "state": state.text() }));
        }
    }
}

/// The best role `persona` holds anywhere in the folder at `now`.
pub(crate) fn best_role(view: &AclView, persona: PersonaId, now: i64) -> Role {
    if persona == view.owner() {
        return Role::Owner;
    }
    view.members()
        .iter()
        .filter(|m| !m.invite && m.persona == persona && (m.expires_at == 0 || m.expires_at > now))
        .fold(Role::None, |acc, m| acc.max(m.role))
}

/// Whether `persona` holds any role in the folder at `now` (pxp-v1 section 4, step 2).
// REQ-SHR-005, REQ-SHR-006
pub(crate) fn has_any_role(view: &AclView, persona: PersonaId, now: i64) -> bool {
    best_role(view, persona, now) != Role::None
}

async fn folder_loop(node: Node, rt: Arc<FolderRt>) {
    let mut watcher = rt.engine().watch().ok();
    let secs = node.config().sync.rescan_interval_s;
    let mut interval = tokio::time::interval(Duration::from_secs(secs));
    let mut scan = true;
    loop {
        if rt.cancel.is_cancelled() {
            return;
        }
        if rt.record().paused {
            node.set_state(&rt, RunState::Paused);
        } else {
            if scan {
                run_scan(&node, &rt).await;
            }
            run_pull(&node, &rt).await;
        }
        scan = tokio::select! {
            () = rt.cancel.cancelled() => return,
            () = next_watch(&mut watcher) => true,
            _ = interval.tick() => true,
            () = rt.rescan.notified() => true,
            () = rt.wake.notified() => false,
        };
    }
}

async fn next_watch(w: &mut Option<Receiver<()>>) {
    match w {
        Some(rx) => {
            if rx.recv().await.is_none() {
                *w = None;
                std::future::pending::<()>().await;
            }
        }
        None => std::future::pending::<()>().await,
    }
}

// REQ-SYN-010, REQ-RMT-003
async fn run_scan(node: &Node, rt: &Arc<FolderRt>) {
    node.set_state(rt, RunState::Scanning);
    match rt.engine().scan().await {
        Ok(report) => {
            if report.changed.saturating_add(report.deleted) > 0 {
                node.signal(Signal::LocalIndex(rt.id));
            }
            if report.lease_violations > 0 {
                node.inner.telemetry.incr(
                    "lease_violations",
                    u64::try_from(report.lease_violations).unwrap_or(0),
                );
            }
            node.set_state(rt, RunState::Idle);
        }
        Err(e) => {
            tracing::warn!(folder = %rt.id, error = %e, "scan failed");
            node.set_state(rt, RunState::Error);
        }
    }
}

// REQ-SYN-001, REQ-SYN-004
async fn run_pull(node: &Node, rt: &Arc<FolderRt>) {
    let engine = rt.engine();
    let probe = engine.clone();
    let need = match blocking(move || Ok(probe.need()?)).await {
        Ok(n) => n,
        Err(e) => {
            tracing::warn!(folder = %rt.id, error = %e, "need computation failed");
            return;
        }
    };
    if need.is_empty() {
        return;
    }
    node.set_state(rt, RunState::Syncing);
    let source = PeerSource::new(node.clone(), rt.id);
    match engine.pull(&source).await {
        Ok(report) => {
            let failed: BTreeSet<&str> = report.errors.iter().map(|e| e.name.as_str()).collect();
            let folder = rt.id.to_string();
            let mut applied = 0u64;
            for g in need.iter().filter(|g| !failed.contains(g.name.as_str())) {
                applied = applied.saturating_add(1);
                let action = if g.deleted { "deleted" } else { "updated" };
                node.inner.telemetry.emit(
                    "file_synced",
                    Some(&folder),
                    json!({ "path": g.name, "action": action }),
                );
            }
            if report.conflicts > 0 {
                node.inner.telemetry.emit(
                    "conflict",
                    Some(&folder),
                    json!({ "count": report.conflicts }),
                );
            }
            node.inner.telemetry.incr("files_synced", applied);
            node.inner
                .telemetry
                .incr("blocks_fetched", count(report.fetched_blocks));
            node.inner
                .telemetry
                .incr("blocks_reused", count(report.reused_blocks));
            if applied > 0 || report.conflicts > 0 {
                node.signal(Signal::LocalIndex(rt.id));
            }
            let state = if report.errors.is_empty() {
                RunState::Idle
            } else {
                RunState::Error
            };
            node.set_state(rt, state);
        }
        Err(e) => {
            tracing::warn!(folder = %rt.id, error = %e, "pull failed");
            node.set_state(rt, RunState::Error);
        }
    }
}

fn canonical(path: &Path) -> Result<PathBuf> {
    let mut existing = path;
    let mut rest = Vec::new();
    while !existing.exists() {
        let (Some(parent), Some(name)) = (existing.parent(), existing.file_name()) else {
            break;
        };
        rest.push(name);
        existing = parent;
    }
    let mut root = existing
        .canonicalize()
        .map_err(NodeError::io(format!("resolve {}", path.display())))?;
    root.extend(rest.iter().rev());
    Ok(root)
}

fn fresh_index_id() -> u64 {
    let mut b = [0u8; 8];
    rand::fill(&mut b);
    u64::from_be_bytes(b).max(1)
}

fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::NodeConfig;

    // verifies REQ-API-001
    #[tokio::test]
    async fn create_patch_and_remove_folder() {
        let state = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let node = Node::open(state.path(), NodeConfig::default_for("a")).unwrap();
        let root = data.path().join("photos");
        let f = node
            .create_folder("Photos", &root, FolderKind::SendReceive, WriteMode::Open)
            .await
            .unwrap();
        assert_eq!(
            (f.role.as_str(), f.members, f.state.as_str()),
            ("owner", 1, "idle")
        );
        assert!(root.is_dir());
        let id: FolderId = f.id.parse().unwrap();
        let again = node
            .create_folder("Again", &root, FolderKind::SendReceive, WriteMode::Open)
            .await;
        assert!(matches!(again, Err(NodeError::Conflict(_))));
        let p = node
            .patch_folder(
                id,
                FolderPatch {
                    paused: Some(true),
                    kind: Some(FolderKind::OnDemand),
                    versions_keep: None,
                },
            )
            .await
            .unwrap();
        assert_eq!((p.state.as_str(), p.kind.as_str()), ("paused", "on_demand"));
        node.remove_folder(id).unwrap();
        assert!(node.folders().await.unwrap().is_empty());
    }

    // verifies REQ-SHR-005
    #[tokio::test]
    async fn a_folder_cannot_be_inside_or_contain_another() {
        let state = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let node = Node::open(state.path(), NodeConfig::default_for("a")).unwrap();
        let root = data.path().join("work");
        node.create_folder("Work", &root, FolderKind::SendReceive, WriteMode::Open)
            .await
            .unwrap();
        for overlapping in [root.join("shared"), data.path().to_path_buf()] {
            let nested = node
                .create_folder(
                    "Nested",
                    &overlapping,
                    FolderKind::SendReceive,
                    WriteMode::Open,
                )
                .await;
            assert!(
                matches!(nested, Err(NodeError::Conflict(_))),
                "{} accepted",
                overlapping.display()
            );
        }
        assert!(!root.join("shared").exists(), "a refused path was created");
        for near_state in [
            state.path().to_path_buf(),
            state.path().join("inside"),
            state.path().parent().unwrap().to_path_buf(),
        ] {
            let refused = node
                .create_folder(
                    "State",
                    &near_state,
                    FolderKind::SendReceive,
                    WriteMode::Open,
                )
                .await;
            assert!(
                matches!(refused, Err(NodeError::BadRequest(_))),
                "{} accepted",
                near_state.display()
            );
        }
        node.create_folder(
            "Next",
            &data.path().join("work2"),
            FolderKind::SendReceive,
            WriteMode::Open,
        )
        .await
        .unwrap();
    }
}
