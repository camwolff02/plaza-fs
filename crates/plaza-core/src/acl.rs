// SPDX-License-Identifier: AGPL-3.0-only
//! The folder access-control state machine.
//!
//! A folder's access list is an append-only log of signed operations (grants, revokes
//! and invitation claims). Every peer orders the log the same way (identity-v1,
//! "Ordering") and folds it through [`apply`], so every peer computes the same access
//! list. Signatures and ordering are checked by the caller; this module decides
//! authority. Authority checks ignore expiry so that the fold does not depend on the
//! local clock; expiry only limits access at query time ([`role_of`]).

use vstd::prelude::*;

use crate::path::{covers, is_normalized};
use crate::role::{Role, may_grant};

verus! {

/// A 32-byte public key or operation id, held as four big-endian words.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Structural)]
pub struct Key {
    pub w0: u64,
    pub w1: u64,
    pub w2: u64,
    pub w3: u64,
}

/// A grant that is currently in force.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ActiveGrant {
    /// The id of the op that created this grant (a Grant or a Claim).
    pub op: Key,
    pub issuer: Key,
    pub subject: Key,
    /// The subject is an invitation key that a persona may claim.
    pub invite: bool,
    pub role: Role,
    pub prefix: Vec<u8>,
    /// Unix seconds; zero means the grant never expires.
    pub expires_at: i64,
}

/// The evaluated access list of one folder.
#[derive(Clone, Debug)]
pub struct AclState {
    pub owner: Key,
    pub grants: Vec<ActiveGrant>,
}

/// The decoded body of one access-list operation.
#[derive(Clone, Debug)]
pub enum OpBody {
    Grant { subject: Key, invite: bool, role: Role, prefix: Vec<u8>, expires_at: i64 },
    Revoke { target: Key },
    /// The caller has verified the invitation key's signature over the claim.
    Claim { target: Key, persona: Key },
}

/// One access-list operation, with its id and author already authenticated.
#[derive(Clone, Debug)]
pub struct Op {
    pub id: Key,
    pub author: Key,
    pub body: OpBody,
}

/// Why an operation was rejected. A rejected op changes nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AclError {
    Unauthorized,
    InvalidRole,
    InvalidPath,
    UnknownTarget,
    DuplicateOp,
    OwnerImmutable,
    ClaimMismatch,
}

pub open spec fn spec_grant_ok(g: ActiveGrant) -> bool {
    g.role.spec_rank() >= 1 && g.role.spec_rank() <= 3
}

impl AclState {
    /// Every grant holds a role between viewer and manager; only the owner is owner.
    pub open spec fn well_formed(&self) -> bool {
        forall|i: int| 0 <= i < self.grants@.len() ==> spec_grant_ok(#[trigger] self.grants@[i])
    }

    /// The access list of a new folder: the owner and nobody else.
    pub fn new(owner: Key) -> (s: AclState)
        ensures s.well_formed(), s.owner == owner, s.grants@.len() == 0,
    {
        AclState { owner, grants: Vec::new() }
    }
}

pub open spec fn spec_live(g: ActiveGrant, now: Option<i64>) -> bool {
    match now {
        None => true,
        Some(t) => g.expires_at == 0 || t < g.expires_at,
    }
}

pub open spec fn spec_applies(g: ActiveGrant, subject: Key, path: Seq<u8>, now: Option<i64>) -> bool {
    !g.invite && g.subject == subject && crate::path::spec_covers(g.prefix@, path) && spec_live(g, now)
}

/// The highest-ranked role among the grants that apply, scanning in log order.
pub open spec fn spec_best(grants: Seq<ActiveGrant>, subject: Key, path: Seq<u8>, now: Option<i64>) -> Role
    decreases grants.len(),
{
    if grants.len() == 0 {
        Role::None
    } else {
        let rest = spec_best(grants.drop_last(), subject, path, now);
        let g = grants.last();
        if spec_applies(g, subject, path, now) && g.role.spec_rank() > rest.spec_rank() {
            g.role
        } else {
            rest
        }
    }
}

pub open spec fn spec_role_of(state: AclState, subject: Key, path: Seq<u8>, now: Option<i64>) -> Role {
    if subject == state.owner {
        Role::Owner
    } else {
        spec_best(state.grants@, subject, path, now)
    }
}

/// The best role `subject` holds over `path`. `now = None` ignores expiry (used for
/// authority while folding the log); `Some(t)` drops grants expired at `t`.
pub fn role_of(state: &AclState, subject: Key, path: &[u8], now: Option<i64>) -> (r: Role)
    ensures
        r == spec_role_of(*state, subject, path@, now),
        subject == state.owner ==> r == Role::Owner,
        subject != state.owner ==> forall|i: int| 0 <= i < state.grants@.len()
            && spec_applies(#[trigger] state.grants@[i], subject, path@, now)
            ==> state.grants@[i].role.spec_rank() <= r.spec_rank(),
        subject != state.owner && state.well_formed() ==> r.spec_rank() <= 3,
        subject != state.owner && r != Role::None ==> exists|i: int| 0 <= i < state.grants@.len()
            && spec_applies(#[trigger] state.grants@[i], subject, path@, now) && state.grants@[i].role == r,
{
    if subject == state.owner {
        return Role::Owner;
    }
    let mut best = Role::None;
    let mut i: usize = 0;
    while i < state.grants.len()
        invariant
            i <= state.grants@.len(),
            subject != state.owner,
            state.well_formed() ==> best.spec_rank() <= 3,
            best == spec_best(state.grants@.subrange(0, i as int), subject, path@, now),
            forall|k: int| 0 <= k < i && spec_applies(#[trigger] state.grants@[k], subject, path@, now)
                ==> state.grants@[k].role.spec_rank() <= best.spec_rank(),
            best != Role::None ==> exists|k: int| 0 <= k < state.grants@.len()
                && spec_applies(#[trigger] state.grants@[k], subject, path@, now) && state.grants@[k].role == best,
        decreases state.grants.len() - i,
    {
        let g = &state.grants[i];
        proof {
            let sub = state.grants@.subrange(0, i as int + 1);
            assert(sub.drop_last() =~= state.grants@.subrange(0, i as int));
            assert(sub.last() == state.grants@[i as int]);
        }
        let live = match now {
            None => true,
            Some(t) => g.expires_at == 0 || t < g.expires_at,
        };
        if !g.invite && g.subject == subject && live && covers(g.prefix.as_slice(), path)
            && g.role.rank() > best.rank() {
            best = g.role;
        }
        i = i + 1;
    }
    assert(state.grants@.subrange(0, i as int) =~= state.grants@);
    best
}

fn find_grant(state: &AclState, op: Key) -> (r: Option<usize>)
    ensures
        r.is_some() ==> r.unwrap() < state.grants@.len() && state.grants@[r.unwrap() as int].op == op,
{
    let mut i: usize = 0;
    while i < state.grants.len()
        invariant i <= state.grants@.len(),
        decreases state.grants.len() - i,
    {
        if state.grants[i].op == op {
            return Some(i);
        }
        i = i + 1;
    }
    None
}

fn remove_at(grants: &mut Vec<ActiveGrant>, index: usize)
    requires index < old(grants)@.len(),
    ensures final(grants)@ == old(grants)@.remove(index as int),
{
    grants.remove(index);
}

/// Applies one operation. On success the state changes as the op describes; on error it
/// is unchanged.
pub fn apply(state: &mut AclState, op: &Op) -> (r: Result<(), AclError>)
    requires old(state).well_formed(),
    ensures
        final(state).well_formed(),
        final(state).owner == old(state).owner,
        r.is_err() ==> final(state).grants@ == old(state).grants@,
        r.is_ok() ==> match op.body {
            OpBody::Grant { subject, role, prefix, .. } => crate::role::spec_may_grant(
                spec_role_of(*old(state), op.author, prefix@, None),
                role,
            ) && final(state).grants@.drop_last() == old(state).grants@ && final(state).grants@.len()
                == old(state).grants@.len() + 1 && final(state).grants@.last().role == role
                && final(state).grants@.last().subject == subject
                && final(state).grants@.last().prefix@ == prefix@,
            OpBody::Revoke { target } => exists|k: int| 0 <= k < old(state).grants@.len()
                && old(state).grants@[k].op == target
                && final(state).grants@ == old(state).grants@.remove(k),
            OpBody::Claim { target, persona } => exists|k: int| 0 <= k < old(state).grants@.len()
                && old(state).grants@[k].op == target
                && old(state).grants@[k].invite
                && final(state).grants@.drop_last() == old(state).grants@.remove(k)
                && final(state).grants@.len() == old(state).grants@.len()
                && final(state).grants@.last().subject == persona
                && !final(state).grants@.last().invite
                && final(state).grants@.last().role == old(state).grants@[k].role
                && final(state).grants@.last().prefix@ == old(state).grants@[k].prefix@,
        },
{
    if find_grant(state, op.id).is_some() {
        return Err(AclError::DuplicateOp);
    }
    match &op.body {
        OpBody::Grant { subject, invite, role, prefix, expires_at } => {
            if role.rank() < 1 || role.rank() > 3 {
                return Err(AclError::InvalidRole);
            }
            if !is_normalized(prefix.as_slice()) {
                return Err(AclError::InvalidPath);
            }
            if *subject == state.owner {
                return Err(AclError::OwnerImmutable);
            }
            let author_role = role_of(state, op.author, prefix.as_slice(), None);
            if !may_grant(author_role, *role) {
                return Err(AclError::Unauthorized);
            }
            let g = ActiveGrant {
                op: op.id,
                issuer: op.author,
                subject: *subject,
                invite: *invite,
                role: *role,
                prefix: prefix.clone(),
                expires_at: *expires_at,
            };
            state.grants.push(g);
            Ok(())
        },
        OpBody::Revoke { target } => {
            let idx = match find_grant(state, *target) {
                Some(i) => i,
                None => return Err(AclError::UnknownTarget),
            };
            let target_role = state.grants[idx].role;
            let target_subject = state.grants[idx].subject;
            let author_role = role_of(state, op.author, state.grants[idx].prefix.as_slice(), None);
            let allowed = op.author == state.owner || op.author == target_subject
                || (author_role.can_manage() && author_role.at_least(target_role));
            if !allowed {
                return Err(AclError::Unauthorized);
            }
            remove_at(&mut state.grants, idx);
            Ok(())
        },
        OpBody::Claim { target, persona } => {
            if *persona != op.author {
                return Err(AclError::ClaimMismatch);
            }
            if *persona == state.owner {
                return Err(AclError::OwnerImmutable);
            }
            let idx = match find_grant(state, *target) {
                Some(i) => i,
                None => return Err(AclError::UnknownTarget),
            };
            if !state.grants[idx].invite {
                return Err(AclError::ClaimMismatch);
            }
            let t = &state.grants[idx];
            let g = ActiveGrant {
                op: op.id,
                issuer: t.issuer,
                subject: *persona,
                invite: false,
                role: t.role,
                prefix: t.prefix.clone(),
                expires_at: t.expires_at,
            };
            remove_at(&mut state.grants, idx);
            state.grants.push(g);
            Ok(())
        },
    }
}

} // verus!

#[cfg(test)]
mod tests {
    use super::*;

    fn key(n: u64) -> Key {
        Key {
            w0: n,
            w1: 0,
            w2: 0,
            w3: 0,
        }
    }

    fn grant(id: u64, author: u64, subject: u64, role: Role, prefix: &[u8], invite: bool) -> Op {
        Op {
            id: key(id),
            author: key(author),
            body: OpBody::Grant {
                subject: key(subject),
                invite,
                role,
                prefix: prefix.to_vec(),
                expires_at: 0,
            },
        }
    }

    #[test]
    fn grants_and_escalation() {
        let mut s = AclState::new(key(1));
        assert_eq!(
            apply(&mut s, &grant(10, 1, 2, Role::Manager, b"a", false)),
            Ok(())
        );
        assert_eq!(role_of(&s, key(2), b"a/b", None), Role::Manager);
        assert_eq!(role_of(&s, key(2), b"b", None), Role::None);
        assert_eq!(role_of(&s, key(1), b"b", None), Role::Owner);
        assert_eq!(
            apply(&mut s, &grant(11, 2, 3, Role::Owner, b"a", false)),
            Err(AclError::InvalidRole)
        );
        assert_eq!(
            apply(&mut s, &grant(12, 2, 3, Role::Editor, b"b", false)),
            Err(AclError::Unauthorized)
        );
        assert_eq!(
            apply(&mut s, &grant(13, 2, 3, Role::Editor, b"a/c", false)),
            Ok(())
        );
        assert_eq!(
            apply(&mut s, &grant(14, 3, 4, Role::Viewer, b"a/c", false)),
            Err(AclError::Unauthorized)
        );
        assert_eq!(
            apply(&mut s, &grant(15, 2, 1, Role::Viewer, b"a", false)),
            Err(AclError::OwnerImmutable)
        );
        assert_eq!(
            apply(&mut s, &grant(16, 1, 3, Role::Viewer, b"a/", false)),
            Err(AclError::InvalidPath)
        );
        assert_eq!(
            apply(&mut s, &grant(13, 1, 3, Role::Viewer, b"a", false)),
            Err(AclError::DuplicateOp)
        );
        assert_eq!(s.grants.len(), 2);
    }

    #[test]
    fn revoke_claim_and_expiry() {
        let mut s = AclState::new(key(1));
        assert_eq!(
            apply(&mut s, &grant(10, 1, 2, Role::Editor, b"", false)),
            Ok(())
        );
        let revoke = |id, author, target| Op {
            id: key(id),
            author: key(author),
            body: OpBody::Revoke {
                target: key(target),
            },
        };
        assert_eq!(
            apply(&mut s, &revoke(20, 3, 10)),
            Err(AclError::Unauthorized)
        );
        assert_eq!(
            apply(&mut s, &revoke(21, 1, 99)),
            Err(AclError::UnknownTarget)
        );
        assert_eq!(apply(&mut s, &revoke(22, 1, 10)), Ok(()));
        assert!(s.grants.is_empty());

        assert_eq!(
            apply(&mut s, &grant(30, 1, 50, Role::Viewer, b"x", true)),
            Ok(())
        );
        assert_eq!(role_of(&s, key(50), b"x", None), Role::None);
        let claim = |id, author, persona| Op {
            id: key(id),
            author: key(author),
            body: OpBody::Claim {
                target: key(30),
                persona: key(persona),
            },
        };
        assert_eq!(
            apply(&mut s, &claim(31, 4, 5)),
            Err(AclError::ClaimMismatch)
        );
        assert_eq!(
            apply(&mut s, &claim(32, 1, 1)),
            Err(AclError::OwnerImmutable)
        );
        assert_eq!(apply(&mut s, &claim(33, 4, 4)), Ok(()));
        assert_eq!(role_of(&s, key(4), b"x/y", None), Role::Viewer);

        s.grants[0].expires_at = 100;
        assert_eq!(role_of(&s, key(4), b"x", Some(99)), Role::Viewer);
        assert_eq!(role_of(&s, key(4), b"x", Some(100)), Role::None);
        assert_eq!(role_of(&s, key(4), b"x", None), Role::Viewer);
    }

    #[test]
    fn claim_uses_up_the_invitation() {
        // verifies REQ-SHR-007
        let mut s = AclState::new(key(1));
        assert_eq!(
            apply(&mut s, &grant(30, 1, 50, Role::Editor, b"", true)),
            Ok(())
        );
        let claim = |id, persona| Op {
            id: key(id),
            author: key(persona),
            body: OpBody::Claim {
                target: key(30),
                persona: key(persona),
            },
        };
        assert_eq!(apply(&mut s, &claim(31, 4)), Ok(()));
        assert!(
            s.grants.iter().all(|g| !g.invite),
            "a claim must remove the invite grant it names"
        );
        assert_eq!(
            apply(&mut s, &claim(32, 5)),
            Err(AclError::UnknownTarget),
            "a second persona must not claim a used invitation"
        );
        let revoke = Op {
            id: key(40),
            author: key(1),
            body: OpBody::Revoke { target: key(31) },
        };
        assert_eq!(apply(&mut s, &revoke), Ok(()));
        assert_eq!(role_of(&s, key(4), b"a", None), Role::None);
        assert_eq!(
            apply(&mut s, &claim(33, 4)),
            Err(AclError::UnknownTarget),
            "claiming the old invitation again must not undo the revoke"
        );
        assert_eq!(role_of(&s, key(4), b"a", None), Role::None);
    }
}
