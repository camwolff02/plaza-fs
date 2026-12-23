// SPDX-License-Identifier: AGPL-3.0-only
//! Deterministic choice between two concurrent versions of one file.
//!
//! When two versions are concurrent, every peer must pick the same winner, or the
//! cluster never converges. The loser is kept as a conflict copy, so no data is lost.

use vstd::prelude::*;

verus! {

/// The fields of a file version that decide a conflict.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ConflictKey {
    pub invalid: bool,
    pub deleted: bool,
    pub modified_s: i64,
    pub modified_ns: i32,
    pub modified_by: u64,
    /// First eight bytes of the version's `blocks_hash`, big endian.
    pub content_tag: u64,
}

pub open spec fn spec_rank_tuple(k: ConflictKey) -> (int, int, int, int, int, int) {
    (
        if k.invalid { 0 } else { 1 },
        if k.deleted { 0 } else { 1 },
        k.modified_s as int,
        k.modified_ns as int,
        k.modified_by as int,
        k.content_tag as int,
    )
}

pub open spec fn spec_lex_gt(a: (int, int, int, int, int, int), b: (int, int, int, int, int, int)) -> bool {
    a.0 > b.0 || (a.0 == b.0 && (a.1 > b.1 || (a.1 == b.1 && (a.2 > b.2 || (a.2 == b.2 && (a.3
        > b.3 || (a.3 == b.3 && (a.4 > b.4 || (a.4 == b.4 && a.5 > b.5)))))))))
}

pub open spec fn spec_wins(a: ConflictKey, b: ConflictKey) -> bool {
    spec_lex_gt(spec_rank_tuple(a), spec_rank_tuple(b))
}

/// Whether version `a` wins against concurrent version `b`.
///
/// A valid version beats an invalid one, a live file beats a deletion (so a conflicting
/// delete never destroys an edit), then the newer modification time wins, and the
/// modifying device and the content break exact ties.
pub fn wins(a: ConflictKey, b: ConflictKey) -> (r: bool)
    ensures r == spec_wins(a, b),
{
    if a.invalid != b.invalid {
        return !a.invalid;
    }
    if a.deleted != b.deleted {
        return !a.deleted;
    }
    if a.modified_s != b.modified_s {
        return a.modified_s > b.modified_s;
    }
    if a.modified_ns != b.modified_ns {
        return a.modified_ns > b.modified_ns;
    }
    if a.modified_by != b.modified_by {
        return a.modified_by > b.modified_by;
    }
    a.content_tag > b.content_tag
}

// verifies REQ-PRJ-002
/// Exactly one of two distinct keys wins, so all peers agree on the winner.
pub proof fn wins_is_asymmetric_and_total(a: ConflictKey, b: ConflictKey)
    requires spec_rank_tuple(a) != spec_rank_tuple(b),
    ensures spec_wins(a, b) != spec_wins(b, a),
{
}

/// Winning is transitive, so the winner among many concurrent versions is well defined.
pub proof fn wins_is_transitive(a: ConflictKey, b: ConflictKey, c: ConflictKey)
    requires spec_wins(a, b), spec_wins(b, c),
    ensures spec_wins(a, c),
{
}

} // verus!

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn key() -> impl Strategy<Value = ConflictKey> {
        (
            any::<bool>(),
            any::<bool>(),
            -2i64..2,
            -2i32..2,
            0u64..3,
            0u64..3,
        )
            .prop_map(
                |(invalid, deleted, modified_s, modified_ns, modified_by, content_tag)| {
                    ConflictKey {
                        invalid,
                        deleted,
                        modified_s,
                        modified_ns,
                        modified_by,
                        content_tag,
                    }
                },
            )
    }

    #[test]
    fn precedence() {
        let base = ConflictKey {
            invalid: false,
            deleted: false,
            modified_s: 10,
            modified_ns: 0,
            modified_by: 1,
            content_tag: 1,
        };
        assert!(wins(
            base,
            ConflictKey {
                invalid: true,
                modified_s: 99,
                ..base
            }
        ));
        assert!(wins(
            base,
            ConflictKey {
                deleted: true,
                modified_s: 99,
                ..base
            }
        ));
        assert!(wins(
            ConflictKey {
                modified_s: 11,
                ..base
            },
            base
        ));
        assert!(wins(
            ConflictKey {
                modified_ns: 1,
                ..base
            },
            base
        ));
        assert!(wins(
            ConflictKey {
                modified_by: 2,
                ..base
            },
            base
        ));
        assert!(wins(
            ConflictKey {
                content_tag: 2,
                ..base
            },
            base
        ));
        assert!(!wins(base, base));
    }

    proptest! {
        #[test]
        fn exactly_one_distinct_key_wins(a in key(), b in key()) {
            prop_assume!(a != b);
            prop_assert!(wins(a, b) != wins(b, a));
        }
    }
}
