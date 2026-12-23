// SPDX-License-Identifier: AGPL-3.0-only
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]
//! Checks that the code reproduces `spec/vectors/*.json`. Run with `PLAZA_WRITE_VECTORS=1`
//! to rewrite the files.

use data_encoding::HEXLOWER;
use plaza_proto::ids::{DeviceId, FolderId, PersonaId};
use plaza_proto::keys::SecretKey;
use plaza_proto::sign::{Context, envelope_id, sign};
use serde_json::{Value, json};

// verifies REQ-PRJ-001
const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/vectors");

fn seed(n: u8) -> [u8; 32] {
    let mut s = [0u8; 32];
    for (i, b) in s.iter_mut().enumerate() {
        *b = n.wrapping_add(u8::try_from(i).unwrap());
    }
    s
}

fn check(name: &str, value: &Value) {
    let path = format!("{DIR}/{name}");
    let text = format!("{}\n", serde_json::to_string_pretty(value).unwrap());
    if std::env::var_os("PLAZA_WRITE_VECTORS").is_some() {
        std::fs::create_dir_all(DIR).unwrap();
        std::fs::write(&path, &text).unwrap();
    }
    let on_disk = std::fs::read_to_string(&path).unwrap();
    assert_eq!(on_disk, text, "{name} differs from the code");
}

fn ids_vectors() -> Value {
    let mut entries = Vec::new();
    for n in [0u8, 1, 100] {
        let sk = SecretKey::from_seed(seed(n));
        let public = sk.public();
        entries.push(json!({
            "seed_hex": HEXLOWER.encode(&sk.seed()),
            "public_hex": HEXLOWER.encode(&public),
            "device_id": DeviceId::new(public).to_string(),
            "persona_id": PersonaId::new(public).to_string(),
            "folder_id": FolderId::new(public).to_string(),
        }));
    }
    json!({
        "description": "Display forms of a 32-byte value: luhn32 grouped (device, persona) and lowercase base32 (folder, op).",
        "cases": entries,
    })
}

fn signature_vectors() -> Value {
    let contexts = [
        Context::DeviceCert,
        Context::PersonaProfile,
        Context::FolderGenesis,
        Context::AclOp,
        Context::InviteClaim,
        Context::LeaseTransfer,
        Context::Announce,
        Context::Release,
    ];
    let mut cases = Vec::new();
    for (i, ctx) in contexts.into_iter().enumerate() {
        let n = u8::try_from(i).unwrap();
        let sk = SecretKey::from_seed(seed(n));
        let body = format!("plaza test body {n}").into_bytes();
        let signed = sign(ctx, &sk, body.clone());
        cases.push(json!({
            "seed_hex": HEXLOWER.encode(&sk.seed()),
            "context": ctx.as_str(),
            "body_hex": HEXLOWER.encode(&body),
            "signer_hex": HEXLOWER.encode(&sk.public()),
            "signature_hex": HEXLOWER.encode(&signed.signature),
            "envelope_id_hex": HEXLOWER.encode(&envelope_id(&signed)),
        }));
    }
    json!({
        "description": "Signature input is context UTF-8 || 0x00 || body. envelope_id is BLAKE3-256 of the protobuf-encoded Signed{body, signer, signature}.",
        "cases": cases,
    })
}

#[test]
fn ids_match_vectors() {
    check("ids.json", &ids_vectors());
}

#[test]
fn signatures_match_vectors() {
    check("signatures.json", &signature_vectors());
}

#[test]
fn ids_vectors_parse_back() {
    let v: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{DIR}/ids.json")).unwrap()).unwrap();
    for c in v["cases"].as_array().unwrap() {
        let public = HEXLOWER
            .decode(c["public_hex"].as_str().unwrap().as_bytes())
            .unwrap();
        let d: DeviceId = c["device_id"].as_str().unwrap().parse().unwrap();
        assert_eq!(d.as_bytes().as_slice(), public.as_slice());
    }
}
