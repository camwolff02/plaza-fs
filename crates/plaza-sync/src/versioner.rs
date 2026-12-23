// SPDX-License-Identifier: AGPL-3.0-only
//! Simple file versioning under `.plaza/versions/<path>~<YYYYMMDD-HHMMSS>`.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::error::{Result, io};
use crate::fsutil::{STATE_DIR, ensure_parent, exists, now_unix, stamp, to_path};

const STAMP_LEN: usize = 15;

/// One kept old version of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileVersion {
    /// The folder-relative name of the file.
    pub name: String,
    /// When it was replaced, `YYYYMMDD-HHMMSS` in UTC, with `-N` for later ones in the same second.
    pub stamp: String,
    /// Where the content is kept.
    pub path: PathBuf,
}

pub(crate) struct Versioner<'a> {
    root: &'a Path,
    keep: u32,
}

impl<'a> Versioner<'a> {
    pub(crate) fn new(root: &'a Path, keep: u32) -> Self {
        Self { root, keep }
    }

    // REQ-SYN-008
    pub(crate) fn archive(&self, src: &Path, name: &str) -> Result<()> {
        if self.keep == 0 {
            return fs::remove_file(src).map_err(io(src));
        }
        let base = to_path(&self.root.join(STATE_DIR).join("versions"), name);
        ensure_parent(&base)?;
        let at = stamp(now_unix());
        let latest = self
            .list(name)?
            .iter()
            .filter_map(|v| parse(&v.stamp))
            .filter(|(ts, _)| *ts == at)
            .map(|(_, n)| n)
            .max();
        let mut dest = suffixed(&base, &at);
        if let Some(mut n) = latest.or(exists(&dest)?.map(|_| 1)) {
            loop {
                n = n.saturating_add(1);
                dest = suffixed(&base, &format!("{at}-{n}"));
                if exists(&dest)?.is_none() {
                    break;
                }
            }
        }
        fs::rename(src, &dest).map_err(io(src))?;
        self.prune(name)
    }

    pub(crate) fn list(&self, name: &str) -> Result<Vec<FileVersion>> {
        let base = to_path(&self.root.join(STATE_DIR).join("versions"), name);
        let (Some(dir), Some(file)) = (base.parent(), base.file_name().and_then(|f| f.to_str()))
        else {
            return Ok(Vec::new());
        };
        let prefix = format!("{file}~");
        let entries = match fs::read_dir(dir) {
            Ok(r) => r,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(io(dir)(e)),
        };
        let mut out: Vec<(String, u32, FileVersion)> = Vec::new();
        for entry in entries {
            let entry = entry.map_err(io(dir))?;
            let entry_name = entry.file_name();
            let Some(rest) = entry_name.to_str().and_then(|s| s.strip_prefix(&prefix)) else {
                continue;
            };
            let Some((ts, n)) = parse(rest) else {
                continue;
            };
            out.push((
                ts,
                n,
                FileVersion {
                    name: name.to_string(),
                    stamp: rest.to_string(),
                    path: entry.path(),
                },
            ));
        }
        out.sort_by(|a, b| (&b.0, b.1).cmp(&(&a.0, a.1)));
        Ok(out.into_iter().map(|(_, _, v)| v).collect())
    }

    fn prune(&self, name: &str) -> Result<()> {
        let keep = usize::try_from(self.keep).unwrap_or(usize::MAX);
        for old in self.list(name)?.into_iter().skip(keep) {
            fs::remove_file(&old.path).map_err(io(&old.path))?;
        }
        Ok(())
    }
}

fn parse(stamp: &str) -> Option<(String, u32)> {
    let ts = stamp.get(..STAMP_LEN)?;
    let n = match stamp.get(STAMP_LEN..)? {
        "" => 1,
        rest => rest.strip_prefix('-')?.parse().ok()?,
    };
    Some((ts.to_string(), n))
}

fn suffixed(base: &Path, suffix: &str) -> PathBuf {
    let mut s = base.as_os_str().to_owned();
    s.push("~");
    s.push(suffix);
    PathBuf::from(s)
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
    fn keeps_newest_n() {
        // verifies REQ-SYN-008
        let root = tempfile::tempdir().unwrap();
        let keep = 2;
        let v = Versioner::new(root.path(), keep);
        fs::create_dir_all(root.path().join("d")).unwrap();
        for i in 0..4 {
            let p = root.path().join("d").join("f.txt");
            fs::write(&p, format!("v{i}")).unwrap();
            v.archive(&p, "d/f.txt").unwrap();
            assert!(!p.exists());
        }
        let list = v.list("d/f.txt").unwrap();
        assert_eq!(list.len(), keep as usize);
        assert_eq!(fs::read_to_string(&list[0].path).unwrap(), "v3");
        assert_eq!(fs::read_to_string(&list[1].path).unwrap(), "v2");
        assert!(v.list("d/other").unwrap().is_empty());
    }

    #[test]
    fn zero_keep_removes() {
        let root = tempfile::tempdir().unwrap();
        let p = root.path().join("f");
        fs::write(&p, "x").unwrap();
        Versioner::new(root.path(), 0).archive(&p, "f").unwrap();
        assert!(!p.exists());
        assert!(Versioner::new(root.path(), 0).list("f").unwrap().is_empty());
    }
}
