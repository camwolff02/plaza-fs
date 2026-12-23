// SPDX-License-Identifier: AGPL-3.0-only
//! The folder engine: one folder's scanner, puller, versions and on-demand reads.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use data_encoding::HEXLOWER;
use plaza_core::blocks::block_offset;
use plaza_core::path::covers;
use plaza_proto::ids::{DeviceId, FolderId};
use plaza_proto::keys::SecretKey;
use plaza_proto::v1;
use plaza_store::{FolderRecord, LOCAL_DEVICE, Store, WriteMode};
use tokio::sync::mpsc::Receiver;

use crate::error::{Result, SyncError, io};
use crate::fsutil::{
    CONFLICT_MARK, STATE_DIR, exists, now_unix, read_only, read_range, safe_target, tmp_path,
};
use crate::global::{global, is_needed, lease_ctx, winner};
use crate::ignore::Ignore;
use crate::puller::{self, BlockSource, PullReport, discard, discard_later, validate_blocks};
use crate::scanner::{self, ScanReport};
use crate::versioner::{FileVersion, Versioner};

/// Counters describing one folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderStatus {
    /// Live local entries.
    pub local_files: usize,
    /// Bytes in live local files.
    pub local_bytes: u64,
    /// Live global entries.
    pub global_files: usize,
    /// Bytes in live global files.
    pub global_bytes: u64,
    /// Entries the puller would apply.
    pub need_files: usize,
    /// Bytes the puller would write.
    pub need_bytes: u64,
    /// Live local names that are conflict copies.
    pub conflicts: usize,
    /// Unix seconds of the last finished scan.
    pub last_scan: Option<i64>,
    /// The last scan or pull error.
    pub last_error: Option<String>,
}

/// The sync engine of one folder. Clones share state.
#[derive(Clone, Debug)]
pub struct FolderEngine {
    inner: Arc<Inner>,
}

#[derive(Debug, Default)]
struct RunState {
    last_scan: Option<i64>,
    last_error: Option<String>,
}

enum ReadPlan {
    Done(Vec<u8>),
    Fetch(v1::FileInfo, u64),
}

#[derive(Debug)]
pub(crate) struct Inner {
    pub(crate) store: Store,
    pub(crate) rec: FolderRecord,
    pub(crate) local: DeviceId,
    pub(crate) short: u64,
    pub(crate) sk: SecretKey,
    run: Mutex<RunState>,
}

impl FolderEngine {
    /// Creates the engine for `record`, acting as `local_device` with its secret key.
    pub fn new(
        store: Store,
        record: FolderRecord,
        local_device: DeviceId,
        local_sk: SecretKey,
    ) -> Self {
        let inner = Inner {
            store,
            rec: record,
            local: local_device,
            short: local_device.short_id().value(),
            sk: local_sk,
            run: Mutex::new(RunState::default()),
        };
        Self {
            inner: Arc::new(inner),
        }
    }

    /// The folder record.
    pub fn record(&self) -> &FolderRecord {
        &self.inner.rec
    }

    pub(crate) fn inner(&self) -> &Inner {
        &self.inner
    }

    pub(crate) async fn blocking<T, F>(&self, f: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&Inner) -> Result<T> + Send + 'static,
    {
        let me = self.clone();
        tokio::task::spawn_blocking(move || f(&me.inner)).await?
    }

    /// Scans the whole folder on a blocking thread. Fails on a store or root I/O error.
    pub async fn scan(&self) -> Result<ScanReport> {
        let me = self.clone();
        tokio::task::spawn_blocking(move || me.scan_blocking()).await?
    }

    /// Scans the whole folder on the calling thread. Fails on a store or root I/O error.
    pub fn scan_blocking(&self) -> Result<ScanReport> {
        let r = scanner::scan(&self.inner, None);
        self.inner.finished(r.as_ref().err(), true);
        r
    }

    /// Scans `name` and its ancestors and, for a directory, its contents.
    pub fn scan_path(&self, name: &str) -> Result<ScanReport> {
        scanner::scan(&self.inner, Some(name))
    }

    /// The global entries the puller would apply.
    pub fn need(&self) -> Result<Vec<v1::FileInfo>> {
        crate::global::need(&self.inner, &Ignore::load(self.inner.root())?)
    }

    /// Applies every needed entry. Per-entry failures are in the report.
    pub async fn pull<S: BlockSource>(&self, source: &S) -> Result<PullReport> {
        let r = puller::pull(self, source).await;
        self.inner.finished(r.as_ref().err(), false);
        r
    }

    /// The global entry for `name`.
    pub fn global(&self, name: &str) -> Result<Option<v1::FileInfo>> {
        global(&self.inner, name)
    }

    /// Live global entries under `prefix` (empty for all), sorted by name.
    pub fn global_list(&self, prefix: &str) -> Result<Vec<v1::FileInfo>> {
        let mut out = Vec::new();
        for name in self.inner.store.names(self.inner.folder())? {
            if !covers(prefix.as_bytes(), name.as_bytes()) {
                continue;
            }
            if let Some(g) = global(&self.inner, &name)?.filter(|g| !g.deleted) {
                out.push(g);
            }
        }
        Ok(out)
    }

    /// Counters for the folder.
    pub fn status(&self) -> Result<FolderStatus> {
        let e = &self.inner;
        let mut s = FolderStatus::default();
        let ignore = Ignore::load(e.root())?;
        let need_all = !matches!(e.rec.kind, plaza_store::FolderKind::SendOnly);
        for name in e.store.names(e.folder())? {
            let entries = e.store.entries(e.folder(), &name)?;
            let local = entries
                .iter()
                .find(|(d, _)| *d == LOCAL_DEVICE)
                .map(|(_, f)| f)
                .filter(|f| !f.deleted);
            if let Some(l) = local {
                s.local_files = s.local_files.saturating_add(1);
                s.local_bytes = s.local_bytes.saturating_add(l.size);
                if name.contains(CONFLICT_MARK) {
                    s.conflicts = s.conflicts.saturating_add(1);
                }
            }
            let Some(g) = winner(lease_ctx(e), &entries) else {
                continue;
            };
            if !g.deleted {
                s.global_files = s.global_files.saturating_add(1);
                s.global_bytes = s.global_bytes.saturating_add(g.size);
            }
            let local_any = entries
                .iter()
                .find(|(d, _)| *d == LOCAL_DEVICE)
                .map(|(_, f)| f);
            if need_all && !ignore.is_ignored(&name) && is_needed(local_any, &g) {
                s.need_files = s.need_files.saturating_add(1);
                s.need_bytes = s.need_bytes.saturating_add(g.size);
            }
        }
        let run = e
            .run
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        s.last_scan = run.last_scan;
        s.last_error = run.last_error.clone();
        Ok(s)
    }

    /// Writes `bytes` to `name` atomically, then scans that path.
    ///
    /// Fails when the name is unsafe, or in a leased folder when another device holds the lease.
    pub fn write_file(&self, name: &str, bytes: &[u8]) -> Result<ScanReport> {
        let e = &self.inner;
        let target = safe_target(e.root(), name)?;
        e.check_writable(name)?;
        let tmp = tmp_path(e.root())?;
        let written = File::create(&tmp)
            .and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()))
            .map_err(io(&tmp))
            .and_then(|()| crate::fsutil::ensure_parent(&target))
            .and_then(|()| fs::rename(&tmp, &target).map_err(io(&tmp)));
        if let Err(err) = written {
            discard(&tmp);
            return Err(err);
        }
        self.scan_path(name)
    }

    /// Deletes `name` (a file, symlink or empty directory), then scans that path.
    pub fn delete_file(&self, name: &str) -> Result<ScanReport> {
        let e = &self.inner;
        let target = safe_target(e.root(), name)?;
        e.check_writable(name)?;
        let meta = exists(&target)?.ok_or_else(|| SyncError::NoSuchFile(name.to_string()))?;
        if meta.is_dir() {
            fs::remove_dir(&target).map_err(io(&target))?;
        } else {
            fs::remove_file(&target).map_err(io(&target))?;
        }
        self.scan_path(name)
    }

    /// Old versions of `name`, newest first.
    pub fn list_versions(&self, name: &str) -> Result<Vec<FileVersion>> {
        safe_target(self.inner.root(), name)?;
        self.inner.versioner().list(name)
    }

    /// Puts the version with `stamp` back at `name`, keeping the current file as a version.
    pub fn restore_version(&self, name: &str, stamp: &str) -> Result<ScanReport> {
        let e = &self.inner;
        let target = safe_target(e.root(), name)?;
        e.check_writable(name)?;
        let version = e
            .versioner()
            .list(name)?
            .into_iter()
            .find(|v| v.stamp == stamp)
            .ok_or_else(|| SyncError::NoSuchFile(format!("{name}~{stamp}")))?;
        let tmp = tmp_path(e.root())?;
        let restored = fs::copy(&version.path, &tmp)
            .and_then(|_| File::open(&tmp).and_then(|f| f.sync_all()))
            .map_err(io(&tmp))
            .and_then(|()| match exists(&target)? {
                Some(_) => e.versioner().archive(&target, name),
                None => Ok(()),
            })
            .and_then(|()| crate::fsutil::ensure_parent(&target))
            .and_then(|()| fs::rename(&tmp, &target).map_err(io(&tmp)));
        if let Err(err) = restored {
            discard(&tmp);
            return Err(err);
        }
        self.scan_path(name)
    }

    /// Reads `len` bytes of the global version of `name` at `offset`.
    ///
    /// Serves from the folder or the on-demand cache when they hold that version, and
    /// otherwise fetches and verifies the covering blocks (REQ-RMT-001, REQ-SYN-002).
    pub async fn read_range<S: BlockSource>(
        &self,
        name: &str,
        offset: u64,
        len: u64,
        source: &S,
    ) -> Result<Vec<u8>> {
        let n = name.to_string();
        let (g, end) = match self.blocking(move |e| e.plan_read(&n, offset, len)).await? {
            ReadPlan::Done(data) => return Ok(data),
            ReadPlan::Fetch(g, end) => (g, end),
        };
        let first = offset
            .checked_div(u64::from(g.block_size))
            .ok_or(SyncError::Overflow("block size"))?;
        let mut report = PullReport::default();
        let mut out = Vec::new();
        for i in usize::try_from(first).unwrap_or(usize::MAX)..g.blocks.len() {
            let index = u64::try_from(i).map_err(|_| SyncError::Overflow("block index"))?;
            let start =
                block_offset(index, g.block_size).ok_or(SyncError::Overflow("block offset"))?;
            if start >= end {
                break;
            }
            let data = puller::block(self, source, &g, i, &mut report).await?;
            let from = usize::try_from(offset.saturating_sub(start)).unwrap_or(0);
            let to = usize::try_from(end.saturating_sub(start))
                .unwrap_or(usize::MAX)
                .min(data.len());
            out.extend_from_slice(data.get(from..to).unwrap_or_default());
        }
        Ok(out)
    }

    /// Downloads the global version of `name` into `.plaza/cache/` and returns its path.
    pub async fn materialize<S: BlockSource>(&self, name: &str, source: &S) -> Result<PathBuf> {
        let n = name.to_string();
        let planned = self
            .blocking(move |e| {
                let g = e.live_global(&n)?;
                if let Some(path) = e.complete_copy(&g)? {
                    return Ok(Err(path));
                }
                validate_blocks(&g)?;
                let cache = e.cache_path(&g);
                Ok(Ok((g, tmp_path(e.root())?, cache)))
            })
            .await?;
        let (g, tmp, cache) = match planned {
            Ok(p) => p,
            Err(path) => return Ok(path),
        };
        let mut report = PullReport::default();
        let r = match puller::assemble(self, source, &g, &tmp, &mut report).await {
            Ok(()) => {
                let (t, c) = (tmp.clone(), cache.clone());
                self.blocking(move |_| {
                    crate::fsutil::ensure_parent(&c)?;
                    fs::rename(&t, &c).map_err(io(&t))
                })
                .await
            }
            Err(err) => Err(err),
        };
        if let Err(err) = r {
            discard_later(self, tmp).await;
            return Err(err);
        }
        Ok(cache)
    }

    /// Watches the folder root; see [`crate::watch::watch`].
    pub fn watch(&self) -> Result<Receiver<()>> {
        crate::watch::watch(self.inner.root())
    }
}

impl Inner {
    pub(crate) fn root(&self) -> &Path {
        &self.rec.path
    }

    pub(crate) fn folder(&self) -> FolderId {
        self.rec.id
    }

    pub(crate) fn leased(&self) -> bool {
        self.rec.write_mode == WriteMode::Leased
    }

    pub(crate) fn holds(&self, f: &v1::FileInfo) -> bool {
        f.lease.as_ref().is_none_or(|l| l.holder == self.short)
    }

    pub(crate) fn local_file(&self, name: &str) -> Result<Option<v1::FileInfo>> {
        Ok(self.store.file(self.folder(), LOCAL_DEVICE, name)?)
    }

    pub(crate) fn record(&self, f: v1::FileInfo) -> Result<()> {
        self.store.put_local(self.folder(), vec![f])?;
        Ok(())
    }

    pub(crate) fn versioner(&self) -> Versioner<'_> {
        Versioner::new(self.root(), self.rec.versions_keep)
    }

    pub(crate) fn mode_for(&self, g: &v1::FileInfo) -> u32 {
        let nonholder = self.leased() && g.kind == i32::from(v1::FileKind::File) && !self.holds(g);
        if nonholder {
            read_only(g.permissions)
        } else {
            g.permissions
        }
    }

    fn check_writable(&self, name: &str) -> Result<()> {
        if !self.leased() {
            return Ok(());
        }
        match self.local_file(name)? {
            Some(l) if !l.deleted && l.kind == i32::from(v1::FileKind::File) && !self.holds(&l) => {
                Err(SyncError::LeaseNotHeld(name.to_string()))
            }
            Some(_) | None => Ok(()),
        }
    }

    fn plan_read(&self, name: &str, offset: u64, len: u64) -> Result<ReadPlan> {
        let g = self.live_global(name)?;
        let end = offset.saturating_add(len).min(g.size);
        if offset >= end {
            return Ok(ReadPlan::Done(Vec::new()));
        }
        let want = u32::try_from(end.saturating_sub(offset))
            .map_err(|_| SyncError::Overflow("read length"))?;
        if let Some(path) = self.complete_copy(&g)? {
            return Ok(ReadPlan::Done(read_range(&path, offset, want)?));
        }
        validate_blocks(&g)?;
        Ok(ReadPlan::Fetch(g, end))
    }

    fn live_global(&self, name: &str) -> Result<v1::FileInfo> {
        global(self, name)?
            .filter(|g| !g.deleted && g.kind == i32::from(v1::FileKind::File))
            .ok_or_else(|| SyncError::NoSuchFile(name.to_string()))
    }

    fn cache_path(&self, g: &v1::FileInfo) -> PathBuf {
        self.root()
            .join(STATE_DIR)
            .join("cache")
            .join(HEXLOWER.encode(&g.blocks_hash))
    }

    fn complete_copy(&self, g: &v1::FileInfo) -> Result<Option<PathBuf>> {
        if let Some(l) = self.local_file(&g.name)?
            && !l.deleted
            && l.blocks_hash == g.blocks_hash
        {
            let path = safe_target(self.root(), &g.name)?;
            if crate::fsutil::disk_matches(&path, Some(&l))? {
                return Ok(Some(path));
            }
        }
        let cache = self.cache_path(g);
        Ok(exists(&cache)?.filter(|m| m.len() == g.size).map(|_| cache))
    }

    fn finished(&self, error: Option<&SyncError>, scan: bool) {
        let mut run = self
            .run
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if scan && error.is_none() {
            run.last_scan = Some(now_unix());
        }
        run.last_error = error.map(ToString::to_string);
    }
}
