// SPDX-License-Identifier: AGPL-3.0-only
//! Wire schema, identifiers, signatures and framing for Plaza.

// REQ-PRJ-001
pub mod convert;
pub mod error;
pub mod frame;
pub mod identity;
pub mod ids;
pub mod invite;
pub mod keys;
pub mod sign;

pub use error::{ProtoError, Result};

/// Generated protobuf messages for `plaza.v1`.
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::wildcard_enum_match_arm,
    missing_docs,
    missing_debug_implementations
)]
pub mod v1 {
    include!(concat!(env!("OUT_DIR"), "/plaza.v1.rs"));
}
