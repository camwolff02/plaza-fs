// SPDX-License-Identifier: AGPL-3.0-only
//! Conversions between wire messages and `plaza-core` types.

use plaza_core::role::Role;
use plaza_core::vector::{Counter, Vector};

use crate::v1;

/// Converts a wire vector to the core type, field for field.
pub fn vector_to_core(v: &v1::Vector) -> Vector {
    Vector {
        counters: v
            .counters
            .iter()
            .map(|c| Counter {
                id: c.id,
                value: c.value,
            })
            .collect(),
    }
}

/// Converts a core vector to the wire type, field for field.
pub fn vector_from_core(v: &Vector) -> v1::Vector {
    v1::Vector {
        counters: v
            .counters
            .iter()
            .map(|c| v1::Counter {
                id: c.id,
                value: c.value,
            })
            .collect(),
    }
}

/// Maps a wire role number to a core role; `None` for an unknown number.
pub fn role_to_core(role: i32) -> Option<Role> {
    Some(match v1::Role::try_from(role).ok()? {
        v1::Role::None => Role::None,
        v1::Role::Viewer => Role::Viewer,
        v1::Role::Editor => Role::Editor,
        v1::Role::Manager => Role::Manager,
        v1::Role::Owner => Role::Owner,
    })
}

/// Maps a core role to its wire enum.
pub fn role_from_core(role: Role) -> v1::Role {
    match role {
        Role::None => v1::Role::None,
        Role::Viewer => v1::Role::Viewer,
        Role::Editor => v1::Role::Editor,
        Role::Manager => v1::Role::Manager,
        Role::Owner => v1::Role::Owner,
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

    #[test]
    fn vector_round_trip() {
        let v = v1::Vector {
            counters: vec![
                v1::Counter { id: 1, value: 5 },
                v1::Counter { id: 9, value: 2 },
            ],
        };
        assert_eq!(vector_from_core(&vector_to_core(&v)), v);
    }

    #[test]
    fn role_round_trip_and_unknown() {
        for r in [
            Role::None,
            Role::Viewer,
            Role::Editor,
            Role::Manager,
            Role::Owner,
        ] {
            assert_eq!(role_to_core(i32::from(role_from_core(r))), Some(r));
        }
        assert_eq!(role_to_core(99), None);
        assert_eq!(role_to_core(-1), None);
    }
}
