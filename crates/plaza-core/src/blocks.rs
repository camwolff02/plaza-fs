// SPDX-License-Identifier: AGPL-3.0-only
//! Block size selection and block arithmetic.

use vstd::prelude::*;

verus! {

/// The smallest block size: 128 KiB.
pub const MIN_BLOCK_SIZE: u32 = 131072;
/// The largest block size: 16 MiB.
pub const MAX_BLOCK_SIZE: u32 = 16777216;
/// A file is split into fewer than this many blocks when the block size allows it.
pub const DESIRED_MAX_BLOCKS: u64 = 2000;

pub open spec fn spec_valid_block_size(bs: u32) -> bool {
    bs == 131072u32 || bs == 262144u32 || bs == 524288u32 || bs == 1048576u32 || bs
        == 2097152u32 || bs == 4194304u32 || bs == 8388608u32 || bs == 16777216u32
}

/// Whether `bs` is a block size a receiver must accept: a power of two in range.
pub fn is_valid_block_size(bs: u32) -> (b: bool)
    ensures b == spec_valid_block_size(bs),
{
    let mut s: u32 = MIN_BLOCK_SIZE;
    while s <= MAX_BLOCK_SIZE
        invariant
            s == 131072u32 || s == 262144u32 || s == 524288u32 || s == 1048576u32 || s == 2097152u32
                || s == 4194304u32 || s == 8388608u32 || s == 16777216u32 || s == 33554432u32,
            spec_valid_block_size(bs) ==> bs >= s,
        decreases 33554432u32 - s,
    {
        if s == bs {
            return true;
        }
        if s == MAX_BLOCK_SIZE {
            return false;
        }
        s = s * 2;
    }
    false
}

/// The block size for a file of `size` bytes: the smallest valid size that splits the
/// file into fewer than `DESIRED_MAX_BLOCKS` blocks, capped at `MAX_BLOCK_SIZE`.
pub fn block_size_for(size: u64) -> (bs: u32)
    ensures spec_valid_block_size(bs),
{
    let mut bs: u32 = MIN_BLOCK_SIZE;
    while bs < MAX_BLOCK_SIZE
        invariant spec_valid_block_size(bs),
        decreases MAX_BLOCK_SIZE - bs,
    {
        if size / u64::from(bs) < DESIRED_MAX_BLOCKS {
            return bs;
        }
        bs = bs * 2;
    }
    bs
}

/// The number of blocks of size `bs` needed for `size` bytes (zero for an empty file).
pub fn block_count(size: u64, bs: u32) -> (n: u64)
    requires bs > 0,
    ensures
        n * (bs as u64) >= size,
        n == 0 || (n - 1) * (bs as u64) < size,
{
    let b = u64::from(bs);
    let q = size / b;
    proof {
        let (x, d) = (size as int, b as int);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(x, d);
        assert(0 <= x % d < d) by {
            vstd::arithmetic::div_mod::lemma_mod_bound(x, d);
        }
        assert((q as int) * d <= x) by (nonlinear_arith)
            requires x == d * (q as int) + x % d, 0 <= x % d;
        assert(x % d != 0 ==> (q as int) * d < x) by (nonlinear_arith)
            requires x == d * (q as int) + x % d, 0 <= x % d;
        assert(x % d != 0 ==> (q as int + 1) * d >= x) by (nonlinear_arith)
            requires x == d * (q as int) + x % d, x % d < d;
        assert(q > 0 ==> (q as int - 1) * d < x) by (nonlinear_arith)
            requires x == d * (q as int) + x % d, 0 <= x % d, d > 0;
        assert((q as int) <= (q as int) * d) by (nonlinear_arith)
            requires d > 0, q >= 0;
    }
    if size % b == 0 { q } else { q + 1 }
}

/// The byte offset of block `index`, or `None` if it overflows.
pub fn block_offset(index: u64, bs: u32) -> (o: Option<u64>)
    ensures o.is_some() ==> o.unwrap() == index * (bs as u64),
{
    let b = u64::from(bs);
    proof {
        if b != 0 && index <= u64::MAX / b {
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(u64::MAX as int, b as int);
            vstd::arithmetic::div_mod::lemma_mod_bound(u64::MAX as int, b as int);
            assert((index as int) * (b as int) <= u64::MAX as int) by (nonlinear_arith)
                requires
                    index as int <= (u64::MAX as int) / (b as int),
                    u64::MAX as int == (b as int) * ((u64::MAX as int) / (b as int)) + (u64::MAX as int) % (b as int),
                    0 <= (u64::MAX as int) % (b as int),
                    b > 0;
        }
    }
    if b != 0 && index > u64::MAX / b {
        return None;
    }
    Some(index * b)
}

} // verus!

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_sizes_are_the_powers_of_two_in_range() {
        let mut s = MIN_BLOCK_SIZE;
        while s <= MAX_BLOCK_SIZE {
            assert!(is_valid_block_size(s));
            assert!(!is_valid_block_size(s + 1));
            s *= 2;
        }
        assert!(!is_valid_block_size(0));
        assert!(!is_valid_block_size(MIN_BLOCK_SIZE / 2));
        assert!(!is_valid_block_size(MAX_BLOCK_SIZE * 2));
    }

    #[test]
    fn block_size_and_count() {
        assert_eq!(block_size_for(0), MIN_BLOCK_SIZE);
        assert_eq!(block_size_for(u64::from(MIN_BLOCK_SIZE) * 2000), 262144);
        assert_eq!(block_size_for(u64::MAX), MAX_BLOCK_SIZE);
        assert_eq!(block_count(0, 4), 0);
        assert_eq!(block_count(8, 4), 2);
        assert_eq!(block_count(9, 4), 3);
        assert_eq!(block_count(u64::MAX, 1), u64::MAX);
        assert_eq!(block_offset(3, 4), Some(12));
        assert_eq!(block_offset(u64::MAX, 2), None);
        assert_eq!(block_offset(u64::MAX, 0), Some(0));
    }
}
