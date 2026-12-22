// SPDX-License-Identifier: AGPL-3.0-only
//! Formally verified decision logic for Plaza.
//!
//! Every function in this crate is pure and deterministic, so two peers that see the
//! same inputs reach the same decision. The bodies are written inside `verus!` blocks:
//! a plain `cargo build` erases the specifications, and `cargo verus verify -p plaza-core`
//! proves them. Overflow freedom and in-bounds indexing in this crate are discharged by
//! the verifier, which is why the arithmetic and indexing lints are relaxed here only.
#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
#![allow(clippy::wildcard_enum_match_arm, missing_debug_implementations)]
// Verus style: plain `x = x + 1` and `len() == 0` keep each step a single spec-visible expression.
#![allow(clippy::assign_op_pattern, clippy::len_zero)]
// vstd has no specification for `u64::is_multiple_of`.
#![allow(clippy::manual_is_multiple_of)]
// A `Default` impl for `Vector` would add public API the crate does not define.
#![allow(clippy::new_without_default)]

pub mod acl;
pub mod blocks;
pub mod conflict;
pub mod lease;
pub mod path;
pub mod role;
pub mod vector;
