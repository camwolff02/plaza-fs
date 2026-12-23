// SPDX-License-Identifier: AGPL-3.0-only
//! Domain-separated signatures over protobuf bodies.

use ed25519_dalek::{Signature, VerifyingKey};
use prost::Message;

use crate::error::{ProtoError, Result};
use crate::keys::SecretKey;
use crate::v1;

/// The domain separation context of a signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Context {
    /// A persona certifies a device.
    DeviceCert,
    /// A persona publishes its profile.
    PersonaProfile,
    /// A folder owner creates the folder.
    FolderGenesis,
    /// An author signs an access-list operation.
    AclOp,
    /// An invitation key binds a grant to a persona.
    InviteClaim,
    /// A lease holder hands the lease over.
    LeaseTransfer,
    /// A device announces its addresses.
    Announce,
    /// A release key signs a release manifest.
    Release,
}

impl Context {
    /// The context string that prefixes the signed bytes.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DeviceCert => "plaza/device-cert/v1",
            Self::PersonaProfile => "plaza/persona-profile/v1",
            Self::FolderGenesis => "plaza/folder-genesis/v1",
            Self::AclOp => "plaza/acl-op/v1",
            Self::InviteClaim => "plaza/invite-claim/v1",
            Self::LeaseTransfer => "plaza/lease-transfer/v1",
            Self::Announce => "plaza/announce/v1",
            Self::Release => "plaza/release/v1",
        }
    }
}

// REQ-SEC-002
/// The bytes that are signed: the context, a zero byte, then the body.
pub fn signing_input(ctx: Context, body: &[u8]) -> Vec<u8> {
    let c = ctx.as_str().as_bytes();
    let mut out = Vec::with_capacity(c.len().saturating_add(1).saturating_add(body.len()));
    out.extend_from_slice(c);
    out.push(0);
    out.extend_from_slice(body);
    out
}

pub(crate) fn verify_raw(ctx: Context, public: &[u8; 32], body: &[u8], sig: &[u8]) -> Result<()> {
    let vk = VerifyingKey::from_bytes(public).map_err(|_| ProtoError::BadSignature)?;
    let sig = <[u8; 64]>::try_from(sig).map_err(|_| ProtoError::BadSignature)?;
    vk.verify_strict(&signing_input(ctx, body), &Signature::from_bytes(&sig))
        .map_err(|_| ProtoError::BadSignature)
}

/// Signs `body` under `ctx`.
pub fn sign(ctx: Context, sk: &SecretKey, body: Vec<u8>) -> v1::Signed {
    let signature = sk.sign_bytes(&signing_input(ctx, &body)).to_vec();
    v1::Signed {
        body,
        signer: sk.public().to_vec(),
        signature,
    }
}

/// Verifies the envelope under `ctx` and returns the signer's public key.
pub fn verify(ctx: Context, signed: &v1::Signed) -> Result<[u8; 32]> {
    let signer =
        <[u8; 32]>::try_from(signed.signer.as_slice()).map_err(|_| ProtoError::BadSignature)?;
    verify_raw(ctx, &signer, &signed.body, &signed.signature)?;
    Ok(signer)
}

/// Encodes `msg` and signs it under `ctx`.
pub fn sign_message<M: Message>(ctx: Context, sk: &SecretKey, msg: &M) -> v1::Signed {
    sign(ctx, sk, msg.encode_to_vec())
}

/// Verifies the envelope, then decodes its body as `M`.
pub fn open<M: Message + Default>(ctx: Context, signed: &v1::Signed) -> Result<(M, [u8; 32])> {
    let signer = verify(ctx, signed)?;
    let msg = M::decode(signed.body.as_slice()).map_err(|e| ProtoError::Decode(e.to_string()))?;
    Ok((msg, signer))
}

/// The BLAKE3-256 hash of the encoded envelope.
pub fn envelope_id(signed: &v1::Signed) -> [u8; 32] {
    *blake3::hash(&signed.encode_to_vec()).as_bytes()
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
    fn sign_verify_round_trip() {
        let sk = SecretKey::from_seed([1; 32]);
        let s = sign(Context::AclOp, &sk, b"hello".to_vec());
        assert_eq!(verify(Context::AclOp, &s).unwrap(), sk.public());
    }

    // verifies REQ-SEC-002
    #[test]
    fn wrong_context_fails() {
        let sk = SecretKey::from_seed([1; 32]);
        let s = sign(Context::AclOp, &sk, b"hello".to_vec());
        assert!(matches!(
            verify(Context::Announce, &s),
            Err(ProtoError::BadSignature)
        ));
    }

    #[test]
    fn tamper_fails() {
        let sk = SecretKey::from_seed([1; 32]);
        let good = sign(Context::AclOp, &sk, b"hello".to_vec());
        for field in 0..3 {
            let mut s = good.clone();
            match field {
                0 => s.body[0] ^= 1,
                1 => s.signer[0] ^= 1,
                _ => s.signature[0] ^= 1,
            }
            assert!(
                matches!(verify(Context::AclOp, &s), Err(ProtoError::BadSignature)),
                "field {field}"
            );
        }
    }

    #[test]
    fn open_decodes_message() {
        let sk = SecretKey::from_seed([2; 32]);
        let m = v1::Close {
            reason: "bye".into(),
        };
        let s = sign_message(Context::Announce, &sk, &m);
        let (back, who): (v1::Close, _) = open(Context::Announce, &s).unwrap();
        assert_eq!(back, m);
        assert_eq!(who, sk.public());
        let garbage = sign(Context::Announce, &sk, vec![0xff, 0xff]);
        assert!(matches!(
            open::<v1::Close>(Context::Announce, &garbage),
            Err(ProtoError::Decode(_))
        ));
    }

    #[test]
    fn envelope_id_changes_with_content() {
        let sk = SecretKey::from_seed([3; 32]);
        let a = sign(Context::Release, &sk, vec![1]);
        let b = sign(Context::Release, &sk, vec![2]);
        assert_ne!(envelope_id(&a), envelope_id(&b));
        assert_eq!(
            envelope_id(&a),
            *blake3::hash(&a.encode_to_vec()).as_bytes()
        );
    }
}
