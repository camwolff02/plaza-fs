// SPDX-License-Identifier: AGPL-3.0-only
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::arithmetic_side_effects
)]

use std::time::{SystemTime, UNIX_EPOCH};

use plaza_discovery::{State, serve};
use plaza_proto::ids::DeviceId;
use plaza_proto::keys::SecretKey;
use plaza_proto::sign::{self, Context};
use plaza_proto::v1;
use prost::Message;
use reqwest::StatusCode;
use tokio::net::TcpListener;

const ADDR: &str = "192.0.2.7:4000";

async fn start() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(serve(listener, State::new()));
    url
}

fn announcement(device: &SecretKey) -> v1::Announcement {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    v1::Announcement {
        device: device.public().to_vec(),
        addresses: vec![ADDR.into()],
        instance_id: 1,
        timestamp: i64::try_from(now).unwrap(),
    }
}

async fn post(url: &str, signed: &v1::Signed) -> StatusCode {
    reqwest::Client::new()
        .post(format!("{url}/v1/announce"))
        .header("content-type", "application/octet-stream")
        .body(signed.encode_to_vec())
        .send()
        .await
        .unwrap()
        .status()
}

// verifies REQ-NET-004
#[tokio::test]
async fn announce_and_lookup_through_a_real_listener() {
    let url = start().await;
    let key = SecretKey::from_seed([1; 32]);
    let id = DeviceId::new(key.public());
    let missing = reqwest::get(format!("{url}/v1/lookup/{id}")).await.unwrap();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);

    let signed = sign::sign_message(Context::Announce, &key, &announcement(&key));
    assert!(post(&url, &signed).await.is_success());
    let found = reqwest::get(format!("{url}/v1/lookup/{id}")).await.unwrap();
    assert_eq!(found.status(), StatusCode::OK);
    let body: serde_json::Value = found.json().await.unwrap();
    assert_eq!(body["addresses"], serde_json::json!([ADDR]));
    assert_eq!(
        body["timestamp"],
        serde_json::json!(announcement(&key).timestamp)
    );
}

// verifies REQ-NET-004
#[tokio::test]
async fn bad_signature_and_wrong_device_are_rejected_over_http() {
    let url = start().await;
    let (victim, attacker) = (SecretKey::from_seed([1; 32]), SecretKey::from_seed([2; 32]));
    let mut tampered = sign::sign_message(Context::Announce, &victim, &announcement(&victim));
    let last = tampered.body.len() - 1;
    tampered.body[last] ^= 1;
    assert_eq!(post(&url, &tampered).await, StatusCode::BAD_REQUEST);
    let forged = sign::sign_message(Context::Announce, &attacker, &announcement(&victim));
    assert_eq!(post(&url, &forged).await, StatusCode::FORBIDDEN);
    let id = DeviceId::new(victim.public());
    assert_eq!(
        reqwest::get(format!("{url}/v1/lookup/{id}"))
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn healthz_answers() {
    let url = start().await;
    let response = reqwest::get(format!("{url}/healthz")).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}
