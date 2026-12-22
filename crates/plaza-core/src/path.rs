// SPDX-License-Identifier: AGPL-3.0-only
//! Folder-relative paths: normalization and subtree containment.
//!
//! A normalized path is a non-empty sequence of components separated by single `/`
//! bytes, with no leading or trailing `/`, no empty, `.` or `..` component, and no NUL
//! or `\` byte. The empty path denotes the folder root.

use vstd::prelude::*;

verus! {

pub open spec fn spec_covers(prefix: Seq<u8>, path: Seq<u8>) -> bool {
    prefix.len() == 0 || (prefix.len() <= path.len() && path.subrange(0, prefix.len() as int)
        == prefix && (path.len() == prefix.len() || path[prefix.len() as int] == 47u8))
}

/// Whether the subtree rooted at `prefix` contains `path`. The root (`""`) covers all.
pub fn covers(prefix: &[u8], path: &[u8]) -> (b: bool)
    ensures b == spec_covers(prefix@, path@),
{
    if prefix.len() == 0 {
        return true;
    }
    if prefix.len() > path.len() {
        return false;
    }
    let mut i: usize = 0;
    while i < prefix.len()
        invariant
            0 <= i <= prefix.len(),
            prefix.len() <= path.len(),
            forall|j: int| 0 <= j < i ==> path@[j] == prefix@[j],
        decreases prefix.len() - i,
    {
        if path[i] != prefix[i] {
            assert(path@.subrange(0, prefix.len() as int)[i as int] != prefix@[i as int]);
            return false;
        }
        i = i + 1;
    }
    assert(path@.subrange(0, prefix.len() as int) =~= prefix@);
    path.len() == prefix.len() || path[prefix.len()] == 47u8
}


/// The subtree relation is reflexive.
pub proof fn lemma_covers_reflexive(a: Seq<u8>)
    ensures spec_covers(a, a),
{
    assert(a.subrange(0, a.len() as int) =~= a);
}

/// The subtree relation is transitive.
pub proof fn lemma_covers_transitive(a: Seq<u8>, b: Seq<u8>, c: Seq<u8>)
    requires spec_covers(a, b), spec_covers(b, c),
    ensures spec_covers(a, c),
{
    if a.len() > 0 {
        assert(b.len() > 0);
        assert forall|k: int| 0 <= k < a.len() implies c.subrange(0, a.len() as int)[k] == a[k] by {
            assert(c.subrange(0, b.len() as int)[k] == b[k]);
            assert(b.subrange(0, a.len() as int)[k] == a[k]);
        }
        assert(c.subrange(0, a.len() as int) =~= a);
        if a.len() < b.len() {
            assert(c.subrange(0, b.len() as int)[a.len() as int] == b[a.len() as int]);
        }
    }
}

/// `path[s..e]` is one whole component: bounded by separators or the ends, none inside.
pub open spec fn spec_component(path: Seq<u8>, s: int, e: int) -> bool {
    0 <= s <= e <= path.len() && (s == 0 || path[s - 1] == 47u8) && (e == path.len() || path[e]
        == 47u8) && forall|k: int| s <= k < e ==> path[k] != 47u8
}

pub open spec fn spec_component_ok(path: Seq<u8>, s: int, e: int) -> bool {
    e > s && path.subrange(s, e) != seq![46u8] && path.subrange(s, e) != seq![46u8, 46u8]
}

proof fn lemma_component_ok(path: Seq<u8>, s: int, e: int)
    requires 0 <= s <= e <= path.len(),
    ensures
        spec_component_ok(path, s, e) == (e > s && !(e - s == 1 && path[s] == 46u8) && !(e - s == 2
            && path[s] == 46u8 && path[s + 1] == 46u8)),
{
    let sub = path.subrange(s, e);
    if e - s == 1 && path[s] == 46u8 {
        assert(sub =~= seq![46u8]);
    }
    if e - s == 2 && path[s] == 46u8 && path[s + 1] == 46u8 {
        assert(sub =~= seq![46u8, 46u8]);
    }
    if sub == seq![46u8] {
        assert(sub.len() == 1 && sub[0] == path[s]);
    }
    if sub == seq![46u8, 46u8] {
        assert(sub.len() == 2 && sub[0] == path[s] && sub[1] == path[s + 1]);
    }
}

pub open spec fn spec_is_normalized(path: Seq<u8>) -> bool {
    path.len() == 0 || ((forall|k: int| 0 <= k < path.len() ==> path[k] != 0u8 && path[k] != 92u8)
        && forall|s: int, e: int| #[trigger] spec_component(path, s, e) ==> spec_component_ok(path, s, e))
}

/// Whether `path` is a normalized folder path (see the module documentation).
/// The empty path is the root and is normalized.
pub fn is_normalized(path: &[u8]) -> (b: bool)
    ensures b == spec_is_normalized(path@),
{
    let n = path.len();
    if n == 0 {
        return true;
    }
    let mut start: usize = 0;
    let mut i: usize = 0;
    while i <= n
        invariant
            start <= i,
            i <= n,
            0 < n == path.len(),
            start == 0 || path@[start - 1] == 47u8,
            forall|k: int| start <= k < i ==> path@[k] != 47u8,
            forall|k: int| 0 <= k < i ==> path@[k] != 0u8 && path@[k] != 92u8,
            forall|s: int, e: int| #[trigger] spec_component(path@, s, e) && e < i ==> spec_component_ok(path@, s, e),
        decreases n + 1 - i,
    {
        let at_end = i == n;
        let sep = if at_end { true } else { path[i] == 47u8 };
        if !at_end && (path[i] == 0u8 || path[i] == 92u8) {
            return false;
        }
        if sep {
            assert(spec_component(path@, start as int, i as int));
            proof {
                lemma_component_ok(path@, start as int, i as int);
            }
            let len = i - start;
            if len == 0 {
                return false;
            }
            if len == 1 && path[start] == 46u8 {
                return false;
            }
            if len == 2 && path[start] == 46u8 && path[start + 1] == 46u8 {
                return false;
            }
            assert forall|s: int, e: int| #[trigger] spec_component(path@, s, e) && e <= i
                implies spec_component_ok(path@, s, e) by {
                if e == i {
                    if s < start {
                        assert(path@[start - 1] == 47u8);
                    } else if s > start {
                        assert(path@[s - 1] != 47u8);
                    }
                }
            }
            if at_end {
                return true;
            }
            start = i + 1;
        } else {
            assert forall|s: int, e: int| #[trigger] spec_component(path@, s, e) && e <= i
                implies spec_component_ok(path@, s, e) by {}
        }
        i = i + 1;
    }
    true
}

} // verus!

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_respects_component_boundaries() {
        assert!(covers(b"", b"a/b"));
        assert!(covers(b"a", b"a"));
        assert!(covers(b"a", b"a/b"));
        assert!(covers(b"a/b", b"a/b/c"));
        assert!(!covers(b"a", b"ab"));
        assert!(!covers(b"a/b", b"a"));
        assert!(!covers(b"b", b"a/b"));
    }

    #[test]
    fn normalized_paths() {
        for p in [&b""[..], b"a", b"a/b", b"..a", b"a./.b", b"a/.../c"] {
            assert!(is_normalized(p), "{p:?}");
        }
        for p in [
            &b"/"[..],
            b"/a",
            b"a/",
            b"a//b",
            b".",
            b"..",
            b"a/./b",
            b"a/../b",
            b"a/..",
            b"a\0b",
            b"a\\b",
        ] {
            assert!(!is_normalized(p), "{p:?}");
        }
    }
}
