// SPDX-License-Identifier: AGPL-3.0-only
//! Global discovery server: stores signed address announcements and answers lookups.
//!
//! The server speaks plain HTTP. Run it behind a reverse proxy that terminates TLS.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State as AxumState};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Json, Response};
use axum::routing::{get, post};
use plaza_proto::ids::DeviceId;
use plaza_proto::sign::{self, Context};
use plaza_proto::v1;
use prost::Message;
use serde::Serialize;
use thiserror::Error;
use tokio::net::TcpListener;

/// How long an announcement stays answerable.
pub const ENTRY_TTL: Duration = Duration::from_secs(60 * 60);
/// The most devices the server stores.
pub const MAX_ENTRIES: usize = 100_000;
/// How far in the future an announcement timestamp may lie, in seconds.
pub const MAX_FUTURE_SECS: i64 = 10 * 60;

const MAX_BODY: usize = 16 * 1024;
const MAX_ADDRESSES: usize = 32;
const MAX_ADDRESS_LEN: usize = 256;

/// Why serving failed.
#[derive(Debug, Error)]
pub enum ServeError {
    /// The listen address could not be bound.
    #[error("cannot bind {addr}: {source}")]
    Bind {
        /// The requested address.
        addr: String,
        /// The socket error.
        #[source]
        source: std::io::Error,
    },
    /// The server loop failed.
    #[error("server failed: {0}")]
    Serve(#[from] std::io::Error),
}

struct Entry {
    addresses: Vec<String>,
    timestamp: i64,
    stored: Instant,
}

struct Inner {
    entries: Mutex<HashMap<DeviceId, Entry>>,
    max_entries: usize,
    ttl: Duration,
}

/// The shared store of announcements. Cloning shares it.
#[derive(Clone)]
pub struct State {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("State")
            .field("max_entries", &self.inner.max_entries)
            .finish_non_exhaustive()
    }
}

impl Default for State {
    fn default() -> Self {
        Self::with_limits(MAX_ENTRIES, ENTRY_TTL)
    }
}

impl State {
    /// A store with the standard limits.
    pub fn new() -> Self {
        Self::default()
    }

    /// A store holding at most `max_entries` devices, each for `ttl`.
    pub fn with_limits(max_entries: usize, ttl: Duration) -> Self {
        Self {
            inner: Arc::new(Inner {
                entries: Mutex::new(HashMap::new()),
                max_entries,
                ttl,
            }),
        }
    }

    fn entries(&self) -> MutexGuard<'_, HashMap<DeviceId, Entry>> {
        self.inner
            .entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Serialize)]
struct LookupBody {
    addresses: Vec<String>,
    timestamp: i64,
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// The HTTP routes over `state`.
pub fn router(state: State) -> Router {
    Router::new()
        .route("/v1/announce", post(announce))
        .route("/v1/lookup/{id}", get(lookup))
        .route("/healthz", get(healthz))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(state)
}

/// Serves `state` on `listener` until the listener fails.
///
/// Fails when the server loop reports an I/O error.
pub async fn serve(listener: TcpListener, state: State) -> Result<(), ServeError> {
    axum::serve(listener, router(state)).await?;
    Ok(())
}

async fn healthz() -> &'static str {
    "ok"
}

// REQ-NET-004
async fn announce(AxumState(state): AxumState<State>, body: Bytes) -> Response {
    let Ok(signed) = v1::Signed::decode(body.as_ref()) else {
        return (StatusCode::BAD_REQUEST, "undecodable envelope").into_response();
    };
    let Ok((announcement, signer)) = sign::open::<v1::Announcement>(Context::Announce, &signed)
    else {
        return (StatusCode::BAD_REQUEST, "bad signature").into_response();
    };
    if announcement.device != signer {
        return (StatusCode::FORBIDDEN, "signer is not the announced device").into_response();
    }
    if announcement.timestamp > unix_now().saturating_add(MAX_FUTURE_SECS) {
        return (StatusCode::BAD_REQUEST, "timestamp too far in the future").into_response();
    }
    if announcement.addresses.len() > MAX_ADDRESSES
        || announcement
            .addresses
            .iter()
            .any(|a| a.len() > MAX_ADDRESS_LEN)
    {
        return (StatusCode::BAD_REQUEST, "too many or too long addresses").into_response();
    }
    let device = DeviceId::new(signer);
    let ttl = state.inner.ttl;
    let mut entries = state.entries();
    if entries.len() >= state.inner.max_entries && !entries.contains_key(&device) {
        entries.retain(|_, e| e.stored.elapsed() < ttl);
        if entries.len() >= state.inner.max_entries {
            return (StatusCode::SERVICE_UNAVAILABLE, "store full").into_response();
        }
    }
    let newer = entries
        .get(&device)
        .is_none_or(|old| old.timestamp <= announcement.timestamp);
    if newer {
        entries.insert(
            device,
            Entry {
                addresses: announcement.addresses,
                timestamp: announcement.timestamp,
                stored: Instant::now(),
            },
        );
    }
    StatusCode::NO_CONTENT.into_response()
}

// REQ-NET-004
async fn lookup(AxumState(state): AxumState<State>, Path(id): Path<String>) -> Response {
    let Ok(device) = id.parse::<DeviceId>() else {
        return (StatusCode::BAD_REQUEST, "bad device id").into_response();
    };
    let ttl = state.inner.ttl;
    let found = state
        .entries()
        .get(&device)
        .filter(|e| e.stored.elapsed() < ttl)
        .map(|e| LookupBody {
            addresses: e.addresses.clone(),
            timestamp: e.timestamp,
        });
    match found {
        Some(body) => Json(body).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::indexing_slicing,
        clippy::panic,
        clippy::arithmetic_side_effects
    )]
    use super::*;
    use plaza_proto::keys::SecretKey;

    const ADDR: &str = "192.0.2.7:4000";

    fn announcement(device: &SecretKey, timestamp: i64) -> v1::Announcement {
        v1::Announcement {
            device: device.public().to_vec(),
            addresses: vec![ADDR.into()],
            instance_id: 1,
            timestamp,
        }
    }

    async fn post(state: &State, signed: &v1::Signed) -> StatusCode {
        announce(
            AxumState(state.clone()),
            Bytes::from(signed.encode_to_vec()),
        )
        .await
        .status()
    }

    async fn get(state: &State, key: &SecretKey) -> StatusCode {
        let id = DeviceId::new(key.public()).to_string();
        lookup(AxumState(state.clone()), Path(id)).await.status()
    }

    // verifies REQ-NET-004
    #[tokio::test]
    async fn announce_then_lookup() {
        let (state, key) = (State::new(), SecretKey::from_seed([1; 32]));
        assert_eq!(get(&state, &key).await, StatusCode::NOT_FOUND);
        let signed = sign::sign_message(Context::Announce, &key, &announcement(&key, unix_now()));
        assert_eq!(post(&state, &signed).await, StatusCode::NO_CONTENT);
        assert_eq!(get(&state, &key).await, StatusCode::OK);
        let stored = state
            .entries()
            .get(&DeviceId::new(key.public()))
            .map(|e| e.addresses.clone());
        assert_eq!(stored, Some(vec![ADDR.to_string()]));
    }

    // verifies REQ-NET-004
    #[tokio::test]
    async fn bad_signature_and_wrong_device_are_rejected() {
        let (state, victim, attacker) = (
            State::new(),
            SecretKey::from_seed([1; 32]),
            SecretKey::from_seed([2; 32]),
        );
        let mut tampered = sign::sign_message(
            Context::Announce,
            &victim,
            &announcement(&victim, unix_now()),
        );
        let last = tampered.body.len() - 1;
        tampered.body[last] ^= 1;
        assert_eq!(post(&state, &tampered).await, StatusCode::BAD_REQUEST);
        let forged = sign::sign_message(
            Context::Announce,
            &attacker,
            &announcement(&victim, unix_now()),
        );
        assert_eq!(post(&state, &forged).await, StatusCode::FORBIDDEN);
        let wrong_context =
            sign::sign_message(Context::AclOp, &victim, &announcement(&victim, unix_now()));
        assert_eq!(post(&state, &wrong_context).await, StatusCode::BAD_REQUEST);
        let garbage = announce(
            AxumState(state.clone()),
            Bytes::from_static(&[0xff, 0xff, 0xff]),
        )
        .await
        .status();
        assert_eq!(garbage, StatusCode::BAD_REQUEST);
        assert_eq!(get(&state, &victim).await, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn future_timestamps_and_oversized_lists_are_rejected() {
        let (state, key) = (State::new(), SecretKey::from_seed([1; 32]));
        let future = announcement(&key, unix_now() + MAX_FUTURE_SECS + 60);
        assert_eq!(
            post(
                &state,
                &sign::sign_message(Context::Announce, &key, &future)
            )
            .await,
            StatusCode::BAD_REQUEST
        );
        let near = announcement(&key, unix_now() + MAX_FUTURE_SECS - 60);
        assert_eq!(
            post(&state, &sign::sign_message(Context::Announce, &key, &near)).await,
            StatusCode::NO_CONTENT
        );
        let mut long = announcement(&key, unix_now());
        long.addresses = vec!["x".into(); MAX_ADDRESSES + 1];
        assert_eq!(
            post(&state, &sign::sign_message(Context::Announce, &key, &long)).await,
            StatusCode::BAD_REQUEST
        );
    }

    #[tokio::test]
    async fn older_announcement_does_not_replace_newer() {
        let (state, key) = (State::new(), SecretKey::from_seed([1; 32]));
        let now = unix_now();
        let mut newer = announcement(&key, now);
        newer.addresses = vec!["198.51.100.1:1".into()];
        post(&state, &sign::sign_message(Context::Announce, &key, &newer)).await;
        post(
            &state,
            &sign::sign_message(Context::Announce, &key, &announcement(&key, now - 5)),
        )
        .await;
        let stored = state
            .entries()
            .get(&DeviceId::new(key.public()))
            .map(|e| e.addresses.clone());
        assert_eq!(stored, Some(vec!["198.51.100.1:1".to_string()]));
    }

    #[tokio::test]
    async fn capacity_and_expiry() {
        let state = State::with_limits(1, Duration::from_millis(20));
        let (a, b) = (SecretKey::from_seed([1; 32]), SecretKey::from_seed([2; 32]));
        let first = sign::sign_message(Context::Announce, &a, &announcement(&a, unix_now()));
        let second = sign::sign_message(Context::Announce, &b, &announcement(&b, unix_now()));
        assert_eq!(post(&state, &first).await, StatusCode::NO_CONTENT);
        let deadline = Instant::now() + Duration::from_secs(10);
        while get(&state, &a).await != StatusCode::NOT_FOUND {
            assert!(Instant::now() < deadline, "entry never expired");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(post(&state, &second).await, StatusCode::NO_CONTENT);
        assert_eq!(get(&state, &b).await, StatusCode::OK);
    }

    #[tokio::test]
    async fn full_store_refuses_new_devices() {
        let state = State::with_limits(1, ENTRY_TTL);
        let (a, b) = (SecretKey::from_seed([1; 32]), SecretKey::from_seed([2; 32]));
        assert_eq!(
            post(
                &state,
                &sign::sign_message(Context::Announce, &a, &announcement(&a, unix_now()))
            )
            .await,
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            post(
                &state,
                &sign::sign_message(Context::Announce, &b, &announcement(&b, unix_now()))
            )
            .await,
            StatusCode::SERVICE_UNAVAILABLE
        );
        assert_eq!(
            post(
                &state,
                &sign::sign_message(Context::Announce, &a, &announcement(&a, unix_now()))
            )
            .await,
            StatusCode::NO_CONTENT
        );
    }

    #[tokio::test]
    async fn bad_id_is_a_client_error() {
        let response = lookup(AxumState(State::new()), Path("not-an-id".into())).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
}
