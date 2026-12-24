// SPDX-License-Identifier: AGPL-3.0-only
//! Device certificates, folder genesis and access-list operations.

use plaza_core::acl::{Op, OpBody};
use plaza_core::role::Role;

use crate::convert::role_to_core;
use crate::error::{ProtoError, Result};
use crate::ids::{FolderId, OpId, PersonaId, bytes32};
use crate::keys::SecretKey;
use crate::sign::{self, Context, envelope_id};
use crate::v1;

/// Issues a certificate in which `persona` vouches for `device`. `expires_at` 0 means never.
pub fn issue_device_cert(
    persona: &SecretKey,
    device: [u8; 32],
    name: &str,
    now: i64,
    expires_at: i64,
) -> v1::Signed {
    let cert = v1::DeviceCertificate {
        persona: persona.public().to_vec(),
        device: device.to_vec(),
        device_name: name.to_string(),
        issued_at: now,
        expires_at,
    };
    sign::sign_message(Context::DeviceCert, persona, &cert)
}

/// Verifies a device certificate at time `now`: signed by its own persona and not expired.
pub fn verify_device_cert(signed: &v1::Signed, now: i64) -> Result<v1::DeviceCertificate> {
    let (cert, signer): (v1::DeviceCertificate, _) = sign::open(Context::DeviceCert, signed)?;
    if bytes32(&cert.persona)? != signer {
        return Err(ProtoError::WrongSigner);
    }
    bytes32(&cert.device)?;
    if cert.expires_at != 0 && now >= cert.expires_at {
        return Err(ProtoError::Expired);
    }
    Ok(cert)
}

/// Creates a folder genesis with a random nonce and returns it with its id.
pub fn create_folder(
    owner: &SecretKey,
    label: &str,
    now: i64,
    write_mode: v1::WriteMode,
) -> (v1::Signed, FolderId) {
    let mut nonce = [0u8; 16];
    rand::fill(&mut nonce);
    let genesis = v1::FolderGenesis {
        owner: owner.public().to_vec(),
        label: label.to_string(),
        created_at: now,
        nonce: nonce.to_vec(),
        write_mode: i32::from(write_mode),
    };
    let signed = sign::sign_message(Context::FolderGenesis, owner, &genesis);
    let id = FolderId::new(envelope_id(&signed));
    (signed, id)
}

/// Verifies a genesis envelope, checks the owner signed it, and returns it with the folder id.
pub fn verify_genesis(signed: &v1::Signed) -> Result<(v1::FolderGenesis, FolderId)> {
    let (genesis, signer): (v1::FolderGenesis, _) = sign::open(Context::FolderGenesis, signed)?;
    if bytes32(&genesis.owner)? != signer {
        return Err(ProtoError::WrongSigner);
    }
    Ok((genesis, FolderId::new(envelope_id(signed))))
}

/// Signs an access-list operation and returns it with its id.
pub fn make_acl_op(
    author: &SecretKey,
    folder: FolderId,
    parents: &[OpId],
    now: i64,
    op: v1::acl_op::Op,
) -> (v1::Signed, OpId) {
    let msg = v1::AclOp {
        folder: folder.as_bytes().to_vec(),
        parents: parents.iter().map(|p| p.as_bytes().to_vec()).collect(),
        author: author.public().to_vec(),
        timestamp: now,
        op: Some(op),
    };
    let signed = sign::sign_message(Context::AclOp, author, &msg);
    let id = OpId::new(envelope_id(&signed));
    (signed, id)
}

fn claim_input(grant_op: &OpId, persona: &PersonaId) -> Vec<u8> {
    let mut input = grant_op.as_bytes().to_vec();
    input.extend_from_slice(persona.as_bytes());
    input
}

/// The invite key's signature that binds `grant_op` to `persona`.
pub fn claim_signature(invite_secret: &SecretKey, grant_op: OpId, persona: PersonaId) -> Vec<u8> {
    let input = claim_input(&grant_op, &persona);
    invite_secret
        .sign_bytes(&sign::signing_input(Context::InviteClaim, &input))
        .to_vec()
}

fn decode_grant(g: &v1::Grant) -> Result<OpBody> {
    let kind = g
        .subject
        .as_ref()
        .and_then(|s| s.kind.as_ref())
        .ok_or_else(|| ProtoError::Decode("grant without subject".into()))?;
    let (subject, invite) = match kind {
        v1::subject::Kind::Persona(b) => (b, false),
        v1::subject::Kind::InviteKey(b) => (b, true),
    };
    let role = match role_to_core(g.role).ok_or(ProtoError::InvalidRole)? {
        r @ (Role::Viewer | Role::Editor | Role::Manager) => r,
        Role::None | Role::Owner => return Err(ProtoError::InvalidRole),
    };
    Ok(OpBody::Grant {
        subject: PersonaId::from_bytes(subject)?.to_key(),
        invite,
        role,
        prefix: g.path_prefix.clone().into_bytes(),
        expires_at: g.expires_at,
    })
}

/// Verifies and decodes an access-list operation for `expected_folder`.
///
/// `invite_key_of` returns the invitation public key of a grant op, so that a claim's
/// signature can be checked.
pub fn decode_acl_op(
    signed: &v1::Signed,
    expected_folder: FolderId,
    invite_key_of: &dyn Fn(&OpId) -> Option<[u8; 32]>,
) -> Result<(OpId, Vec<OpId>, Op)> {
    let (msg, signer): (v1::AclOp, _) = sign::open(Context::AclOp, signed)?;
    let author = PersonaId::from_bytes(&msg.author)?;
    if *author.as_bytes() != signer {
        return Err(ProtoError::WrongSigner);
    }
    if FolderId::from_bytes(&msg.folder)? != expected_folder {
        return Err(ProtoError::FolderMismatch);
    }
    let parents = msg
        .parents
        .iter()
        .map(|p| OpId::from_bytes(p))
        .collect::<Result<Vec<_>>>()?;
    let body = match msg
        .op
        .as_ref()
        .ok_or_else(|| ProtoError::Decode("missing op".into()))?
    {
        v1::acl_op::Op::Grant(g) => decode_grant(g)?,
        v1::acl_op::Op::Revoke(r) => OpBody::Revoke {
            target: OpId::from_bytes(&r.grant_op)?.to_key(),
        },
        v1::acl_op::Op::Claim(c) => {
            let target = OpId::from_bytes(&c.grant_op)?;
            let persona = PersonaId::from_bytes(&c.persona)?;
            let invite_key = invite_key_of(&target).ok_or(ProtoError::UnknownGrant)?;
            sign::verify_raw(
                Context::InviteClaim,
                &invite_key,
                &claim_input(&target, &persona),
                &c.invite_signature,
            )?;
            OpBody::Claim {
                target: target.to_key(),
                persona: persona.to_key(),
            }
        }
    };
    let id = OpId::new(envelope_id(signed));
    Ok((
        id,
        parents,
        Op {
            id: id.to_key(),
            author: author.to_key(),
            body,
        },
    ))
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

    fn grant(subject: v1::subject::Kind, role: v1::Role) -> v1::acl_op::Op {
        v1::acl_op::Op::Grant(v1::Grant {
            subject: Some(v1::Subject {
                kind: Some(subject),
            }),
            role: i32::from(role),
            path_prefix: "docs".into(),
            expires_at: 55,
        })
    }

    fn no_resolver(_: &OpId) -> Option<[u8; 32]> {
        None
    }

    #[test]
    fn device_cert_round_trip_and_expiry() {
        let persona = SecretKey::from_seed([1; 32]);
        let dev = SecretKey::from_seed([2; 32]).public();
        let s = issue_device_cert(&persona, dev, "laptop", 100, 200);
        let cert = verify_device_cert(&s, 150).unwrap();
        assert_eq!(cert.device, dev.to_vec());
        assert_eq!(cert.device_name, "laptop");
        assert!(matches!(
            verify_device_cert(&s, 200),
            Err(ProtoError::Expired)
        ));
        let never = issue_device_cert(&persona, dev, "laptop", 100, 0);
        verify_device_cert(&never, i64::MAX).unwrap();
    }

    #[test]
    fn device_cert_wrong_signer_and_tamper() {
        let persona = SecretKey::from_seed([1; 32]);
        let other = SecretKey::from_seed([3; 32]);
        let cert = v1::DeviceCertificate {
            persona: persona.public().to_vec(),
            device: vec![0; 32],
            ..Default::default()
        };
        let forged = sign::sign_message(Context::DeviceCert, &other, &cert);
        assert!(matches!(
            verify_device_cert(&forged, 0),
            Err(ProtoError::WrongSigner)
        ));
        let mut s = issue_device_cert(&persona, [5; 32], "d", 1, 0);
        s.body[3] ^= 1;
        assert!(matches!(
            verify_device_cert(&s, 0),
            Err(ProtoError::BadSignature)
        ));
    }

    #[test]
    fn genesis_round_trip() {
        let owner = SecretKey::from_seed([4; 32]);
        let (s, id) = create_folder(&owner, "Photos", 10, v1::WriteMode::Leased);
        let (g, id2) = verify_genesis(&s).unwrap();
        assert_eq!(id, id2);
        assert_eq!(g.label, "Photos");
        assert_eq!(g.write_mode, i32::from(v1::WriteMode::Leased));
        assert_eq!(g.nonce.len(), 16);
        let (_, other) = create_folder(&owner, "Photos", 10, v1::WriteMode::Leased);
        assert_ne!(id, other);
        let forged = sign::sign_message(Context::FolderGenesis, &SecretKey::from_seed([5; 32]), &g);
        assert!(matches!(
            verify_genesis(&forged),
            Err(ProtoError::WrongSigner)
        ));
    }

    #[test]
    fn grant_revoke_round_trip() {
        let owner = SecretKey::from_seed([4; 32]);
        let (_, folder) = create_folder(&owner, "F", 1, v1::WriteMode::Open);
        let who = SecretKey::from_seed([6; 32]).public();
        let (s, id) = make_acl_op(
            &owner,
            folder,
            &[OpId::new([9; 32])],
            5,
            grant(v1::subject::Kind::Persona(who.to_vec()), v1::Role::Editor),
        );
        let (got_id, parents, op) = decode_acl_op(&s, folder, &no_resolver).unwrap();
        assert_eq!(got_id, id);
        assert_eq!(parents, vec![OpId::new([9; 32])]);
        assert_eq!(op.id, id.to_key());
        assert_eq!(op.author, PersonaId::new(owner.public()).to_key());
        match op.body {
            OpBody::Grant {
                subject,
                invite,
                role,
                prefix,
                expires_at,
            } => {
                assert_eq!(subject, PersonaId::new(who).to_key());
                assert!(!invite);
                assert_eq!(role, Role::Editor);
                assert_eq!(prefix, b"docs".to_vec());
                assert_eq!(expires_at, 55);
            }
            other => panic!("unexpected {other:?}"),
        }
        let (r, _) = make_acl_op(
            &owner,
            folder,
            &[],
            6,
            v1::acl_op::Op::Revoke(v1::Revoke {
                grant_op: id.as_bytes().to_vec(),
            }),
        );
        let (_, _, op) = decode_acl_op(&r, folder, &no_resolver).unwrap();
        assert!(matches!(op.body, OpBody::Revoke { target } if target == id.to_key()));
    }

    #[test]
    fn invite_grant_flag_and_bad_roles() {
        let owner = SecretKey::from_seed([4; 32]);
        let (_, folder) = create_folder(&owner, "F", 1, v1::WriteMode::Open);
        let key = vec![8; 32];
        let (s, _) = make_acl_op(
            &owner,
            folder,
            &[],
            1,
            grant(v1::subject::Kind::InviteKey(key), v1::Role::Viewer),
        );
        let (_, _, op) = decode_acl_op(&s, folder, &no_resolver).unwrap();
        assert!(matches!(op.body, OpBody::Grant { invite: true, .. }));
        for role in [v1::Role::None, v1::Role::Owner] {
            let (s, _) = make_acl_op(
                &owner,
                folder,
                &[],
                1,
                grant(v1::subject::Kind::Persona(vec![1; 32]), role),
            );
            assert!(matches!(
                decode_acl_op(&s, folder, &no_resolver),
                Err(ProtoError::InvalidRole)
            ));
        }
    }

    #[test]
    fn wrong_folder_and_tamper_rejected() {
        let owner = SecretKey::from_seed([4; 32]);
        let (_, folder) = create_folder(&owner, "F", 1, v1::WriteMode::Open);
        let (s, _) = make_acl_op(
            &owner,
            folder,
            &[],
            1,
            grant(v1::subject::Kind::Persona(vec![1; 32]), v1::Role::Viewer),
        );
        assert!(matches!(
            decode_acl_op(&s, FolderId::new([0; 32]), &no_resolver),
            Err(ProtoError::FolderMismatch)
        ));
        let mut t = s.clone();
        t.body[5] ^= 1;
        assert!(matches!(
            decode_acl_op(&t, folder, &no_resolver),
            Err(ProtoError::BadSignature)
        ));
        let other = SecretKey::from_seed([7; 32]);
        let msg: v1::AclOp = sign::open(Context::AclOp, &s).unwrap().0;
        let forged = sign::sign_message(Context::AclOp, &other, &msg);
        assert!(matches!(
            decode_acl_op(&forged, folder, &no_resolver),
            Err(ProtoError::WrongSigner)
        ));
    }

    #[test]
    fn claim_verified_against_invite_key() {
        let owner = SecretKey::from_seed([4; 32]);
        let (_, folder) = create_folder(&owner, "F", 1, v1::WriteMode::Open);
        let invite = SecretKey::from_seed([10; 32]);
        let guest = SecretKey::from_seed([11; 32]);
        let grant_op = OpId::new([12; 32]);
        let persona = PersonaId::new(guest.public());
        let claim = |sig: Vec<u8>| {
            make_acl_op(
                &guest,
                folder,
                &[grant_op],
                2,
                v1::acl_op::Op::Claim(v1::Claim {
                    grant_op: grant_op.as_bytes().to_vec(),
                    persona: persona.as_bytes().to_vec(),
                    invite_signature: sig,
                }),
            )
            .0
        };
        let pk = invite.public();
        let resolver = move |_: &OpId| Some(pk);
        let good = claim(claim_signature(&invite, grant_op, persona));
        let (_, _, op) = decode_acl_op(&good, folder, &resolver).unwrap();
        assert!(matches!(op.body, OpBody::Claim { target, persona: p }
            if target == grant_op.to_key() && p == persona.to_key()));
        let mut bad_sig = claim_signature(&invite, grant_op, persona);
        bad_sig[0] ^= 1;
        let bad = claim(bad_sig);
        assert!(matches!(
            decode_acl_op(&bad, folder, &resolver),
            Err(ProtoError::BadSignature)
        ));
        assert!(matches!(
            decode_acl_op(&good, folder, &no_resolver),
            Err(ProtoError::UnknownGrant)
        ));
        let thief = claim(claim_signature(&invite, grant_op, PersonaId::new([1; 32])));
        assert!(matches!(
            decode_acl_op(&thief, folder, &resolver),
            Err(ProtoError::BadSignature)
        ));
    }
}
