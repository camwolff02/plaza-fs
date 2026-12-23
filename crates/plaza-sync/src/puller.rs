// SPDX-License-Identifier: AGPL-3.0-only
//! The puller: applies needed global entries to the folder on disk.

use std::fs::{self, File};
use std::future::Future;
use std::io::Write;
use std::path::{Path, PathBuf};

use plaza_core::blocks::{block_offset, is_valid_block_size};
use plaza_core::conflict::wins;
use plaza_core::vector::Ordering;
use plaza_proto::convert::vector_from_core;
use plaza_proto::ids::FolderId;
use plaza_proto::v1;
use plaza_store::LOCAL_DEVICE;

use crate::engine::{FolderEngine, Inner};
use crate::error::{Result, SourceError, SyncError, io};
use crate::fsutil::{
    blocks_hash, conflict_key, disk_matches, ensure_parent, exists, join_time,
    move_to_conflict_copy, now_u64, read_range, safe_target, set_mode, tmp_path,
};
use crate::global::{core_vector, need};
use crate::ignore::Ignore;

/// Where the puller gets blocks it cannot find locally.
pub trait BlockSource: Sync {
    /// Fetches `size` bytes of `name` at `offset`, announced with BLAKE3 hash `hash`.
    ///
    /// The puller verifies the hash; the source may return any bytes.
    fn fetch(
        &self,
        folder: FolderId,
        name: &str,
        offset: u64,
        size: u32,
        hash: [u8; 32],
    ) -> impl Future<Output = std::result::Result<Vec<u8>, SourceError>> + Send;
}

/// What one pull did.
#[derive(Debug, Default)]
pub struct PullReport {
    /// Files written or whose metadata was updated.
    pub files: usize,
    /// Directories created or updated.
    pub dirs: usize,
    /// Symlinks created.
    pub symlinks: usize,
    /// Entries deleted.
    pub deleted: usize,
    /// Conflict copies written.
    pub conflicts: usize,
    /// Blocks copied from local files.
    pub reused_blocks: usize,
    /// Blocks fetched from the source.
    pub fetched_blocks: usize,
    /// Entries that failed; the rest of the pull went on.
    pub errors: Vec<FileError>,
}

/// One entry the puller could not apply.
#[derive(Debug)]
pub struct FileError {
    /// The folder-relative name.
    pub name: String,
    /// Why it failed.
    pub error: SyncError,
}

// REQ-PRF-001
pub(crate) async fn pull<S: BlockSource>(eng: &FolderEngine, source: &S) -> Result<PullReport> {
    let (mut report, files, dels) = eng.blocking(plan_and_apply_dirs).await?;
    for g in files {
        let r = pull_file(eng, source, &g, &mut report).await;
        note(&mut report, &g, r);
    }
    with_report(eng, &mut report, move |e, report| {
        for g in dels {
            let r = apply_delete(e, &g, report);
            note(report, &g, r);
        }
        Ok(())
    })
    .await?;
    Ok(report)
}

type Planned = (PullReport, Vec<v1::FileInfo>, Vec<v1::FileInfo>);

fn plan_and_apply_dirs(e: &Inner) -> Result<Planned> {
    let ignore = Ignore::load(e.root())?;
    let mut report = PullReport::default();
    let (mut dirs, mut links, mut files, mut dels) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for g in need(e, &ignore)? {
        if g.deleted {
            dels.push(g);
        } else if g.kind == i32::from(v1::FileKind::Directory) {
            dirs.push(g);
        } else if g.kind == i32::from(v1::FileKind::Symlink) {
            links.push(g);
        } else {
            files.push(g);
        }
    }
    dels.sort_by(|a, b| b.name.cmp(&a.name));
    for g in dirs {
        let r = apply_dir(e, &g, &mut report);
        note(&mut report, &g, r);
    }
    for g in links {
        let r = apply_symlink(e, &g, &mut report);
        note(&mut report, &g, r);
    }
    Ok((report, files, dels))
}

async fn with_report<T, F>(eng: &FolderEngine, report: &mut PullReport, f: F) -> Result<T>
where
    T: Send + 'static,
    F: FnOnce(&Inner, &mut PullReport) -> Result<T> + Send + 'static,
{
    let mut r = std::mem::take(report);
    let (out, r) = eng
        .blocking(move |e| {
            let out = f(e, &mut r);
            Ok((out, r))
        })
        .await?;
    *report = r;
    out
}

fn note(report: &mut PullReport, g: &v1::FileInfo, r: Result<()>) {
    if let Err(error) = r {
        tracing::debug!(error = %error, "pull entry failed");
        report.errors.push(FileError {
            name: g.name.clone(),
            error,
        });
    }
}

type Target = (PathBuf, Option<v1::FileInfo>, PathBuf);

async fn pull_file<S: BlockSource>(
    eng: &FolderEngine,
    source: &S,
    g: &v1::FileInfo,
    report: &mut PullReport,
) -> Result<()> {
    let g2 = g.clone();
    let Some((target, local, tmp)) =
        with_report(eng, report, move |e, report| start_file(e, &g2, report)).await?
    else {
        return Ok(());
    };
    let placed = match assemble(eng, source, g, &tmp, report).await {
        Ok(()) => {
            let (g2, tmp2) = (g.clone(), tmp.clone());
            with_report(eng, report, move |e, report| {
                place(e, &g2, &target, &tmp2, local.as_ref(), report)
            })
            .await
        }
        Err(err) => Err(err),
    };
    if placed.is_err() {
        discard_later(eng, tmp).await;
    }
    placed
}

fn start_file(e: &Inner, g: &v1::FileInfo, report: &mut PullReport) -> Result<Option<Target>> {
    validate_blocks(g)?;
    let target = safe_target(e.root(), &g.name)?;
    let local = e.local_file(&g.name)?;
    if !disk_matches(&target, local.as_ref())? {
        return Err(SyncError::ChangedSinceScan(g.name.clone()));
    }
    if local.as_ref().is_some_and(|l| same_content(l, g)) {
        File::open(&target)
            .and_then(|f| f.set_modified(join_time(g.modified_s, g.modified_ns)))
            .map_err(io(&target))?;
        set_mode(&target, e.mode_for(g))?;
        e.record(g.clone())?;
        report.files = report.files.saturating_add(1);
        return Ok(None);
    }
    Ok(Some((target, local, tmp_path(e.root())?)))
}

// REQ-SYN-002, REQ-PRF-001
pub(crate) async fn assemble<S: BlockSource>(
    eng: &FolderEngine,
    source: &S,
    g: &v1::FileInfo,
    tmp: &Path,
    report: &mut PullReport,
) -> Result<()> {
    let path = tmp.to_path_buf();
    let mut file = eng
        .blocking(move |_| File::create(&path).map_err(io(&path)))
        .await?;
    for i in 0..g.blocks.len() {
        let data = block(eng, source, g, i, report).await?;
        let path = tmp.to_path_buf();
        file = eng
            .blocking(move |_| {
                let mut file = file;
                file.write_all(&data).map_err(io(&path))?;
                Ok(file)
            })
            .await?;
    }
    let path = tmp.to_path_buf();
    let at = join_time(g.modified_s, g.modified_ns);
    let mode = eng.inner().mode_for(g);
    eng.blocking(move |_| {
        file.sync_all().map_err(io(&path))?;
        file.set_modified(at).map_err(io(&path))?;
        drop(file);
        set_mode(&path, mode)
    })
    .await
}

// REQ-SYN-002
pub(crate) async fn block<S: BlockSource>(
    eng: &FolderEngine,
    source: &S,
    g: &v1::FileInfo,
    i: usize,
    report: &mut PullReport,
) -> Result<Vec<u8>> {
    let b = g.blocks.get(i).ok_or(SyncError::Overflow("block index"))?;
    let hash = block_hash(g, b)?;
    if let Some(d) = eng.blocking(move |e| local_block(e, &hash)).await? {
        report.reused_blocks = report.reused_blocks.saturating_add(1);
        return Ok(d);
    }
    let index = u64::try_from(i).map_err(|_| SyncError::Overflow("block index"))?;
    let offset = block_offset(index, g.block_size).ok_or(SyncError::Overflow("block offset"))?;
    let data = source
        .fetch(eng.inner().folder(), &g.name, offset, b.size, hash)
        .await?;
    report.fetched_blocks = report.fetched_blocks.saturating_add(1);
    let (size, name) = (b.size, g.name.clone());
    eng.blocking(move |_| {
        if u32::try_from(data.len()).ok() != Some(size) || blake3::hash(&data).as_bytes() != &hash {
            return Err(SyncError::HashMismatch { name, index: i });
        }
        Ok(data)
    })
    .await
}

pub(crate) fn local_block(e: &Inner, hash: &[u8; 32]) -> Result<Option<Vec<u8>>> {
    for (folder, name, index) in e.store.find_block(hash)? {
        let root = if folder == e.folder() {
            e.rec.path.clone()
        } else {
            match e.store.folder(folder)? {
                Some(r) => r.path,
                None => continue,
            }
        };
        let Some(info) = e.store.file(folder, LOCAL_DEVICE, &name)? else {
            continue;
        };
        let Some(block) = usize::try_from(index).ok().and_then(|i| info.blocks.get(i)) else {
            continue;
        };
        let Some(offset) = block_offset(u64::from(index), info.block_size) else {
            continue;
        };
        let Ok(path) = safe_target(&root, &name) else {
            continue;
        };
        if let Ok(data) = read_range(&path, offset, block.size)
            && blake3::hash(&data).as_bytes() == hash
        {
            return Ok(Some(data));
        }
    }
    Ok(None)
}

// REQ-SYN-005, REQ-SYN-008
fn place(
    e: &Inner,
    g: &v1::FileInfo,
    target: &Path,
    tmp: &Path,
    local: Option<&v1::FileInfo>,
    report: &mut PullReport,
) -> Result<()> {
    if !disk_matches(target, local)? {
        return Err(SyncError::ChangedSinceScan(g.name.clone()));
    }
    if exists(target)?.is_some_and(|m| m.is_dir()) {
        return Err(SyncError::InvalidEntry {
            name: g.name.clone(),
            why: "a directory is in the way",
        });
    }
    ensure_parent(target)?;
    let mut conflicted = false;
    if let Some(l) = local.filter(|l| !l.deleted && l.kind == i32::from(v1::FileKind::File))
        && let (Some(lv), Some(gv)) = (core_vector(l), core_vector(g))
        && lv.compare(&gv) == Ordering::Concurrent
    {
        report.conflicts = report.conflicts.saturating_add(1);
        if !e.leased() && wins(conflict_key(l), conflict_key(g)) {
            move_to_conflict_copy(e.root(), tmp, &g.name, g.modified_s, g.modified_by)?;
            let mut keep = l.clone();
            let merged = lv
                .merge(&gv)
                .update(e.short, now_u64())
                .map_err(|_| SyncError::VectorOverflow)?;
            keep.version = Some(vector_from_core(&merged));
            keep.modified_by = e.short;
            return e.record(keep);
        }
        move_to_conflict_copy(e.root(), target, &l.name, l.modified_s, l.modified_by)?;
        conflicted = true;
    }
    if !conflicted && exists(target)?.is_some() {
        e.versioner().archive(target, &g.name)?;
    }
    fs::rename(tmp, target).map_err(io(tmp))?;
    e.record(g.clone())?;
    report.files = report.files.saturating_add(1);
    Ok(())
}

fn apply_dir(e: &Inner, g: &v1::FileInfo, report: &mut PullReport) -> Result<()> {
    let target = safe_target(e.root(), &g.name)?;
    match exists(&target)? {
        Some(m) if m.is_dir() => {}
        Some(_) => {
            if !disk_matches(&target, e.local_file(&g.name)?.as_ref())? {
                return Err(SyncError::ChangedSinceScan(g.name.clone()));
            }
            e.versioner().archive(&target, &g.name)?;
            fs::create_dir_all(&target).map_err(io(&target))?;
        }
        None => fs::create_dir_all(&target).map_err(io(&target))?,
    }
    set_mode(&target, g.permissions)?;
    e.record(g.clone())?;
    report.dirs = report.dirs.saturating_add(1);
    Ok(())
}

fn apply_symlink(e: &Inner, g: &v1::FileInfo, report: &mut PullReport) -> Result<()> {
    let target = safe_target(e.root(), &g.name)?;
    if !disk_matches(&target, e.local_file(&g.name)?.as_ref())? {
        return Err(SyncError::ChangedSinceScan(g.name.clone()));
    }
    if let Some(m) = exists(&target)? {
        if m.is_dir() {
            return Err(SyncError::InvalidEntry {
                name: g.name.clone(),
                why: "a directory is in the way",
            });
        }
        if m.file_type().is_symlink() {
            fs::remove_file(&target).map_err(io(&target))?;
        } else {
            e.versioner().archive(&target, &g.name)?;
        }
    }
    ensure_parent(&target)?;
    make_symlink(&g.symlink_target, &target)?;
    e.record(g.clone())?;
    report.symlinks = report.symlinks.saturating_add(1);
    Ok(())
}

#[cfg(unix)]
fn make_symlink(to: &str, at: &Path) -> Result<()> {
    std::os::unix::fs::symlink(to, at).map_err(io(at))
}

#[cfg(not(unix))]
fn make_symlink(_to: &str, _at: &Path) -> Result<()> {
    Err(SyncError::Unsupported("symlinks"))
}

// REQ-SYN-004
fn apply_delete(e: &Inner, g: &v1::FileInfo, report: &mut PullReport) -> Result<()> {
    let target = safe_target(e.root(), &g.name)?;
    let local = e.local_file(&g.name)?;
    if local.as_ref().is_none_or(|l| l.deleted) {
        return e.record(g.clone());
    }
    if !disk_matches(&target, local.as_ref())? {
        return Err(SyncError::ChangedSinceScan(g.name.clone()));
    }
    if let Some(m) = exists(&target)? {
        if m.is_dir() {
            fs::remove_dir(&target).map_err(io(&target))?;
        } else if m.file_type().is_symlink() {
            fs::remove_file(&target).map_err(io(&target))?;
        } else {
            e.versioner().archive(&target, &g.name)?;
        }
    }
    e.record(g.clone())?;
    report.deleted = report.deleted.saturating_add(1);
    Ok(())
}

// REQ-SYN-002
pub(crate) fn validate_blocks(g: &v1::FileInfo) -> Result<()> {
    let bad = |why| SyncError::InvalidEntry {
        name: g.name.clone(),
        why,
    };
    if g.blocks_hash != blocks_hash(&g.blocks) {
        return Err(bad("blocks_hash does not match the blocks"));
    }
    if g.blocks.is_empty() {
        return if g.size == 0 {
            Ok(())
        } else {
            Err(bad("size without blocks"))
        };
    }
    if !is_valid_block_size(g.block_size) {
        return Err(bad("invalid block size"));
    }
    let mut total = 0u64;
    let last = g.blocks.len().saturating_sub(1);
    for (i, b) in g.blocks.iter().enumerate() {
        if b.size == 0 || b.size > g.block_size || (i < last && b.size != g.block_size) {
            return Err(bad("invalid block length"));
        }
        block_hash(g, b)?;
        total = total
            .checked_add(u64::from(b.size))
            .ok_or_else(|| bad("size overflow"))?;
    }
    if total != g.size {
        return Err(bad("blocks do not add up to size"));
    }
    Ok(())
}

fn block_hash(g: &v1::FileInfo, b: &v1::BlockInfo) -> Result<[u8; 32]> {
    <[u8; 32]>::try_from(b.hash.as_slice()).map_err(|_| SyncError::InvalidEntry {
        name: g.name.clone(),
        why: "block hash is not 32 bytes",
    })
}

fn same_content(l: &v1::FileInfo, g: &v1::FileInfo) -> bool {
    !l.deleted
        && l.kind == i32::from(v1::FileKind::File)
        && l.size == g.size
        && !g.blocks_hash.is_empty()
        && l.blocks_hash == g.blocks_hash
}

pub(crate) async fn discard_later(eng: &FolderEngine, tmp: PathBuf) {
    let r = eng
        .blocking(move |_| {
            discard(&tmp);
            Ok(())
        })
        .await;
    if let Err(error) = r {
        tracing::debug!(error = %error, "temporary file not removed");
    }
}

pub(crate) fn discard(tmp: &Path) {
    if let Err(error) = fs::remove_file(tmp) {
        tracing::debug!(error = %error, "temporary file not removed");
    }
}
