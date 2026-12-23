// SPDX-License-Identifier: AGPL-3.0-only
//! Typed 32-byte identifiers and their text forms.

use std::fmt;
use std::str::FromStr;

use data_encoding::BASE32_NOPAD;
use plaza_core::acl::Key;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::{ProtoError, Result};

const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
const GROUP: usize = 13;

fn luhn32(group: &[u8]) -> Option<u8> {
    let mut factor = 1u32;
    let mut sum = 0u32;
    for &ch in group {
        let index = u32::try_from(ALPHABET.iter().position(|&a| a == ch)?).ok()?;
        let addend = index.saturating_mul(factor);
        factor = if factor == 1 { 2 } else { 1 };
        sum = sum.saturating_add(addend / 32).saturating_add(addend % 32);
    }
    let check = 32u32.saturating_sub(sum % 32) % 32;
    ALPHABET.get(usize::try_from(check).ok()?).copied()
}

fn encode_checked(bytes: &[u8; 32]) -> String {
    let base = BASE32_NOPAD.encode(bytes).into_bytes();
    let mut with_checks = Vec::with_capacity(56);
    for group in base.chunks(GROUP) {
        with_checks.extend_from_slice(group);
        with_checks.extend(luhn32(group));
    }
    let groups: Vec<&str> = with_checks
        .chunks(7)
        .map(|g| std::str::from_utf8(g).unwrap_or_default())
        .collect();
    groups.join("-")
}

fn decode_checked(text: &str) -> Result<[u8; 32]> {
    let bad = |why: &str| ProtoError::InvalidId(why.to_string());
    let clean: Vec<u8> = text
        .bytes()
        .filter(|&b| b != b'-' && b != b' ')
        .map(|b| match b.to_ascii_uppercase() {
            b'0' => b'O',
            b'1' => b'I',
            b'8' => b'B',
            other => other,
        })
        .collect();
    if clean.len() != 56 {
        return Err(bad("expected 56 characters"));
    }
    let mut base = Vec::with_capacity(52);
    for chunk in clean.as_chunks::<14>().0 {
        let (check, group) = chunk.split_last().ok_or_else(|| bad("short group"))?;
        if luhn32(group) != Some(*check) {
            return Err(bad("check character mismatch"));
        }
        base.extend_from_slice(group);
    }
    let raw = BASE32_NOPAD
        .decode(&base)
        .map_err(|e| ProtoError::InvalidId(e.to_string()))?;
    <[u8; 32]>::try_from(raw.as_slice()).map_err(|_| bad("expected 32 bytes"))
}

fn encode_lower(bytes: &[u8; 32]) -> String {
    BASE32_NOPAD.encode(bytes).to_ascii_lowercase()
}

fn decode_lower(text: &str) -> Result<[u8; 32]> {
    let raw = BASE32_NOPAD
        .decode(text.to_ascii_uppercase().as_bytes())
        .map_err(|e| ProtoError::InvalidId(e.to_string()))?;
    <[u8; 32]>::try_from(raw.as_slice())
        .map_err(|_| ProtoError::InvalidId("expected 32 bytes".into()))
}

fn words(bytes: &[u8; 32]) -> Key {
    let mut w = [0u64; 4];
    for (dst, chunk) in w.iter_mut().zip(bytes.as_chunks::<8>().0) {
        *dst = u64::from_be_bytes(*chunk);
    }
    let [w0, w1, w2, w3] = w;
    Key { w0, w1, w2, w3 }
}

fn unwords(key: &Key) -> [u8; 32] {
    let mut out = [0u8; 32];
    for (dst, w) in out
        .as_chunks_mut::<8>()
        .0
        .iter_mut()
        .zip([key.w0, key.w1, key.w2, key.w3])
    {
        *dst = w.to_be_bytes();
    }
    out
}

pub(crate) fn bytes32(b: &[u8]) -> Result<[u8; 32]> {
    <[u8; 32]>::try_from(b)
        .map_err(|_| ProtoError::InvalidId(format!("expected 32 bytes, got {}", b.len())))
}

macro_rules! id_type {
    ($(#[$meta:meta])* $name:ident, $enc:ident, $dec:ident) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name([u8; 32]);

        impl $name {
            /// Wraps 32 bytes.
            pub const fn new(bytes: [u8; 32]) -> Self {
                Self(bytes)
            }

            /// The 32 bytes.
            pub const fn as_bytes(&self) -> &[u8; 32] {
                &self.0
            }

            /// Wraps a slice that must hold exactly 32 bytes.
            pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
                bytes32(bytes).map(Self)
            }

            /// The four big-endian words used by `plaza-core`.
            pub fn to_key(&self) -> Key {
                words(&self.0)
            }

            /// Rebuilds the id from `plaza-core` words.
            pub fn from_key(key: &Key) -> Self {
                Self(unwords(key))
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&$enc(&self.0))
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({})", stringify!($name), self)
            }
        }

        impl FromStr for $name {
            type Err = ProtoError;

            fn from_str(s: &str) -> Result<Self> {
                $dec(s).map(Self)
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
                s.collect_str(self)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
                let text = String::deserialize(d)?;
                text.parse().map_err(serde::de::Error::custom)
            }
        }
    };
}

id_type!(
    /// A device public key, shown with Luhn check characters.
    DeviceId,
    encode_checked,
    decode_checked
);
id_type!(
    /// A persona public key, shown with Luhn check characters.
    PersonaId,
    encode_checked,
    decode_checked
);
id_type!(
    /// A folder identifier, the hash of its genesis envelope.
    FolderId,
    encode_lower,
    decode_lower
);
id_type!(
    /// An access-list operation identifier, the hash of its envelope.
    OpId,
    encode_lower,
    decode_lower
);

/// The first eight bytes of a device id as a big-endian number, used in version vectors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShortId(pub u64);

impl ShortId {
    /// The numeric value.
    pub const fn value(self) -> u64 {
        self.0
    }
}

impl DeviceId {
    /// The short id of this device.
    pub fn short_id(&self) -> ShortId {
        ShortId(
            self.0
                .first_chunk::<8>()
                .map(|c| u64::from_be_bytes(*c))
                .unwrap_or_default(),
        )
    }
}

impl From<DeviceId> for ShortId {
    fn from(d: DeviceId) -> Self {
        d.short_id()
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

    fn sample() -> [u8; 32] {
        let mut b = [0u8; 32];
        for (i, v) in b.iter_mut().enumerate() {
            *v = u8::try_from(i * 7 + 3).unwrap();
        }
        b
    }

    #[test]
    fn device_id_round_trip_shape() {
        let id = DeviceId::new(sample());
        let s = id.to_string();
        assert_eq!(s.len(), 63);
        assert_eq!(s.split('-').count(), 8);
        assert!(s.split('-').all(|g| g.len() == 7));
        assert_eq!(s.parse::<DeviceId>().unwrap(), id);
    }

    #[test]
    fn parse_tolerates_typos_and_spacing() {
        let id = PersonaId::new(sample());
        let s = id.to_string();
        let sloppy = s
            .to_ascii_lowercase()
            .replace('-', " ")
            .replace('O', "0")
            .replace('I', "1")
            .replace('B', "8");
        assert_eq!(sloppy.parse::<PersonaId>().unwrap(), id);
    }

    #[test]
    fn bad_check_character_rejected() {
        let s = DeviceId::new(sample()).to_string();
        let mut bytes = s.into_bytes();
        let i = bytes.iter().position(|&b| b != b'-').unwrap();
        bytes[i] = if bytes[i] == b'A' { b'C' } else { b'A' };
        let bad = String::from_utf8(bytes).unwrap();
        assert!(matches!(
            bad.parse::<DeviceId>(),
            Err(ProtoError::InvalidId(_))
        ));
        assert!("ABC".parse::<DeviceId>().is_err());
    }

    #[test]
    fn folder_id_lowercase() {
        let id = FolderId::new(sample());
        let s = id.to_string();
        assert_eq!(s.len(), 52);
        assert_eq!(s, s.to_ascii_lowercase());
        assert_eq!(s.parse::<FolderId>().unwrap(), id);
        assert!("abc".parse::<OpId>().is_err());
    }

    #[test]
    fn key_round_trip_big_endian() {
        let id = OpId::new(sample());
        let k = id.to_key();
        assert_eq!(k.w0, u64::from_be_bytes(sample()[..8].try_into().unwrap()));
        assert_eq!(OpId::from_key(&k), id);
    }

    #[test]
    fn from_bytes_requires_32() {
        assert!(DeviceId::from_bytes(&[0; 31]).is_err());
        assert!(DeviceId::from_bytes(&[0; 33]).is_err());
        assert!(DeviceId::from_bytes(&[0; 32]).is_ok());
    }

    #[test]
    fn short_id_is_prefix() {
        let id = DeviceId::new(sample());
        assert_eq!(id.short_id().value(), id.to_key().w0);
    }

    #[test]
    fn serde_as_string() {
        let id = DeviceId::new(sample());
        let json = serde_json::to_string(&id).unwrap();
        assert_eq!(json, format!("\"{id}\""));
        assert_eq!(serde_json::from_str::<DeviceId>(&json).unwrap(), id);
    }
}
