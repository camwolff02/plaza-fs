// SPDX-License-Identifier: AGPL-3.0-only
//! Access roles and the rule for which role may grant which.

use vstd::prelude::*;

verus! {

/// A persona's level of access to a folder subtree. Roles are totally ordered.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    None,
    Viewer,
    Editor,
    Manager,
    Owner,
}

impl Role {
    pub open spec fn spec_rank(self) -> u8 {
        match self {
            Role::None => 0,
            Role::Viewer => 1,
            Role::Editor => 2,
            Role::Manager => 3,
            Role::Owner => 4,
        }
    }

    pub fn rank(self) -> (r: u8)
        ensures r == self.spec_rank(),
    {
        match self {
            Role::None => 0,
            Role::Viewer => 1,
            Role::Editor => 2,
            Role::Manager => 3,
            Role::Owner => 4,
        }
    }

    pub fn at_least(self, other: Role) -> (b: bool)
        ensures b == (self.spec_rank() >= other.spec_rank()),
    {
        self.rank() >= other.rank()
    }

    pub fn can_read(self) -> (b: bool)
        ensures b == (self.spec_rank() >= 1),
    {
        self.rank() >= 1
    }

    pub fn can_write(self) -> (b: bool)
        ensures b == (self.spec_rank() >= 2),
    {
        self.rank() >= 2
    }

    pub fn can_manage(self) -> (b: bool)
        ensures b == (self.spec_rank() >= 3),
    {
        self.rank() >= 3
    }

    pub fn max(self, other: Role) -> (r: Role)
        ensures
            r.spec_rank() >= self.spec_rank(),
            r.spec_rank() >= other.spec_rank(),
            r == self || r == other,
    {
        if self.rank() >= other.rank() { self } else { other }
    }
}

pub open spec fn spec_may_grant(author: Role, granted: Role) -> bool {
    author.spec_rank() >= 3 && granted.spec_rank() >= 1 && granted.spec_rank() <= 3
        && granted.spec_rank() <= author.spec_rank()
}

/// Whether a persona holding `author` may issue a grant of `granted`. Nobody grants
/// `Owner`, and nobody grants more than they hold.
pub fn may_grant(author: Role, granted: Role) -> (b: bool)
    ensures b == spec_may_grant(author, granted),
{
    author.can_manage() && granted.rank() >= 1 && granted.rank() <= 3 && author.at_least(granted)
}

} // verus!

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Role; 5] = [
        Role::None,
        Role::Viewer,
        Role::Editor,
        Role::Manager,
        Role::Owner,
    ];

    #[test]
    fn ranks_are_ordered() {
        for (i, r) in ALL.iter().enumerate() {
            assert_eq!(usize::from(r.rank()), i);
        }
        assert!(Role::Editor.can_write() && !Role::Viewer.can_write());
        assert!(Role::Manager.can_manage() && !Role::Editor.can_manage());
        assert!(Role::Viewer.can_read() && !Role::None.can_read());
        assert_eq!(Role::Viewer.max(Role::Manager), Role::Manager);
    }

    #[test]
    fn grants_never_exceed_author_or_reach_owner() {
        for a in ALL {
            for g in ALL {
                let expected =
                    a.rank() >= 3 && g.rank() >= 1 && g.rank() <= 3 && g.rank() <= a.rank();
                assert_eq!(may_grant(a, g), expected, "{a:?} granting {g:?}");
            }
        }
        assert!(!may_grant(Role::Owner, Role::Owner));
        assert!(may_grant(Role::Owner, Role::Manager));
        assert!(!may_grant(Role::Editor, Role::Viewer));
    }
}
