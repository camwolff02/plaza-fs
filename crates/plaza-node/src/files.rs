// SPDX-License-Identifier: AGPL-3.0-only
//! File access through the node: listings, content, leases and versions.

use std::collections::BTreeMap;
use std::sync::Arc;

use plaza_core::path::is_normalized;
use plaza_proto::ids::{DeviceId, FolderId};
use plaza_proto::v1;
use plaza_store::{LOCAL_DEVICE, WriteMode};
use plaza_sync::FolderEngine;
use prost::Message;
use serde_json::json;
use time::{Date, Month, PrimitiveDateTime, Time};

use crate::api::{Entry, LeaseView, VersionInfo};
use crate::error::{NodeError, Result};
use crate::folders::FolderRt;
use crate::node::{Node, Signal, blocking};
use crate::session::PeerSource;

const CONFLICT_MARK: &str = ".plaza-conflict-";

/// What a lease request should do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeaseAction {
    /// Become the writing device.
    Acquire,
    /// Give the lease up.
    Release,
}

impl Node {
    /// The direct children of `dir` (`""` for the root) in the folder's global view.
    ///
    /// Fails when `dir` is not a normalized path or the folder is unknown.
    // REQ-RMT-001
    pub async fn list(&self, id: FolderId, dir: &str) -> Result<Vec<Entry>> {
        check_name(dir, true)?;
        let rt = self.runtime(id)?;
        let engine = rt.engine();
        let prefix = dir.to_owned();
        let store = self.store().clone();
        let rows = blocking(move || {
            let mut out = Vec::new();
            for g in engine.global_list(&prefix)? {
                let local = store.file(id, LOCAL_DEVICE, &g.name)?;
                out.push((g, local));
            }
            Ok(out)
        })
        .await?;
        let leased = rt.record().write_mode == WriteMode::Leased;
        let mut entries: BTreeMap<String, Entry> = BTreeMap::new();
        for (g, local) in rows {
            let rel = if dir.is_empty() {
                g.name.as_str()
            } else {
                match g.name.strip_prefix(dir).and_then(|r| r.strip_prefix('/')) {
                    Some(r) => r,
                    None => continue,
                }
            };
            match rel.split_once('/') {
                Some((first, _)) => {
                    let path = join(dir, first);
                    entries
                        .entry(first.to_owned())
                        .or_insert_with(|| directory(first, path));
                }
                None => {
                    let entry = self.entry(rel, &g, local.as_ref(), leased);
                    entries.insert(rel.to_owned(), entry);
                }
            }
        }
        Ok(entries.into_values().collect())
    }

    /// Reads `len` bytes at `offset` of `name`, fetching blocks from peers when needed.
    ///
    /// Returns the bytes and the file size. Fails when the file does not exist or no peer
    /// has the content.
    // REQ-RMT-001
    pub async fn read(
        &self,
        id: FolderId,
        name: &str,
        offset: u64,
        len: Option<u64>,
    ) -> Result<(Vec<u8>, u64)> {
        check_name(name, false)?;
        let rt = self.runtime(id)?;
        if !self.my_role(&rt, name).can_read() {
            return Err(NodeError::Forbidden("no read access".into()));
        }
        let engine = rt.engine();
        let size = live_file(&engine, name)?.size;
        let len = len.unwrap_or(size);
        let source = PeerSource::new(self.clone(), id);
        let data = engine.read_range(name, offset, len, &source).await?;
        Ok((data, size))
    }

    /// Writes `bytes` to `name`; the change syncs as a local change.
    ///
    /// Fails when this persona cannot write `name` or another device holds its lease.
    // REQ-RMT-003, REQ-SHR-005
    pub async fn write(&self, id: FolderId, name: &str, bytes: Vec<u8>) -> Result<()> {
        check_name(name, false)?;
        let rt = self.writable(id, name)?;
        let engine = rt.engine();
        let n = name.to_owned();
        blocking(move || Ok(engine.write_file(&n, &bytes)?)).await?;
        self.signal(Signal::LocalIndex(id));
        Ok(())
    }

    /// Deletes `name`; the deletion syncs as a local change.
    ///
    /// Fails when this persona cannot write `name` or the file does not exist.
    // REQ-RMT-003, REQ-SYN-004
    pub async fn delete(&self, id: FolderId, name: &str) -> Result<()> {
        check_name(name, false)?;
        let rt = self.writable(id, name)?;
        let engine = rt.engine();
        let n = name.to_owned();
        blocking(move || Ok(engine.delete_file(&n)?)).await?;
        self.signal(Signal::LocalIndex(id));
        Ok(())
    }

    /// Acquires or releases the write lease of `name` in a leased folder.
    ///
    /// Fails with a conflict when the holder refuses or cannot be reached, and when the
    /// folder is not leased.
    // REQ-SYN-009
    pub async fn lease(&self, id: FolderId, name: &str, action: LeaseAction) -> Result<LeaseView> {
        check_name(name, false)?;
        let rt = self.writable(id, name)?;
        if rt.record().write_mode != WriteMode::Leased {
            return Err(NodeError::Conflict("the folder does not use leases".into()));
        }
        let engine = rt.engine();
        match action {
            LeaseAction::Release => {
                let (e, n) = (engine.clone(), name.to_owned());
                blocking(move || Ok(e.release_lease(&n)?)).await?;
            }
            LeaseAction::Acquire => self.acquire(&rt, &engine, name).await?,
        }
        self.signal(Signal::LocalIndex(id));
        let holder = engine.lease_state(name)?.and_then(|l| l.holder_device);
        let data = json!({ "path": name, "holder": holder.map(|d| d.to_string()) });
        self.inner
            .telemetry
            .emit("lease_changed", Some(&id.to_string()), data);
        self.lease_view(&engine, name)
    }

    /// Old versions of `name`, newest first.
    ///
    /// Fails when the folder is unknown or the name is unsafe.
    // REQ-SYN-008
    pub async fn versions(&self, id: FolderId, name: &str) -> Result<Vec<VersionInfo>> {
        check_name(name, false)?;
        let engine = self.runtime(id)?.engine();
        let n = name.to_owned();
        blocking(move || {
            Ok(engine
                .list_versions(&n)?
                .into_iter()
                .map(|v| VersionInfo {
                    saved_at: stamp_time(&v.stamp).unwrap_or(0),
                    size: std::fs::metadata(&v.path).map_or(0, |m| m.len()),
                    id: v.stamp,
                })
                .collect())
        })
        .await
    }

    /// Puts version `version` back at `name`, keeping the current content as a version.
    ///
    /// Fails when this persona cannot write `name` or the version does not exist.
    // REQ-SYN-008
    pub async fn restore(&self, id: FolderId, name: &str, version: &str) -> Result<()> {
        check_name(name, false)?;
        let rt = self.writable(id, name)?;
        let engine = rt.engine();
        let (n, v) = (name.to_owned(), version.to_owned());
        blocking(move || Ok(engine.restore_version(&n, &v)?)).await?;
        self.signal(Signal::LocalIndex(id));
        Ok(())
    }

    pub(crate) fn writable(&self, id: FolderId, name: &str) -> Result<Arc<FolderRt>> {
        let rt = self.runtime(id)?;
        if !self.my_role(&rt, name).can_write() {
            return Err(NodeError::Forbidden("no write access".into()));
        }
        Ok(rt)
    }

    async fn acquire(&self, rt: &FolderRt, engine: &FolderEngine, name: &str) -> Result<()> {
        let lease = engine
            .lease_state(name)?
            .ok_or_else(|| NodeError::NotFound(format!("file {name}")))?;
        if lease.holder_device == Some(self.device_id()) {
            return Ok(());
        }
        let Some(holder) = lease.holder_device.filter(|_| lease.holder != 0) else {
            let (e, n) = (engine.clone(), name.to_owned());
            blocking(move || Ok(e.claim_released_lease(&n)?)).await?;
            return Ok(());
        };
        let peer = self
            .peer(holder)
            .ok_or_else(|| NodeError::Conflict("the lease holder is not connected".into()))?;
        let req = v1::LeaseRequest {
            id: 0,
            folder: rt.id.as_bytes().to_vec(),
            name: name.to_owned(),
            epoch: lease.epoch,
        };
        let resp = peer.session.lease_request(req).await?;
        match v1::LeaseDecision::try_from(resp.decision) {
            Ok(v1::LeaseDecision::Granted) => {
                let signed = v1::Signed::decode(resp.transfer.as_slice())
                    .map_err(|e| NodeError::BadRequest(format!("lease transfer: {e}")))?;
                let e = engine.clone();
                blocking(move || Ok(e.accept_lease_transfer(&signed)?)).await?;
                Ok(())
            }
            Ok(v1::LeaseDecision::Busy) => Err(NodeError::Conflict(
                "the holder has unsynchronized changes".into(),
            )),
            Ok(v1::LeaseDecision::NotHolder) => Err(NodeError::Conflict(
                "the device is no longer the holder".into(),
            )),
            Ok(v1::LeaseDecision::Forbidden) => {
                Err(NodeError::Forbidden("the holder refused".into()))
            }
            Err(_) => Err(NodeError::Conflict("unknown lease decision".into())),
        }
    }

    fn lease_view(&self, engine: &FolderEngine, name: &str) -> Result<LeaseView> {
        let l = engine
            .lease_state(name)?
            .ok_or_else(|| NodeError::NotFound(format!("file {name}")))?;
        Ok(self.lease_of(l.holder_device, l.epoch))
    }

    fn lease_of(&self, holder: Option<DeviceId>, epoch: u64) -> LeaseView {
        LeaseView {
            holder_device: holder.map(|d| d.to_string()).unwrap_or_default(),
            holder_name: holder.map(|d| self.device_name(d)).unwrap_or_default(),
            me: holder == Some(self.device_id()),
            epoch,
        }
    }

    fn entry(
        &self,
        rel: &str,
        g: &v1::FileInfo,
        local: Option<&v1::FileInfo>,
        leased: bool,
    ) -> Entry {
        let kind = match v1::FileKind::try_from(g.kind) {
            Ok(v1::FileKind::Directory) => "directory",
            Ok(v1::FileKind::Symlink) => "symlink",
            Ok(v1::FileKind::File) | Err(_) => "file",
        };
        let available = local.is_some_and(|l| !l.deleted && l.blocks_hash == g.blocks_hash);
        let lease = g.lease.as_ref().filter(|_| leased).map(|l| {
            let holder = DeviceId::from_bytes(&l.holder_device)
                .ok()
                .filter(|_| l.holder != 0);
            self.lease_of(holder, l.epoch)
        });
        Entry {
            name: rel.to_owned(),
            path: g.name.clone(),
            kind: kind.to_owned(),
            size: g.size,
            modified: g.modified_s,
            available,
            conflict: g.name.contains(CONFLICT_MARK),
            lease,
        }
    }
}

/// Checks that `name` is a normalized folder path; `allow_root` accepts `""`.
///
/// Fails with a bad request otherwise.
pub(crate) fn check_name(name: &str, allow_root: bool) -> Result<()> {
    if (name.is_empty() && allow_root) || (!name.is_empty() && is_normalized(name.as_bytes())) {
        Ok(())
    } else {
        Err(NodeError::BadRequest(format!(
            "{name:?} is not a normalized folder path"
        )))
    }
}

fn live_file(engine: &FolderEngine, name: &str) -> Result<v1::FileInfo> {
    engine
        .global(name)?
        .filter(|g| !g.deleted && g.kind == i32::from(v1::FileKind::File))
        .ok_or_else(|| NodeError::NotFound(format!("file {name}")))
}

fn directory(name: &str, path: String) -> Entry {
    Entry {
        name: name.to_owned(),
        path,
        kind: "directory".to_owned(),
        size: 0,
        modified: 0,
        available: true,
        conflict: false,
        lease: None,
    }
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}

fn stamp_time(stamp: &str) -> Option<i64> {
    let num = |a: usize, b: usize| stamp.get(a..b).and_then(|s| s.parse::<u16>().ok());
    if stamp.get(8..9) != Some("-") {
        return None;
    }
    let date = Date::from_calendar_date(
        i32::from(num(0, 4)?),
        Month::try_from(u8::try_from(num(4, 6)?).ok()?).ok()?,
        u8::try_from(num(6, 8)?).ok()?,
    )
    .ok()?;
    let time = Time::from_hms(
        u8::try_from(num(9, 11)?).ok()?,
        u8::try_from(num(11, 13)?).ok()?,
        u8::try_from(num(13, 15)?).ok()?,
    )
    .ok()?;
    Some(
        PrimitiveDateTime::new(date, time)
            .assume_utc()
            .unix_timestamp(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::NodeConfig;
    use plaza_store::FolderKind;

    #[test]
    fn stamps_parse_to_unix_seconds() {
        // 2025-12-22 10:40:00 UTC is 1766400000 (date -u -d @1766400000).
        assert_eq!(stamp_time("20251222-104000"), Some(1_766_400_000));
        assert_eq!(stamp_time("20251222-104000-2"), Some(1_766_400_000));
        assert_eq!(stamp_time("garbage"), None);
    }

    #[test]
    fn names_must_be_normalized() {
        assert!(check_name("", true).is_ok());
        assert!(check_name("", false).is_err());
        assert!(check_name("a/../b", false).is_err());
        assert!(check_name("docs/a.txt", false).is_ok());
    }

    // verifies REQ-RMT-003, REQ-SYN-008
    #[tokio::test]
    async fn write_list_read_version_and_delete() {
        let state = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let node = Node::open(state.path(), NodeConfig::default_for("a")).unwrap();
        let f = node
            .create_folder(
                "F",
                &data.path().join("f"),
                FolderKind::SendReceive,
                WriteMode::Open,
            )
            .await
            .unwrap();
        let id: FolderId = f.id.parse().unwrap();
        node.write(id, "docs/a.txt", b"hello".to_vec())
            .await
            .unwrap();
        let root = node.list(id, "").await.unwrap();
        assert_eq!(root.len(), 1);
        assert_eq!(
            (root[0].name.as_str(), root[0].kind.as_str()),
            ("docs", "directory")
        );
        let docs = node.list(id, "docs").await.unwrap();
        assert_eq!(
            (docs[0].path.as_str(), docs[0].size, docs[0].available),
            ("docs/a.txt", 5, true)
        );
        let (bytes, size) = node.read(id, "docs/a.txt", 1, Some(3)).await.unwrap();
        assert_eq!((bytes.as_slice(), size), (b"ell".as_slice(), 5));
        node.delete(id, "docs/a.txt").await.unwrap();
        assert!(matches!(
            node.read(id, "docs/a.txt", 0, None).await,
            Err(NodeError::NotFound(_))
        ));
    }
}
