// SPDX-License-Identifier: AGPL-3.0-only
//! Client for a user-configured global discovery server.

use std::sync::OnceLock;
use std::time::Duration;

use plaza_proto::ids::DeviceId;
use plaza_proto::keys::SecretKey;
use prost::Message;
use reqwest::StatusCode;
use reqwest::header::CONTENT_TYPE;
use serde::Deserialize;

use super::signed_announcement;
use crate::error::{NetError, Result};

const HTTP_TIMEOUT: Duration = Duration::from_secs(10);

/// The JSON body of a successful lookup.
#[derive(Debug, Deserialize)]
struct LookupBody {
    addresses: Vec<String>,
}

fn process_instance_id() -> u64 {
    static ID: OnceLock<u64> = OnceLock::new();
    *ID.get_or_init(rand::random)
}

fn client(url: &str) -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(HTTP_TIMEOUT)
        .build()
        .map_err(|e| NetError::Discovery {
            url: url.to_string(),
            reason: e.to_string(),
        })
}

fn endpoint(server_url: &str, path: &str) -> String {
    format!("{}{path}", server_url.trim_end_matches('/'))
}

fn failure(url: &str, e: impl std::fmt::Display) -> NetError {
    NetError::Discovery {
        url: url.to_string(),
        reason: e.to_string(),
    }
}

/// Publishes `addresses` for the device of `secret` to the server at `server_url`.
///
/// Fails when the server is unreachable or does not answer with a success status.
// REQ-NET-004
pub async fn announce(server_url: &str, secret: &SecretKey, addresses: &[String]) -> Result<()> {
    let signed = signed_announcement(secret, addresses.to_vec(), process_instance_id());
    let response = client(server_url)?
        .post(endpoint(server_url, "/v1/announce"))
        .header(CONTENT_TYPE, "application/octet-stream")
        .body(signed.encode_to_vec())
        .send()
        .await
        .map_err(|e| failure(server_url, e))?;
    if response.status().is_success() {
        Ok(())
    } else {
        Err(failure(
            server_url,
            format!("announce answered {}", response.status()),
        ))
    }
}

/// Looks up the addresses of `device` at the server at `server_url`.
///
/// An unknown device gives an empty list. Fails when the server is unreachable or the answer is
/// not the expected JSON.
// REQ-NET-004
pub async fn lookup(server_url: &str, device: DeviceId) -> Result<Vec<String>> {
    let response = client(server_url)?
        .get(endpoint(server_url, &format!("/v1/lookup/{device}")))
        .send()
        .await
        .map_err(|e| failure(server_url, e))?;
    if response.status() == StatusCode::NOT_FOUND {
        return Ok(Vec::new());
    }
    if !response.status().is_success() {
        return Err(failure(
            server_url,
            format!("lookup answered {}", response.status()),
        ));
    }
    let body: LookupBody = response.json().await.map_err(|e| failure(server_url, e))?;
    Ok(body.addresses)
}
