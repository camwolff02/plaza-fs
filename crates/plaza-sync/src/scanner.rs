// SPDX-License-Identifier: AGPL-3.0-only
//! The scanner: walks a folder root and records local changes in the local index.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use plaza_core::path::{covers, is_normalized};
use plaza_core::vector::Vector;
use plaza_proto::convert::vector_from_core;
use plaza_proto::v1;
use plaza_store::{FolderKind, LOCAL_DEVICE};

use crate::engine::Inner;
use crate::error::{Result, SyncError, io};
use crate::fsutil::{
    Observed, conflict_name, exists, hash_file, is_reserved, now_u64, observe, read_only,
    safe_target, set_mode, to_path,
};
use crate::global::core_vector;
use crate::ignore::Ignore;

/// What one scan changed in the local index.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScanReport {
    /// Entries created or changed.
    pub changed: usize,
    /// Entries that became tombstones.
    pub deleted: usize,
    /// Names skipped: not UTF-8, not normalized, special files or unreadable directories.
    pub skipped: usize,
    /// Non-holder edits in a leased folder that were moved to conflict copies.
    pub lease_violations: usize,
}

struct Walk<'a> {
    e: &'a Inner,
    ignore: Ignore,
    existing: BTreeMap<String, v1::FileInfo>,
    seen: BTreeSet<String>,
    unreadable: Vec<String>,
    updates: Vec<v1::FileInfo>,
    removals: Vec<String>,
    report: ScanReport,
    now: u64,
}

impl Walk<'_> {
    fn visit(&mut self, rel: &str) -> Result<bool> {
        if self.seen.contains(rel) {
            return Ok(false);
        }
        if rel.is_empty() || !is_normalized(rel.as_bytes()) {
            self.skip();
            return Ok(false);
        }
        if self.ignore.is_ignored(rel) {
            return Ok(false);
        }
        let path = to_path(self.e.root(), rel);
        let Some(meta) = exists(&path)? else {
            return Ok(false);
        };
        let Some(obs) = observe(&path, &meta)? else {
            self.skip();
            return Ok(false);
        };
        self.seen.insert(rel.to_string());
        let is_dir = obs.kind == v1::FileKind::Directory;
        self.consider(rel, &path, &obs)?;
        Ok(is_dir)
    }

    fn list(&mut self, rel: &str, dirs: &mut Vec<String>) -> Result<()> {
        let dir = if rel.is_empty() {
            self.e.root().to_path_buf()
        } else {
            to_path(self.e.root(), rel)
        };
        let Ok(entries) = fs::read_dir(&dir) else {
            self.unreadable.push(rel.to_string());
            self.skip();
            return Ok(());
        };
        for entry in entries {
            let Ok(entry) = entry else {
                self.unreadable.push(rel.to_string());
                continue;
            };
            let file_name = entry.file_name();
            let Some(part) = file_name.to_str() else {
                self.skip();
                continue;
            };
            let child = if rel.is_empty() {
                part.to_string()
            } else {
                format!("{rel}/{part}")
            };
            if is_reserved(&child) {
                continue;
            }
            if self.visit(&child)? {
                dirs.push(child);
            }
        }
        Ok(())
    }

    fn consider(&mut self, rel: &str, path: &Path, obs: &Observed) -> Result<()> {
        let old = self.existing.get(rel).cloned();
        let live = old.as_ref().filter(|o| !o.deleted);
        let nonholder = self.e.leased()
            && obs.kind == v1::FileKind::File
            && live.is_some_and(|o| !self.e.holds(o));
        if let Some(o) = live {
            if unchanged(obs, o, nonholder) {
                return Ok(());
            }
            if nonholder {
                if same_content(obs, o) {
                    return set_mode(path, read_only(o.permissions));
                }
                return self.violation(rel, path, obs);
            }
        }
        let info = self.build(rel, path, obs, old.as_ref())?;
        self.updates.push(info);
        self.report.changed = self.report.changed.saturating_add(1);
        Ok(())
    }

    // REQ-SYN-009
    fn violation(&mut self, rel: &str, path: &Path, obs: &Observed) -> Result<()> {
        let copy = conflict_name(rel, obs.modified_s, self.e.short);
        let copy_path = safe_target(self.e.root(), &copy)?;
        fs::rename(path, &copy_path).map_err(io(path))?;
        self.removals.push(rel.to_string());
        self.report.lease_violations = self.report.lease_violations.saturating_add(1);
        self.visit(&copy)?;
        Ok(())
    }

    fn build(
        &self,
        rel: &str,
        path: &Path,
        obs: &Observed,
        old: Option<&v1::FileInfo>,
    ) -> Result<v1::FileInfo> {
        let e = self.e;
        let mut f = v1::FileInfo {
            name: rel.to_string(),
            kind: i32::from(obs.kind),
            permissions: obs.permissions,
            modified_s: obs.modified_s,
            modified_ns: obs.modified_ns,
            modified_by: e.short,
            invalid: e.rec.kind == FolderKind::ReceiveOnly,
            symlink_target: obs.symlink_target.clone(),
            ..Default::default()
        };
        let live = old.filter(|o| !o.deleted);
        if obs.kind == v1::FileKind::File {
            match live.filter(|o| same_content(obs, o)) {
                Some(o) => {
                    f.size = o.size;
                    f.block_size = o.block_size;
                    f.blocks = o.blocks.clone();
                    f.blocks_hash = o.blocks_hash.clone();
                }
                None => {
                    let h = hash_file(path)?;
                    f.size = h.size;
                    f.block_size = h.block_size;
                    f.blocks = h.blocks;
                    f.blocks_hash = h.blocks_hash;
                }
            }
            if e.leased() {
                f.lease = Some(match live.and_then(|o| o.lease.clone()) {
                    Some(l) if l.holder == e.short => l,
                    Some(_) | None => v1::Lease {
                        holder: e.short,
                        epoch: old
                            .and_then(|o| o.lease.as_ref())
                            .map_or(1, |l| l.epoch.saturating_add(1)),
                        holder_device: e.local.as_bytes().to_vec(),
                    },
                });
            }
        }
        f.version = Some(self.bumped(old)?);
        Ok(f)
    }

    fn bumped(&self, old: Option<&v1::FileInfo>) -> Result<v1::Vector> {
        let base = old.and_then(core_vector).unwrap_or_else(Vector::new);
        let v = base
            .update(self.e.short, self.now)
            .map_err(|_| SyncError::VectorOverflow)?;
        Ok(vector_from_core(&v))
    }

    // REQ-SYN-004
    fn finish(&mut self, scope: Option<&str>) -> Result<()> {
        let gone: Vec<v1::FileInfo> = self
            .existing
            .values()
            .filter(|o| !o.deleted && !self.seen.contains(&o.name))
            .filter(|o| scope.is_none_or(|s| covers(s.as_bytes(), o.name.as_bytes())))
            .filter(|o| {
                !self
                    .unreadable
                    .iter()
                    .any(|u| covers(u.as_bytes(), o.name.as_bytes()))
            })
            .filter(|o| !self.ignore.is_ignored(&o.name))
            .cloned()
            .collect();
        for o in gone {
            let leased_file =
                self.e.leased() && o.kind == i32::from(v1::FileKind::File) && o.lease.is_some();
            if leased_file && !self.e.holds(&o) {
                self.removals.push(o.name.clone());
                self.report.lease_violations = self.report.lease_violations.saturating_add(1);
                continue;
            }
            let mut t = o.clone();
            t.deleted = true;
            t.blocks.clear();
            t.blocks_hash.clear();
            t.size = 0;
            t.modified_by = self.e.short;
            t.invalid = self.e.rec.kind == FolderKind::ReceiveOnly;
            t.version = Some(self.bumped(Some(&o))?);
            self.updates.push(t);
            self.report.deleted = self.report.deleted.saturating_add(1);
        }
        Ok(())
    }

    fn skip(&mut self) {
        self.report.skipped = self.report.skipped.saturating_add(1);
    }
}

pub(crate) fn scan(e: &Inner, scope: Option<&str>) -> Result<ScanReport> {
    if let Some(s) = scope {
        safe_target(e.root(), s)?;
    }
    let existing = e
        .store
        .files(e.folder(), LOCAL_DEVICE)?
        .into_iter()
        .map(|f| (f.name.clone(), f))
        .collect();
    let mut w = Walk {
        e,
        ignore: Ignore::load(e.root())?,
        existing,
        seen: BTreeSet::new(),
        unreadable: Vec::new(),
        updates: Vec::new(),
        removals: Vec::new(),
        report: ScanReport::default(),
        now: now_u64(),
    };
    let mut dirs = Vec::new();
    match scope {
        None => dirs.push(String::new()),
        Some(s) => {
            let mut acc = String::new();
            let mut parts = s.split('/').peekable();
            while let Some(part) = parts.next() {
                if !acc.is_empty() {
                    acc.push('/');
                }
                acc.push_str(part);
                if w.visit(&acc)? && parts.peek().is_none() {
                    dirs.push(acc.clone());
                }
            }
        }
    }
    while let Some(d) = dirs.pop() {
        w.list(&d, &mut dirs)?;
    }
    w.finish(scope)?;
    if !w.updates.is_empty() {
        e.store
            .put_local(e.folder(), std::mem::take(&mut w.updates))?;
    }
    for name in &w.removals {
        e.store.remove_local(e.folder(), name)?;
    }
    Ok(w.report)
}

fn unchanged(obs: &Observed, o: &v1::FileInfo, nonholder: bool) -> bool {
    if i32::from(obs.kind) != o.kind {
        return false;
    }
    let perms = if nonholder {
        read_only(obs.permissions) == read_only(o.permissions)
    } else {
        obs.permissions == o.permissions
    };
    match obs.kind {
        v1::FileKind::File => same_content(obs, o) && perms,
        v1::FileKind::Directory => perms,
        v1::FileKind::Symlink => obs.symlink_target == o.symlink_target,
    }
}

fn same_content(obs: &Observed, o: &v1::FileInfo) -> bool {
    i32::from(obs.kind) == o.kind
        && obs.size == o.size
        && obs.modified_s == o.modified_s
        && obs.modified_ns == o.modified_ns
}
