// SPDX-License-Identifier: AGPL-3.0-only
//! `.plazaignore` patterns: a Syncthing-like subset where the first match wins.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

use crate::error::{Result, SyncError, io};
use crate::fsutil::{IGNORE_FILE, is_reserved};

/// The parsed ignore rules of one folder (REQ-SYN-006).
#[derive(Debug, Default)]
pub struct Ignore {
    rules: Vec<Rule>,
}

#[derive(Debug)]
struct Rule {
    negate: bool,
    set: GlobSet,
}

impl Ignore {
    /// Loads `<root>/.plazaignore`; a missing file means no patterns. Fails on a bad pattern.
    pub fn load(root: &Path) -> Result<Self> {
        let path = root.join(IGNORE_FILE);
        match fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(io(&path)(e)),
        }
    }

    /// Parses ignore file text. Fails on a pattern that is not a valid glob.
    pub fn parse(text: &str) -> Result<Self> {
        let mut rules = Vec::new();
        for (i, raw) in text.lines().enumerate() {
            let line_no = i.saturating_add(1);
            let line = raw.trim();
            if line.is_empty() || line.starts_with("//") || line.starts_with('#') {
                continue;
            }
            let mut pattern = line;
            let mut negate = false;
            let mut fold = false;
            loop {
                if let Some(rest) = pattern.strip_prefix('!') {
                    negate = true;
                    pattern = rest;
                } else if let Some(rest) = pattern.strip_prefix("(?i)") {
                    fold = true;
                    pattern = rest;
                } else {
                    break;
                }
            }
            let anchored = pattern.starts_with('/');
            let pattern = pattern.trim_start_matches('/').trim_end_matches('/');
            if pattern.is_empty() {
                continue;
            }
            let globs = if anchored || pattern.contains('/') {
                [pattern.to_string(), format!("{pattern}/**")]
            } else {
                [format!("**/{pattern}"), format!("**/{pattern}/**")]
            };
            let mut set = GlobSetBuilder::new();
            for g in globs {
                let glob = GlobBuilder::new(&g)
                    .literal_separator(true)
                    .case_insensitive(fold)
                    .build()
                    .map_err(|source| SyncError::Pattern {
                        line: line_no,
                        source,
                    })?;
                set.add(glob);
            }
            let set = set.build().map_err(|source| SyncError::Pattern {
                line: line_no,
                source,
            })?;
            rules.push(Rule { negate, set });
        }
        Ok(Self { rules })
    }

    /// Whether `path` (a folder-relative name) is excluded from sync.
    ///
    /// The `.plaza/` state directory and `.plazaignore` are always excluded.
    pub fn is_ignored(&self, path: &str) -> bool {
        if is_reserved(path) {
            return true;
        }
        self.rules
            .iter()
            .find(|r| r.set.is_match(path))
            .is_some_and(|r| !r.negate)
    }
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

    #[track_caller]
    fn check(text: &str, cases: &[(&str, bool)]) {
        let ig = Ignore::parse(text).unwrap();
        for (path, want) in cases {
            assert_eq!(ig.is_ignored(path), *want, "{path:?} under {text:?}");
        }
    }

    #[test]
    fn unanchored_matches_any_depth_and_contents() {
        // verifies REQ-SYN-006
        check(
            "*.tmp\nnode_modules",
            &[
                ("a.tmp", true),
                ("x/y/a.tmp", true),
                ("a.tmpx", false),
                ("node_modules", true),
                ("web/node_modules/pkg/index.js", true),
                ("src/main.rs", false),
            ],
        );
    }

    #[test]
    fn anchored_and_slash_patterns_are_rooted() {
        check(
            "/build\ndocs/*.pdf",
            &[
                ("build", true),
                ("build/out.o", true),
                ("src/build", false),
                ("docs/a.pdf", true),
                ("docs/sub/a.pdf", false),
                ("x/docs/a.pdf", false),
            ],
        );
    }

    #[test]
    fn first_match_wins_with_negation() {
        check(
            "!keep.tmp\n*.tmp",
            &[("keep.tmp", false), ("other.tmp", true)],
        );
        check("*.tmp\n!keep.tmp", &[("keep.tmp", true)]);
    }

    #[test]
    fn wildcards_and_case_folding() {
        check(
            "(?i)*.JPG\nfile?.txt\n[ab]*.log\n/deep/**/x",
            &[
                ("photo.jpg", true),
                ("file1.txt", true),
                ("file12.txt", false),
                ("a1.log", true),
                ("c1.log", false),
                ("deep/1/2/x", true),
            ],
        );
    }

    #[test]
    fn comments_and_reserved() {
        check(
            "// note\n# note\n\n",
            &[(".plaza/tmp/x", true), (".plazaignore", true), ("a", false)],
        );
    }

    #[test]
    fn bad_pattern_names_line() {
        assert!(matches!(
            Ignore::parse("ok\n[unclosed"),
            Err(SyncError::Pattern { line: 2, .. })
        ));
    }

    #[test]
    fn load_missing_file_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!Ignore::load(dir.path()).unwrap().is_ignored("a"));
        fs::write(dir.path().join(IGNORE_FILE), "a\n").unwrap();
        assert!(Ignore::load(dir.path()).unwrap().is_ignored("a"));
    }
}
