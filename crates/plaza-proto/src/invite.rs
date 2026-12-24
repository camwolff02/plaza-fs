// SPDX-License-Identifier: AGPL-3.0-only
//! The text form of an invitation.

use data_encoding::BASE64URL_NOPAD;
use prost::Message;

use crate::error::{ProtoError, Result};
use crate::v1;

const PREFIX: &str = "plaza-invite:";
const MAX_INPUT: usize = 64 * 1024;

/// Encodes an invitation as `plaza-invite:` plus unpadded base64url.
pub fn encode_invitation(inv: &v1::Invitation) -> String {
    format!("{PREFIX}{}", BASE64URL_NOPAD.encode(&inv.encode_to_vec()))
}

/// Parses the text form, ignoring surrounding whitespace. Input over 64 KiB is rejected.
pub fn decode_invitation(text: &str) -> Result<v1::Invitation> {
    let text = text.trim();
    if text.len() > MAX_INPUT {
        return Err(ProtoError::Decode("invitation too long".into()));
    }
    let payload = text
        .strip_prefix(PREFIX)
        .ok_or_else(|| ProtoError::Decode("missing plaza-invite: prefix".into()))?;
    let bytes = BASE64URL_NOPAD
        .decode(payload.as_bytes())
        .map_err(|e| ProtoError::Decode(e.to_string()))?;
    v1::Invitation::decode(bytes.as_slice()).map_err(|e| ProtoError::Decode(e.to_string()))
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

    fn sample() -> v1::Invitation {
        v1::Invitation {
            folder_genesis: vec![1, 2, 3],
            acl_ops: vec![vec![4], vec![5, 6]],
            grant_op: vec![7; 32],
            invite_secret: vec![8; 32],
            inviter_device: vec![9; 32],
            address_hints: vec!["10.0.0.1:1".into()],
            inviter_name: "Ann".into(),
            folder_label: "Photos".into(),
        }
    }

    #[test]
    fn round_trip_with_whitespace() {
        let text = format!("  {}\n", encode_invitation(&sample()));
        assert_eq!(decode_invitation(&text).unwrap(), sample());
    }

    #[test]
    fn rejects_bad_input() {
        assert!(decode_invitation("nope").is_err());
        assert!(decode_invitation("plaza-invite:!!!").is_err());
        let big = format!("{PREFIX}{}", "A".repeat(MAX_INPUT));
        assert!(decode_invitation(&big).is_err());
    }
}
