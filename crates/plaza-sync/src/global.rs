// SPDX-License-Identifier: AGPL-3.0-only
//! The global view of a folder: the winning entry per name over all device indexes.

use plaza_core::conflict::wins;
use plaza_core::lease::{LeaseState, newer};
use plaza_core::vector::{Ordering, Vector};
use plaza_proto::convert::vector_to_core;
use plaza_proto::ids::DeviceId;
use plaza_proto::v1;
use plaza_store::{FolderKind, LOCAL_DEVICE};

use crate::engine::Inner;
use crate::error::Result;
use crate::fsutil::conflict_key;
use crate::ignore::Ignore;

pub(crate) fn core_vector(f: &v1::FileInfo) -> Option<Vector> {
    let v = f
        .version
        .as_ref()
        .map(vector_to_core)
        .unwrap_or_else(Vector::new);
    v.check_well_formed().then_some(v)
}

pub(crate) fn lease_state(l: &v1::Lease) -> LeaseState {
    LeaseState {
        holder: l.holder,
        epoch: l.epoch,
    }
}

pub(crate) fn global(e: &Inner, name: &str) -> Result<Option<v1::FileInfo>> {
    Ok(winner(e.leased(), &e.store.entries(e.folder(), name)?))
}

// REQ-SYN-001, REQ-SYN-005, REQ-SYN-009
pub(crate) fn winner(leased: bool, entries: &[(DeviceId, v1::FileInfo)]) -> Option<v1::FileInfo> {
    let known = entries
        .iter()
        .find(|(d, _)| *d == LOCAL_DEVICE)
        .and_then(|(_, f)| f.lease.as_ref())
        .map_or(0, |l| l.epoch);
    let candidates: Vec<(&v1::FileInfo, Vector)> = entries
        .iter()
        .filter(|(_, f)| !f.invalid)
        .filter(|(d, f)| {
            !(leased && *d != LOCAL_DEVICE && f.lease.as_ref().map_or(0, |l| l.epoch) < known)
        })
        .filter_map(|(_, f)| core_vector(f).map(|v| (f, v)))
        .collect();
    let mut best: Option<&(&v1::FileInfo, Vector)> = None;
    for c in &candidates {
        if candidates
            .iter()
            .any(|o| o.1.compare(&c.1) == Ordering::Greater)
        {
            continue;
        }
        best = Some(match best {
            None => c,
            Some(b) => match c.1.compare(&b.1) {
                Ordering::Equal => b,
                Ordering::Greater | Ordering::Lesser | Ordering::Concurrent => {
                    if wins(conflict_key(c.0), conflict_key(b.0)) {
                        c
                    } else {
                        b
                    }
                }
            },
        });
    }
    let mut out = best?.0.clone();
    if leased {
        out.lease = merged_lease(candidates.iter().map(|(f, _)| *f));
    }
    Some(out)
}

fn merged_lease<'a>(files: impl Iterator<Item = &'a v1::FileInfo>) -> Option<v1::Lease> {
    let mut acc: Option<v1::Lease> = None;
    for l in files.filter_map(|f| f.lease.as_ref()) {
        acc = Some(match acc {
            None => l.clone(),
            Some(cur) => {
                if newer(lease_state(&cur), lease_state(l)) == lease_state(&cur) {
                    cur
                } else {
                    l.clone()
                }
            }
        });
    }
    acc
}

// REQ-SYN-007
pub(crate) fn need(e: &Inner, ignore: &Ignore) -> Result<Vec<v1::FileInfo>> {
    if e.rec.kind == FolderKind::SendOnly {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for name in e.store.names(e.folder())? {
        if ignore.is_ignored(&name) {
            continue;
        }
        let entries = e.store.entries(e.folder(), &name)?;
        let Some(g) = winner(e.leased(), &entries) else {
            continue;
        };
        if e.rec.kind == FolderKind::OnDemand
            && !g.deleted
            && g.kind == i32::from(v1::FileKind::File)
        {
            continue;
        }
        let local = entries
            .iter()
            .find(|(d, _)| *d == LOCAL_DEVICE)
            .map(|(_, f)| f);
        if is_needed(local, &g) {
            out.push(g);
        }
    }
    Ok(out)
}

pub(crate) fn is_needed(local: Option<&v1::FileInfo>, g: &v1::FileInfo) -> bool {
    let Some(l) = local else {
        return !g.deleted;
    };
    match (core_vector(g), core_vector(l)) {
        (Some(gv), Some(lv)) => match gv.compare(&lv) {
            Ordering::Greater | Ordering::Concurrent => true,
            Ordering::Equal | Ordering::Lesser => false,
        },
        (Some(_), None) => true,
        (None, _) => false,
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

    const A: DeviceId = DeviceId::new([1; 32]);
    const B: DeviceId = DeviceId::new([2; 32]);

    fn entry(counters: &[(u64, u64)], modified_s: i64, lease: Option<(u64, u64)>) -> v1::FileInfo {
        v1::FileInfo {
            name: "f".into(),
            modified_s,
            version: Some(v1::Vector {
                counters: counters
                    .iter()
                    .map(|&(id, value)| v1::Counter { id, value })
                    .collect(),
            }),
            lease: lease.map(|(holder, epoch)| v1::Lease {
                holder,
                epoch,
                holder_device: Vec::new(),
            }),
            ..Default::default()
        }
    }

    #[test]
    fn greater_version_wins() {
        // verifies REQ-SYN-001
        let old = entry(&[(1, 1)], 50, None);
        let new = entry(&[(1, 1), (2, 1)], 10, None);
        let w = winner(false, &[(LOCAL_DEVICE, old), (A, new.clone())]).unwrap();
        assert_eq!(w, new);
    }

    #[test]
    fn concurrent_resolved_by_conflict_rule_in_any_order() {
        // verifies REQ-SYN-005
        let a = entry(&[(1, 2)], 100, None);
        let b = entry(&[(2, 2)], 200, None);
        let w1 = winner(false, &[(LOCAL_DEVICE, a.clone()), (A, b.clone())]).unwrap();
        let w2 = winner(false, &[(LOCAL_DEVICE, b.clone()), (B, a)]).unwrap();
        assert_eq!(w1.modified_s, 200, "newer modification time wins");
        assert_eq!(w1, w2);
    }

    #[test]
    fn invalid_entries_do_not_win() {
        // verifies REQ-SYN-007
        let mut local = entry(&[(1, 5)], 100, None);
        local.invalid = true;
        let remote = entry(&[(1, 1)], 10, None);
        assert_eq!(
            winner(false, &[(LOCAL_DEVICE, local), (A, remote.clone())]).unwrap(),
            remote
        );
    }

    #[test]
    fn lower_lease_epoch_ignored_and_leases_merge() {
        // verifies REQ-SYN-009
        let local = entry(&[(1, 1)], 10, Some((7, 3)));
        let stale = entry(&[(1, 1), (2, 9)], 99, Some((2, 2)));
        let w = winner(true, &[(LOCAL_DEVICE, local.clone()), (A, stale)]).unwrap();
        assert_eq!(w.version, local.version);
        let same = entry(&[(1, 1)], 10, Some((9, 4)));
        let w = winner(true, &[(LOCAL_DEVICE, local), (A, same)]).unwrap();
        assert_eq!(w.lease.map(|l| (l.holder, l.epoch)), Some((9, 4)));
    }

    #[test]
    fn need_rules() {
        let g = entry(&[(1, 2)], 0, None);
        assert!(is_needed(None, &g));
        assert!(is_needed(Some(&entry(&[(1, 1)], 0, None)), &g));
        assert!(!is_needed(Some(&g), &g));
        assert!(!is_needed(Some(&entry(&[(1, 3)], 0, None)), &g));
        assert!(is_needed(Some(&entry(&[(2, 1)], 0, None)), &g));
        let mut gone = g.clone();
        gone.deleted = true;
        assert!(!is_needed(None, &gone));
    }
}
