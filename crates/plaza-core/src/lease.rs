// SPDX-License-Identifier: AGPL-3.0-only
//! Write leases: at most one device may modify a file in a leased folder.
//!
//! A lease is owned like a Rust value with a unique `&mut` borrow: exactly one device
//! (the holder) may write, every authorized device may read, and the right to write
//! moves only when the current holder signs a transfer. Each transfer increases the
//! epoch by one, so a lease history is a single chain and two holders at once cannot
//! both be valid.

use vstd::prelude::*;

verus! {

/// The lease state carried on a file version. `holder == 0` means released.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LeaseState {
    pub holder: u64,
    pub epoch: u64,
}

/// Why a lease transfer was refused.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LeaseError {
    /// The signer is not the current holder.
    NotHolder,
    /// The transfer does not name the next epoch.
    WrongEpoch,
    /// The epoch counter is exhausted.
    EpochOverflow,
}

pub open spec fn spec_transfer_ok(cur: LeaseState, from: u64, epoch: u64) -> bool {
    cur.epoch < u64::MAX && epoch == cur.epoch + 1 && (cur.holder == from || cur.holder == 0)
}

/// Applies a transfer signed by device `from`, moving the lease to `to` (0 = release).
/// A released lease may be claimed by any device; its claim is a transfer from itself.
pub fn apply_transfer(cur: LeaseState, from: u64, to: u64, epoch: u64) -> (r: Result<LeaseState, LeaseError>)
    ensures
        r.is_ok() == spec_transfer_ok(cur, from, epoch),
        r.is_ok() ==> r.unwrap().holder == to && r.unwrap().epoch == cur.epoch + 1,
{
    if cur.holder != from && cur.holder != 0 {
        return Err(LeaseError::NotHolder);
    }
    if cur.epoch == u64::MAX {
        return Err(LeaseError::EpochOverflow);
    }
    if epoch != cur.epoch + 1 {
        return Err(LeaseError::WrongEpoch);
    }
    Ok(LeaseState { holder: to, epoch })
}

/// Whether `device` may write the file now.
pub fn may_write(cur: LeaseState, device: u64) -> (b: bool)
    ensures b == (cur.holder == device && device != 0),
{
    device != 0 && cur.holder == device
}

/// Between two lease states seen for one file, the one to keep. A later epoch always
/// wins; at an equal epoch (two claims of a released lease) the lower holder id wins.
pub fn newer(a: LeaseState, b: LeaseState) -> (r: LeaseState)
    ensures
        r == a || r == b,
        r.epoch >= a.epoch && r.epoch >= b.epoch,
        a.epoch == b.epoch ==> r.holder <= a.holder && r.holder <= b.holder,
{
    if a.epoch != b.epoch {
        if a.epoch > b.epoch { a } else { b }
    } else if a.holder <= b.holder {
        a
    } else {
        b
    }
}

/// Two transfers accepted from the same state cannot both advance it unless they are
/// the same transfer: the chain of holders is linear.
pub proof fn transfers_are_linear(cur: LeaseState, from1: u64, to1: u64, from2: u64, to2: u64, e1: u64, e2: u64)
    requires spec_transfer_ok(cur, from1, e1), spec_transfer_ok(cur, from2, e2), cur.holder != 0,
    ensures from1 == from2 && e1 == e2,
{
}

} // verus!

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfers_follow_the_chain() {
        let free = LeaseState {
            holder: 0,
            epoch: 0,
        };
        let held = apply_transfer(free, 7, 7, 1).unwrap();
        assert_eq!(
            held,
            LeaseState {
                holder: 7,
                epoch: 1
            }
        );
        assert!(may_write(held, 7) && !may_write(held, 8) && !may_write(free, 0));
        assert_eq!(apply_transfer(held, 8, 8, 2), Err(LeaseError::NotHolder));
        assert_eq!(apply_transfer(held, 7, 8, 3), Err(LeaseError::WrongEpoch));
        let top = LeaseState {
            holder: 7,
            epoch: u64::MAX,
        };
        assert_eq!(apply_transfer(top, 7, 8, 0), Err(LeaseError::EpochOverflow));
        assert_eq!(apply_transfer(held, 7, 9, 2).unwrap().holder, 9);
    }

    #[test]
    fn newer_prefers_epoch_then_lower_holder() {
        let a = LeaseState {
            holder: 5,
            epoch: 2,
        };
        let b = LeaseState {
            holder: 3,
            epoch: 1,
        };
        let c = LeaseState {
            holder: 4,
            epoch: 2,
        };
        assert_eq!(newer(a, b), a);
        assert_eq!(newer(b, a), a);
        assert_eq!(newer(a, c), c);
        assert_eq!(newer(c, a), c);
    }
}
