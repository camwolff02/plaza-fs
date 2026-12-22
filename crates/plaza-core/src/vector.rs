// SPDX-License-Identifier: AGPL-3.0-only
//! Version vectors: per-device counters that order file versions causally.

use vstd::prelude::*;

verus! {

/// One device's counter in a version vector.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Counter {
    pub id: u64,
    pub value: u64,
}

/// A version vector. Well formed when ids are strictly ascending and no value is zero.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Vector {
    pub counters: Vec<Counter>,
}

/// The causal relation between two versions.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ordering {
    Equal,
    Greater,
    Lesser,
    Concurrent,
}

/// Why a vector operation failed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VectorError {
    /// A counter would exceed `u64::MAX`.
    Overflow,
}

pub open spec fn spec_get(s: Seq<Counter>, id: u64) -> u64
    decreases s.len(),
{
    if s.len() == 0 {
        0
    } else if s[0].id == id {
        s[0].value
    } else {
        spec_get(s.drop_first(), id)
    }
}

pub open spec fn spec_well_formed(s: Seq<Counter>) -> bool {
    (forall|i: int, j: int| 0 <= i < j < s.len() ==> s[i].id < s[j].id)
        && (forall|i: int| 0 <= i < s.len() ==> s[i].value > 0)
}

pub open spec fn spec_dominates(a: Seq<Counter>, b: Seq<Counter>) -> bool {
    forall|id: u64| spec_get(a, id) >= spec_get(b, id)
}

/// The id at position `i`, or 2^64 past the end: everything below it at `i` has been read.
pub open spec fn spec_head(s: Seq<Counter>, i: int) -> int {
    if 0 <= i < s.len() {
        s[i].id as int
    } else {
        0x1_0000_0000_0000_0000
    }
}

pub open spec fn spec_min(a: int, b: int) -> int {
    if a <= b { a } else { b }
}

pub open spec fn spec_max(a: u64, b: u64) -> u64 {
    if a >= b { a } else { b }
}

/// An id that appears nowhere reads as zero.
pub proof fn lemma_get_absent(s: Seq<Counter>, id: u64)
    requires forall|k: int| 0 <= k < s.len() ==> s[k].id != id,
    ensures spec_get(s, id) == 0,
    decreases s.len(),
{
    if s.len() > 0 {
        assert(s[0].id != id);
        assert forall|k: int| 0 <= k < s.drop_first().len() implies s.drop_first()[k].id != id by {
            assert(s.drop_first()[k] == s[k + 1]);
        }
        lemma_get_absent(s.drop_first(), id);
    }
}

/// The first counter with `id` gives its value.
pub proof fn lemma_get_first(s: Seq<Counter>, i: int, id: u64)
    requires 0 <= i < s.len(), s[i].id == id, forall|k: int| 0 <= k < i ==> s[k].id != id,
    ensures spec_get(s, id) == s[i].value,
    decreases s.len(),
{
    if i > 0 {
        assert(s[0].id != id);
        assert forall|k: int| 0 <= k < i - 1 implies s.drop_first()[k].id != id by {
            assert(s.drop_first()[k] == s[k + 1]);
        }
        lemma_get_first(s.drop_first(), i - 1, id);
    }
}

/// In a well-formed vector every counter is found by its id.
pub proof fn lemma_get_at(s: Seq<Counter>, i: int)
    requires spec_well_formed(s), 0 <= i < s.len(),
    ensures spec_get(s, s[i].id) == s[i].value,
{
    lemma_get_first(s, i, s[i].id);
}

/// In a well-formed vector an id strictly between two neighbours reads as zero.
pub proof fn lemma_get_gap(s: Seq<Counter>, i: int, id: u64)
    requires
        spec_well_formed(s),
        0 <= i <= s.len(),
        i == 0 || s[i - 1].id < id,
        (id as int) < spec_head(s, i),
    ensures spec_get(s, id) == 0,
{
    assert forall|k: int| 0 <= k < s.len() implies s[k].id != id by {
        if k < i - 1 {
            assert(s[k].id < s[i - 1].id);
        } else if k > i {
            assert(s[i].id < s[k].id);
        }
    }
    lemma_get_absent(s, id);
}

/// Appending a counter whose id is new changes only that id.
pub proof fn lemma_get_push(s: Seq<Counter>, c: Counter, id: u64)
    requires forall|k: int| 0 <= k < s.len() ==> s[k].id != c.id,
    ensures spec_get(s.push(c), id) == if id == c.id { c.value } else { spec_get(s, id) },
    decreases s.len(),
{
    if s.len() == 0 {
        assert(s.push(c).drop_first() =~= s);
    } else {
        assert(s.push(c).drop_first() =~= s.drop_first().push(c));
        assert(s[0].id != c.id);
        assert forall|k: int| 0 <= k < s.drop_first().len() implies s.drop_first()[k].id != c.id by {
            assert(s.drop_first()[k] == s[k + 1]);
        }
        lemma_get_push(s.drop_first(), c, id);
    }
}

/// Appending a counter above every id keeps a vector well formed.
pub proof fn lemma_push_well_formed(s: Seq<Counter>, c: Counter)
    requires spec_well_formed(s), c.value > 0, forall|k: int| 0 <= k < s.len() ==> s[k].id < c.id,
    ensures
        spec_well_formed(s.push(c)),
        forall|id: u64| #[trigger] spec_get(s.push(c), id) == if id == c.id { c.value } else { spec_get(s, id) },
{
    assert forall|id: u64| #[trigger] spec_get(s.push(c), id) == if id == c.id { c.value } else { spec_get(s, id) } by {
        lemma_get_push(s, c, id);
    }
}

impl Vector {
    pub open spec fn view_get(&self, id: u64) -> u64 {
        spec_get(self.counters@, id)
    }

    pub open spec fn well_formed(&self) -> bool {
        spec_well_formed(self.counters@)
    }

    /// The empty vector, which every other vector dominates.
    pub fn new() -> (v: Vector)
        ensures v.well_formed(), forall|id: u64| v.view_get(id) == 0,
    {
        Vector { counters: Vec::new() }
    }

    /// Checks the well-formedness invariant on a vector received from the wire.
    pub fn check_well_formed(&self) -> (b: bool)
        ensures b == self.well_formed(),
    {
        let n = self.counters.len();
        let mut i: usize = 0;
        while i < n
            invariant
                n == self.counters.len(),
                i <= n,
                forall|k: int| 0 <= k < i ==> self.counters@[k].value > 0,
                forall|k: int, l: int| 0 <= k < l < i ==> self.counters@[k].id < self.counters@[l].id,
            decreases n - i,
        {
            if self.counters[i].value == 0 {
                return false;
            }
            if i > 0 && self.counters[i - 1].id >= self.counters[i].id {
                return false;
            }
            i = i + 1;
        }
        true
    }

    /// The counter for `id`, or zero.
    pub fn get(&self, id: u64) -> (v: u64)
        ensures v == self.view_get(id),
    {
        let mut i: usize = 0;
        while i < self.counters.len()
            invariant
                i <= self.counters.len(),
                forall|k: int| 0 <= k < i ==> self.counters@[k].id != id,
            decreases self.counters.len() - i,
        {
            if self.counters[i].id == id {
                proof {
                    lemma_get_first(self.counters@, i as int, id);
                }
                return self.counters[i].value;
            }
            i = i + 1;
        }
        proof {
            lemma_get_absent(self.counters@, id);
        }
        0
    }

    /// Compares two well-formed vectors.
    pub fn compare(&self, other: &Vector) -> (o: Ordering)
        requires self.well_formed(), other.well_formed(),
        ensures
            o == Ordering::Equal ==> forall|id: u64| self.view_get(id) == other.view_get(id),
            o == Ordering::Greater ==> spec_dominates(self.counters@, other.counters@)
                && exists|id: u64| self.view_get(id) > other.view_get(id),
            o == Ordering::Lesser ==> spec_dominates(other.counters@, self.counters@)
                && exists|id: u64| other.view_get(id) > self.view_get(id),
            o == Ordering::Concurrent ==> (exists|id: u64| self.view_get(id) > other.view_get(id))
                && (exists|id: u64| other.view_get(id) > self.view_get(id)),
    {
        let mut greater = false;
        let mut lesser = false;
        let mut i: usize = 0;
        let mut j: usize = 0;
        let a = &self.counters;
        let b = &other.counters;
        let ghost sa = a@;
        let ghost sb = b@;
        proof {
            assert forall|id: u64| (id as int) < spec_min(spec_head(sa, 0), spec_head(sb, 0))
                implies spec_get(sa, id) == 0 && spec_get(sb, id) == 0 by {
                lemma_get_gap(sa, 0, id);
                lemma_get_gap(sb, 0, id);
            }
        }
        while i < a.len() || j < b.len()
            invariant
                sa == a@, sb == b@,
                spec_well_formed(sa), spec_well_formed(sb),
                i <= sa.len(), j <= sb.len(),
                i > 0 ==> (sa[i - 1].id as int) < spec_min(spec_head(sa, i as int), spec_head(sb, j as int)),
                j > 0 ==> (sb[j - 1].id as int) < spec_min(spec_head(sa, i as int), spec_head(sb, j as int)),
                greater ==> exists|id: u64| spec_get(sa, id) > spec_get(sb, id),
                lesser ==> exists|id: u64| spec_get(sb, id) > spec_get(sa, id),
                !greater ==> forall|id: u64| (id as int) < spec_min(spec_head(sa, i as int), spec_head(sb, j as int))
                    ==> #[trigger] spec_get(sa, id) <= spec_get(sb, id),
                !lesser ==> forall|id: u64| (id as int) < spec_min(spec_head(sa, i as int), spec_head(sb, j as int))
                    ==> #[trigger] spec_get(sb, id) <= spec_get(sa, id),
            decreases a.len() - i + b.len() - j,
        {
            let ghost f = spec_min(spec_head(sa, i as int), spec_head(sb, j as int));
            let ghost (i0, j0) = (i as int, j as int);
            if j >= b.len() || (i < a.len() && a[i].id < b[j].id) {
                let ghost id0 = sa[i0].id;
                proof {
                    lemma_get_at(sa, i0);
                    lemma_get_gap(sb, j0, id0);
                }
                greater = true;
                i = i + 1;
                proof {
                    let f2 = spec_min(spec_head(sa, i as int), spec_head(sb, j as int));
                    if !lesser {
                        assert forall|id: u64| (id as int) < f2 implies #[trigger] spec_get(sb, id) <= spec_get(sa, id)
                            by {
                            if (id as int) < f || id == id0 {
                            } else {
                                lemma_get_gap(sa, i as int, id);
                                lemma_get_gap(sb, j0, id);
                            }
                        }
                    }
                }
            } else if i >= a.len() || b[j].id < a[i].id {
                let ghost id0 = sb[j0].id;
                proof {
                    lemma_get_at(sb, j0);
                    lemma_get_gap(sa, i0, id0);
                }
                lesser = true;
                j = j + 1;
                proof {
                    let f2 = spec_min(spec_head(sa, i as int), spec_head(sb, j as int));
                    if !greater {
                        assert forall|id: u64| (id as int) < f2 implies #[trigger] spec_get(sa, id) <= spec_get(sb, id)
                            by {
                            if (id as int) < f || id == id0 {
                            } else {
                                lemma_get_gap(sa, i0, id);
                                lemma_get_gap(sb, j as int, id);
                            }
                        }
                    }
                }
            } else {
                let ghost id0 = sa[i0].id;
                proof {
                    lemma_get_at(sa, i0);
                    lemma_get_at(sb, j0);
                }
                if a[i].value > b[j].value {
                    greater = true;
                } else if a[i].value < b[j].value {
                    lesser = true;
                }
                i = i + 1;
                j = j + 1;
                proof {
                    let f2 = spec_min(spec_head(sa, i as int), spec_head(sb, j as int));
                    assert forall|id: u64| (id as int) < f2 && (id as int) >= f && id != id0
                        implies spec_get(sa, id) == 0 && spec_get(sb, id) == 0 by {
                        lemma_get_gap(sa, i as int, id);
                        lemma_get_gap(sb, j as int, id);
                    }
                }
            }
        }
        proof {
            assert(spec_min(spec_head(sa, i as int), spec_head(sb, j as int)) == 0x1_0000_0000_0000_0000);
            if greater {
                let id = choose|id: u64| spec_get(sa, id) > spec_get(sb, id);
                assert(self.view_get(id) > other.view_get(id));
            }
            if lesser {
                let id = choose|id: u64| spec_get(sb, id) > spec_get(sa, id);
                assert(other.view_get(id) > self.view_get(id));
            }
            if !lesser {
                assert(spec_dominates(sa, sb)) by {
                    assert forall|id: u64| spec_get(sa, id) >= spec_get(sb, id) by {
                        assert(spec_get(sb, id) <= spec_get(sa, id));
                    }
                }
            }
            if !greater {
                assert(spec_dominates(sb, sa)) by {
                    assert forall|id: u64| spec_get(sb, id) >= spec_get(sa, id) by {
                        assert(spec_get(sa, id) <= spec_get(sb, id));
                    }
                }
            }
        }
        if greater && lesser {
            Ordering::Concurrent
        } else if greater {
            Ordering::Greater
        } else if lesser {
            Ordering::Lesser
        } else {
            Ordering::Equal
        }
    }

    /// The least upper bound: every counter is the maximum of the two inputs.
    pub fn merge(&self, other: &Vector) -> (m: Vector)
        requires self.well_formed(), other.well_formed(),
        ensures
            m.well_formed(),
            forall|id: u64| m.view_get(id) == if self.view_get(id) >= other.view_get(id) {
                self.view_get(id)
            } else {
                other.view_get(id)
            },
    {
        let mut out: Vec<Counter> = Vec::new();
        let mut i: usize = 0;
        let mut j: usize = 0;
        let a = &self.counters;
        let b = &other.counters;
        let ghost sa = a@;
        let ghost sb = b@;
        proof {
            assert forall|id: u64| (id as int) < spec_min(spec_head(sa, 0), spec_head(sb, 0))
                implies spec_get(sa, id) == 0 && spec_get(sb, id) == 0 by {
                lemma_get_gap(sa, 0, id);
                lemma_get_gap(sb, 0, id);
            }
        }
        while i < a.len() || j < b.len()
            invariant
                sa == a@, sb == b@,
                spec_well_formed(sa), spec_well_formed(sb),
                i <= sa.len(), j <= sb.len(),
                i > 0 ==> (sa[i - 1].id as int) < spec_min(spec_head(sa, i as int), spec_head(sb, j as int)),
                j > 0 ==> (sb[j - 1].id as int) < spec_min(spec_head(sa, i as int), spec_head(sb, j as int)),
                spec_well_formed(out@),
                forall|k: int| 0 <= k < out@.len() ==> (out@[k].id as int) < spec_min(spec_head(sa, i as int), spec_head(sb, j as int)),
                forall|id: u64| (id as int) < spec_min(spec_head(sa, i as int), spec_head(sb, j as int))
                    ==> #[trigger] spec_get(out@, id) == spec_max(spec_get(sa, id), spec_get(sb, id)),
            decreases a.len() - i + b.len() - j,
        {
            let ghost f = spec_min(spec_head(sa, i as int), spec_head(sb, j as int));
            let ghost (i0, j0) = (i as int, j as int);
            let ghost before = out@;
            if j >= b.len() || (i < a.len() && a[i].id < b[j].id) {
                let ghost id0 = sa[i0].id;
                proof {
                    lemma_get_at(sa, i0);
                    lemma_get_gap(sb, j0, id0);
                    lemma_push_well_formed(before, a@[i0]);
                }
                out.push(a[i]);
                i = i + 1;
                proof {
                    let f2 = spec_min(spec_head(sa, i as int), spec_head(sb, j as int));
                    assert forall|id: u64| (id as int) < f2 implies #[trigger] spec_get(out@, id)
                        == spec_max(spec_get(sa, id), spec_get(sb, id)) by {
                        if (id as int) < f || id == id0 {
                        } else {
                            lemma_get_gap(sa, i as int, id);
                            lemma_get_gap(sb, j0, id);
                            lemma_get_absent(before, id);
                        }
                    }
                }
            } else if i >= a.len() || b[j].id < a[i].id {
                let ghost id0 = sb[j0].id;
                proof {
                    lemma_get_at(sb, j0);
                    lemma_get_gap(sa, i0, id0);
                    lemma_push_well_formed(before, b@[j0]);
                }
                out.push(b[j]);
                j = j + 1;
                proof {
                    let f2 = spec_min(spec_head(sa, i as int), spec_head(sb, j as int));
                    assert forall|id: u64| (id as int) < f2 implies #[trigger] spec_get(out@, id)
                        == spec_max(spec_get(sa, id), spec_get(sb, id)) by {
                        if (id as int) < f || id == id0 {
                        } else {
                            lemma_get_gap(sa, i0, id);
                            lemma_get_gap(sb, j as int, id);
                            lemma_get_absent(before, id);
                        }
                    }
                }
            } else {
                let ghost id0 = sa[i0].id;
                proof {
                    lemma_get_at(sa, i0);
                    lemma_get_at(sb, j0);
                }
                let v = if a[i].value >= b[j].value { a[i].value } else { b[j].value };
                let c = Counter { id: a[i].id, value: v };
                proof {
                    lemma_push_well_formed(before, c);
                }
                out.push(c);
                i = i + 1;
                j = j + 1;
                proof {
                    let f2 = spec_min(spec_head(sa, i as int), spec_head(sb, j as int));
                    assert forall|id: u64| (id as int) < f2 implies #[trigger] spec_get(out@, id)
                        == spec_max(spec_get(sa, id), spec_get(sb, id)) by {
                        if (id as int) < f || id == id0 {
                        } else {
                            lemma_get_gap(sa, i as int, id);
                            lemma_get_gap(sb, j as int, id);
                            lemma_get_absent(before, id);
                        }
                    }
                }
            }
        }
        proof {
            assert(spec_min(spec_head(sa, i as int), spec_head(sb, j as int)) == 0x1_0000_0000_0000_0000);
        }
        Vector { counters: out }
    }

    /// The version a device produces when it changes a file it has seen at `self`.
    /// The device's counter becomes `max(old + 1, now)`, a hybrid of a logical counter
    /// and wall-clock seconds, so a device whose state was lost cannot reuse a counter.
    pub fn update(&self, id: u64, now: u64) -> (r: Result<Vector, VectorError>)
        requires self.well_formed(),
        ensures
            r.is_ok() ==> r.unwrap().well_formed()
                && r.unwrap().view_get(id) > self.view_get(id)
                && forall|other: u64| other != id ==> r.unwrap().view_get(other) == self.view_get(other),
    {
        let old = self.get(id);
        if old == u64::MAX {
            return Err(VectorError::Overflow);
        }
        let bumped = old + 1;
        let value = if now > bumped { now } else { bumped };
        let mut out: Vec<Counter> = Vec::new();
        let mut placed = false;
        let mut i: usize = 0;
        let ghost sv = self.counters@;
        let ghost nc = Counter { id, value };
        proof {
            assert forall|x: u64| (x as int) < spec_head(sv, 0) implies spec_get(sv, x) == 0
                && spec_get(out@, x) == 0 by {
                lemma_get_gap(sv, 0, x);
            }
        }
        while i < self.counters.len()
            invariant
                sv == self.counters@,
                spec_well_formed(sv),
                nc == (Counter { id, value }),
                value > 0,
                i <= sv.len(),
                spec_well_formed(out@),
                forall|k: int| 0 <= k < out@.len() ==> (out@[k].id as int) < spec_head(sv, i as int),
                !placed ==> forall|k: int| 0 <= k < out@.len() ==> out@[k].id < id,
                !placed ==> forall|k: int| 0 <= k < i ==> sv[k].id < id,
                placed ==> (id as int) < spec_head(sv, i as int),
                placed ==> spec_get(out@, id) == value,
                i > 0 ==> (sv[i - 1].id as int) < spec_head(sv, i as int),
                forall|x: u64| x != id && (x as int) < spec_head(sv, i as int) ==> #[trigger] spec_get(out@, x)
                    == spec_get(sv, x),
            decreases self.counters.len() - i,
        {
            let ghost i0 = i as int;
            let ghost before = out@;
            let ghost was_placed = placed;
            let c = self.counters[i];
            proof {
                lemma_get_at(sv, i0);
            }
            if !placed && c.id >= id {
                proof {
                    lemma_push_well_formed(before, nc);
                }
                out.push(Counter { id, value });
                placed = true;
                if c.id != id {
                    proof {
                        lemma_push_well_formed(before.push(nc), c);
                    }
                    out.push(c);
                }
            } else {
                proof {
                    lemma_push_well_formed(before, c);
                }
                out.push(c);
            }
            i = i + 1;
            proof {
                assert forall|x: u64| x != id && (x as int) < spec_head(sv, i as int) implies #[trigger] spec_get(out@, x)
                    == spec_get(sv, x) by {
                    if (x as int) < spec_head(sv, i0) || x == c.id {
                    } else {
                        lemma_get_gap(sv, i as int, x);
                        lemma_get_absent(out@, x);
                    }
                }
            }
        }
        if !placed {
            proof {
                lemma_push_well_formed(out@, nc);
            }
            out.push(Counter { id, value });
        }
        Ok(Vector { counters: out })
    }
}

} // verus!

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn vector(pairs: &[(u64, u64)]) -> Vector {
        Vector {
            counters: pairs
                .iter()
                .map(|&(id, value)| Counter { id, value })
                .collect(),
        }
    }

    fn arb_vector() -> impl Strategy<Value = Vector> {
        proptest::collection::btree_map(0u64..12, 1u64..4, 0..8).prop_map(|m| Vector {
            counters: m
                .into_iter()
                .map(|(id, value)| Counter { id, value })
                .collect(),
        })
    }

    #[test]
    fn well_formedness() {
        assert!(Vector::new().check_well_formed());
        assert!(vector(&[(1, 1), (3, 2)]).check_well_formed());
        assert!(!vector(&[(3, 1), (1, 2)]).check_well_formed());
        assert!(!vector(&[(1, 1), (1, 2)]).check_well_formed());
        assert!(!vector(&[(1, 0)]).check_well_formed());
    }

    #[test]
    fn get_compare_merge_update() {
        let a = vector(&[(1, 2), (4, 1)]);
        let b = vector(&[(1, 1), (5, 3)]);
        assert_eq!(a.get(4), 1);
        assert_eq!(a.get(2), 0);
        assert_eq!(a.compare(&a), Ordering::Equal);
        assert_eq!(a.compare(&b), Ordering::Concurrent);
        assert_eq!(a.compare(&Vector::new()), Ordering::Greater);
        assert_eq!(Vector::new().compare(&a), Ordering::Lesser);
        assert_eq!(a.merge(&b), vector(&[(1, 2), (4, 1), (5, 3)]));
        assert_eq!(a.update(3, 0).unwrap(), vector(&[(1, 2), (3, 1), (4, 1)]));
        assert_eq!(a.update(4, 100).unwrap(), vector(&[(1, 2), (4, 100)]));
        assert_eq!(a.update(9, 0).unwrap(), vector(&[(1, 2), (4, 1), (9, 1)]));
        assert_eq!(
            vector(&[(1, u64::MAX)]).update(1, 0),
            Err(VectorError::Overflow)
        );
    }

    proptest! {
        #[test]
        fn compare_is_antisymmetric(a in arb_vector(), b in arb_vector()) {
            let expected = match a.compare(&b) {
                Ordering::Equal => Ordering::Equal,
                Ordering::Greater => Ordering::Lesser,
                Ordering::Lesser => Ordering::Greater,
                Ordering::Concurrent => Ordering::Concurrent,
            };
            prop_assert_eq!(b.compare(&a), expected);
            prop_assert_eq!(a.compare(&b) == Ordering::Equal, a == b);
        }

        #[test]
        fn merge_dominates_both_inputs(a in arb_vector(), b in arb_vector()) {
            let m = a.merge(&b);
            prop_assert!(m.check_well_formed());
            prop_assert!(matches!(m.compare(&a), Ordering::Greater | Ordering::Equal));
            prop_assert!(matches!(m.compare(&b), Ordering::Greater | Ordering::Equal));
        }

        #[test]
        fn update_moves_only_its_id(a in arb_vector(), id in 0u64..12, now in 0u64..8) {
            let r = a.update(id, now).unwrap();
            prop_assert!(r.check_well_formed());
            prop_assert_eq!(r.compare(&a), Ordering::Greater);
            for other in 0u64..12 {
                if other != id {
                    prop_assert_eq!(r.get(other), a.get(other));
                }
            }
        }
    }
}
