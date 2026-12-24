// SPDX-License-Identifier: AGPL-3.0-only
//! Path safety, metadata, hashing and naming helpers shared by the engine modules.

use std::fs::{self, File, Metadata};
use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use data_encoding::{BASE32_NOPAD, HEXLOWER};
use plaza_core::blocks::block_size_for;
use plaza_core::conflict::ConflictKey;
use plaza_core::path::is_normalized;
use plaza_proto::v1;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::is_nfc;

use crate::error::{Result, SyncError, io};

pub(crate) const STATE_DIR: &str = ".plaza";
pub(crate) const IGNORE_FILE: &str = ".plazaignore";
pub(crate) const CONFLICT_MARK: &str = ".plaza-conflict-";
const NANOS: u32 = 1_000_000_000;
const WRITE_BITS: u32 = 0o222;
const MAX_CONFLICT_COPIES: u32 = 1000;

pub(crate) struct Observed {
    pub kind: v1::FileKind,
    pub size: u64,
    pub permissions: u32,
    pub modified_s: i64,
    pub modified_ns: i32,
    pub symlink_target: String,
}

pub(crate) struct Hashed {
    pub size: u64,
    pub block_size: u32,
    pub blocks: Vec<v1::BlockInfo>,
    pub blocks_hash: Vec<u8>,
}

// REQ-SYN-011
pub(crate) fn is_reserved(name: &str) -> bool {
    let folded = |s: &str| s.nfc().collect::<String>().to_lowercase();
    let first = folded(name.split('/').next().unwrap_or(name));
    first == STATE_DIR || (first == IGNORE_FILE && !name.contains('/'))
}

// REQ-SYN-011
pub(crate) fn is_valid_name(name: &str) -> bool {
    !name.is_empty() && is_normalized(name.as_bytes()) && is_nfc(name) && !is_reserved(name)
}

pub(crate) fn to_path(root: &Path, name: &str) -> PathBuf {
    let mut p = root.to_path_buf();
    p.extend(name.split('/'));
    p
}

// REQ-SYN-011
pub(crate) fn safe_target(root: &Path, name: &str) -> Result<PathBuf> {
    if !is_valid_name(name) {
        return Err(SyncError::UnsafePath(name.to_string()));
    }
    let mut dir = root.to_path_buf();
    let mut parts = name.split('/').peekable();
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            dir.push(part);
            return Ok(dir);
        }
        dir.push(part);
        match fs::symlink_metadata(&dir) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(SyncError::SymlinkParent(name.to_string()));
            }
            Ok(m) if !m.is_dir() => {
                return Err(SyncError::InvalidEntry {
                    name: name.to_string(),
                    why: "parent is not a directory",
                });
            }
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::NotFound => {
                dir.extend(parts);
                return Ok(dir);
            }
            Err(e) => return Err(io(&dir)(e)),
        }
    }
    Err(SyncError::UnsafePath(name.to_string()))
}

pub(crate) fn ensure_parent(path: &Path) -> Result<()> {
    match path.parent() {
        Some(p) => fs::create_dir_all(p).map_err(io(p)),
        None => Ok(()),
    }
}

pub(crate) fn observe(path: &Path, meta: &Metadata) -> Result<Option<Observed>> {
    let ft = meta.file_type();
    let (kind, size, symlink_target) = if ft.is_symlink() {
        let target = fs::read_link(path).map_err(io(path))?;
        match target.to_str() {
            Some(t) => (v1::FileKind::Symlink, 0, t.to_string()),
            None => return Ok(None),
        }
    } else if ft.is_dir() {
        (v1::FileKind::Directory, 0, String::new())
    } else if ft.is_file() {
        (v1::FileKind::File, meta.len(), String::new())
    } else {
        return Ok(None);
    };
    let (modified_s, modified_ns) = meta.modified().map(split_time).unwrap_or((0, 0));
    Ok(Some(Observed {
        kind,
        size,
        permissions: mode_of(meta),
        modified_s,
        modified_ns,
        symlink_target,
    }))
}

pub(crate) fn split_time(t: SystemTime) -> (i64, i32) {
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => (
            i64::try_from(d.as_secs()).unwrap_or(i64::MAX),
            i32::try_from(d.subsec_nanos()).unwrap_or(0),
        ),
        Err(e) => {
            let d = e.duration();
            let secs = i64::try_from(d.as_secs()).unwrap_or(i64::MAX);
            match d.subsec_nanos() {
                0 => (secs.saturating_neg(), 0),
                n => (
                    secs.saturating_neg().saturating_sub(1),
                    i32::try_from(NANOS.saturating_sub(n)).unwrap_or(0),
                ),
            }
        }
    }
}

pub(crate) fn join_time(s: i64, ns: i32) -> SystemTime {
    let nanos = u32::try_from(ns).unwrap_or(0).min(NANOS.saturating_sub(1));
    if s >= 0 {
        let secs = u64::try_from(s).unwrap_or(0);
        UNIX_EPOCH
            .checked_add(Duration::new(secs, nanos))
            .unwrap_or(UNIX_EPOCH)
    } else {
        let back = Duration::from_secs(s.unsigned_abs());
        UNIX_EPOCH
            .checked_sub(back)
            .and_then(|t| t.checked_add(Duration::new(0, nanos)))
            .unwrap_or(UNIX_EPOCH)
    }
}

pub(crate) fn now_unix() -> i64 {
    split_time(SystemTime::now()).0
}

pub(crate) fn now_u64() -> u64 {
    u64::try_from(now_unix()).unwrap_or(0)
}

#[cfg(unix)]
fn mode_of(meta: &Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o7777
}

#[cfg(not(unix))]
fn mode_of(_meta: &Metadata) -> u32 {
    0
}

pub(crate) fn read_only(mode: u32) -> u32 {
    mode & !WRITE_BITS
}

#[cfg(unix)]
pub(crate) fn set_mode(path: &Path, mode: u32) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    if mode == 0 {
        return Ok(());
    }
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).map_err(io(path))
}

#[cfg(not(unix))]
pub(crate) fn set_mode(_path: &Path, _mode: u32) -> Result<()> {
    Ok(())
}

pub(crate) fn hash_file(path: &Path) -> Result<Hashed> {
    let mut file = File::open(path).map_err(io(path))?;
    let len = file.metadata().map_err(io(path))?.len();
    let block_size = block_size_for(len);
    let cap = usize::try_from(block_size).map_err(|_| SyncError::Overflow("block size"))?;
    let mut buf = vec![0u8; cap];
    let mut blocks = Vec::new();
    let mut size = 0u64;
    loop {
        let n = read_full(&mut file, &mut buf).map_err(io(path))?;
        if n == 0 {
            break;
        }
        let chunk = buf.get(..n).ok_or(SyncError::Overflow("block read"))?;
        let n32 = u32::try_from(n).map_err(|_| SyncError::Overflow("block read"))?;
        blocks.push(v1::BlockInfo {
            hash: blake3::hash(chunk).as_bytes().to_vec(),
            size: n32,
        });
        size = size
            .checked_add(u64::from(n32))
            .ok_or(SyncError::Overflow("file size"))?;
        if n < cap {
            break;
        }
    }
    let blocks_hash = blocks_hash(&blocks);
    Ok(Hashed {
        size,
        block_size,
        blocks,
        blocks_hash,
    })
}

fn read_full(file: &mut File, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut filled = 0usize;
    while let Some(rest) = buf.get_mut(filled..) {
        if rest.is_empty() {
            break;
        }
        match file.read(rest) {
            Ok(0) => break,
            Ok(n) => filled = filled.saturating_add(n),
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(filled)
}

pub(crate) fn read_range(path: &Path, offset: u64, size: u32) -> Result<Vec<u8>> {
    let mut file = File::open(path).map_err(io(path))?;
    file.seek(SeekFrom::Start(offset)).map_err(io(path))?;
    let mut buf = vec![0u8; usize::try_from(size).map_err(|_| SyncError::Overflow("block size"))?];
    let n = read_full(&mut file, &mut buf).map_err(io(path))?;
    buf.truncate(n);
    Ok(buf)
}

pub(crate) fn blocks_hash(blocks: &[v1::BlockInfo]) -> Vec<u8> {
    let mut h = blake3::Hasher::new();
    for b in blocks {
        h.update(&b.hash);
    }
    h.finalize().as_bytes().to_vec()
}

pub(crate) fn conflict_key(f: &v1::FileInfo) -> ConflictKey {
    let content_tag = f
        .blocks_hash
        .first_chunk::<8>()
        .map(|c| u64::from_be_bytes(*c))
        .unwrap_or(0);
    ConflictKey {
        invalid: f.invalid,
        deleted: f.deleted,
        modified_s: f.modified_s,
        modified_ns: f.modified_ns,
        modified_by: f.modified_by,
        content_tag,
    }
}

pub(crate) fn stamp(unix_s: i64) -> String {
    match time::OffsetDateTime::from_unix_timestamp(unix_s) {
        Ok(t) => format!(
            "{:04}{:02}{:02}-{:02}{:02}{:02}",
            t.year(),
            u8::from(t.month()),
            t.day(),
            t.hour(),
            t.minute(),
            t.second()
        ),
        Err(_) => "00000000-000000".to_string(),
    }
}

pub(crate) fn short_text(short: u64) -> String {
    BASE32_NOPAD
        .encode(&short.to_be_bytes())
        .chars()
        .take(7)
        .collect()
}

// REQ-SYN-005
pub(crate) fn conflict_name(name: &str, modified_s: i64, modified_by: u64, n: u32) -> String {
    let (dir, file) = match name.rsplit_once('/') {
        Some((d, f)) => (Some(d), f),
        None => (None, name),
    };
    let (stem, ext) = match file.rfind('.') {
        Some(i) if i > 0 => (file.get(..i).unwrap_or(file), file.get(i..).unwrap_or("")),
        _ => (file, ""),
    };
    let counter = if n > 1 {
        format!("-{n}")
    } else {
        String::new()
    };
    let base = format!(
        "{stem}{CONFLICT_MARK}{}-{}{counter}{ext}",
        stamp(modified_s),
        short_text(modified_by)
    );
    match dir {
        Some(d) => format!("{d}/{base}"),
        None => base,
    }
}

// REQ-SYN-005
pub(crate) fn move_to_conflict_copy(
    root: &Path,
    from: &Path,
    name: &str,
    modified_s: i64,
    modified_by: u64,
) -> Result<String> {
    for n in 1..=MAX_CONFLICT_COPIES {
        let copy = conflict_name(name, modified_s, modified_by, n);
        let path = safe_target(root, &copy)?;
        if exists(&path)?.is_none() {
            fs::rename(from, &path).map_err(io(from))?;
            return Ok(copy);
        }
    }
    Err(SyncError::InvalidEntry {
        name: name.to_string(),
        why: "no free conflict copy name",
    })
}

pub(crate) fn tmp_path(root: &Path) -> Result<PathBuf> {
    let dir = root.join(STATE_DIR).join("tmp");
    fs::create_dir_all(&dir).map_err(io(&dir))?;
    let mut nonce = [0u8; 12];
    rand::fill(&mut nonce);
    Ok(dir.join(HEXLOWER.encode(&nonce)))
}

pub(crate) fn exists(path: &Path) -> Result<Option<Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(m) => Ok(Some(m)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(io(path)(e)),
    }
}

pub(crate) fn disk_matches(path: &Path, local: Option<&v1::FileInfo>) -> Result<bool> {
    let meta = exists(path)?;
    let Some(l) = local.filter(|l| !l.deleted) else {
        return Ok(meta.is_none());
    };
    let Some(meta) = meta else {
        return Ok(false);
    };
    let Some(obs) = observe(path, &meta)? else {
        return Ok(false);
    };
    if i32::from(obs.kind) != l.kind {
        return Ok(false);
    }
    Ok(match obs.kind {
        v1::FileKind::File => {
            obs.size == l.size && obs.modified_s == l.modified_s && obs.modified_ns == l.modified_ns
        }
        v1::FileKind::Directory => true,
        v1::FileKind::Symlink => obs.symlink_target == l.symlink_target,
    })
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::indexing_slicing,
        clippy::panic,
        clippy::as_conversions,
        clippy::arithmetic_side_effects,
        clippy::wildcard_enum_match_arm
    )]
    use super::*;

    #[test]
    fn conflict_names() {
        // verifies REQ-SYN-005
        // 1767225600 is 2026-01-01T00:00:00Z.
        let at = 1_767_225_600 + 3661;
        let dev = 0u64;
        assert_eq!(
            conflict_name("a/b.txt", at, dev, 1),
            "a/b.plaza-conflict-20260101-010101-AAAAAAA.txt"
        );
        assert_eq!(
            conflict_name("Makefile", at, dev, 1),
            "Makefile.plaza-conflict-20260101-010101-AAAAAAA"
        );
        assert_eq!(
            conflict_name(".bashrc", at, dev, 1),
            ".bashrc.plaza-conflict-20260101-010101-AAAAAAA"
        );
        assert_eq!(
            conflict_name("x.tar.gz", at, dev, 1),
            "x.tar.plaza-conflict-20260101-010101-AAAAAAA.gz"
        );
    }

    #[test]
    fn conflict_copies_never_overwrite_each_other() {
        // verifies REQ-SYN-005
        let root = tempfile::tempdir().unwrap();
        let at = 1_767_225_600;
        let mut names = Vec::new();
        for body in ["first", "second"] {
            let from = root.path().join("f.txt");
            fs::write(&from, body).unwrap();
            names.push(move_to_conflict_copy(root.path(), &from, "f.txt", at, 0).unwrap());
        }
        assert_eq!(
            names,
            [
                "f.plaza-conflict-20260101-000000-AAAAAAA.txt",
                "f.plaza-conflict-20260101-000000-AAAAAAA-2.txt"
            ]
        );
        assert_eq!(fs::read(root.path().join(&names[0])).unwrap(), b"first");
        assert_eq!(fs::read(root.path().join(&names[1])).unwrap(), b"second");
    }

    #[test]
    fn reserved_names_match_in_any_case_and_normal_form() {
        // verifies REQ-SYN-011
        for name in [
            ".plaza",
            ".PLAZA/versions/x",
            ".Plaza/tmp/y",
            ".PlazaIgnore",
        ] {
            assert!(is_reserved(name), "{name:?} not reserved");
        }
        for name in ["a/.plaza", "a/.plazaignore", ".plazax"] {
            assert!(!is_reserved(name), "{name:?} reserved");
        }
    }

    #[test]
    fn names_must_be_nfc() {
        // verifies REQ-SYN-011
        assert!(is_valid_name("caf\u{e9}.txt"));
        assert!(!is_valid_name("cafe\u{301}.txt"));
    }

    #[test]
    fn short_text_is_base32_prefix() {
        assert_eq!(short_text(u64::MAX), "7777777");
    }

    #[test]
    fn time_round_trip() {
        for (s, ns) in [(0, 0), (1_700_000_000, 123_456_789), (-5, 250)] {
            assert_eq!(split_time(join_time(s, ns)), (s, ns));
        }
    }

    #[test]
    fn safe_target_rejects_traversal() {
        // verifies REQ-SYN-011
        let root = tempfile::tempdir().unwrap();
        for bad in [
            "",
            "../x",
            "/abs",
            "a/../../x",
            "a//b",
            "a\\b",
            ".plaza/tmp/x",
            ".plazaignore",
            "a/./b",
        ] {
            assert!(safe_target(root.path(), bad).is_err(), "{bad:?} accepted");
        }
        assert_eq!(
            safe_target(root.path(), "a/b").unwrap(),
            root.path().join("a").join("b")
        );
    }

    #[cfg(unix)]
    #[test]
    fn safe_target_rejects_symlinked_parent() {
        // verifies REQ-SYN-011
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join("link")).unwrap();
        assert!(matches!(
            safe_target(root.path(), "link/x"),
            Err(SyncError::SymlinkParent(_))
        ));
    }

    #[test]
    fn hash_file_splits_blocks() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("f");
        let min = usize::try_from(plaza_core::blocks::MIN_BLOCK_SIZE).unwrap();
        let data: Vec<u8> = (0..min + 10)
            .map(|i| u8::try_from(i % 251).unwrap())
            .collect();
        fs::write(&p, &data).unwrap();
        let h = hash_file(&p).unwrap();
        assert_eq!(h.size, data.len() as u64);
        assert_eq!(h.blocks.len(), 2);
        assert_eq!(
            h.blocks[0].hash,
            blake3::hash(&data[..min]).as_bytes().to_vec()
        );
        assert_eq!(h.blocks[1].size, 10);
        let mut cat = blake3::Hasher::new();
        cat.update(blake3::hash(&data[..min]).as_bytes());
        cat.update(blake3::hash(&data[min..]).as_bytes());
        assert_eq!(h.blocks_hash, cat.finalize().as_bytes().to_vec());
        fs::write(&p, b"").unwrap();
        assert!(hash_file(&p).unwrap().blocks.is_empty());
    }
}
