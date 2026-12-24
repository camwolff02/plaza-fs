// SPDX-License-Identifier: AGPL-3.0-only
//! Global discovery server: stores signed address announcements and answers lookups.
//!
//! The server speaks plain HTTP. Run it behind a reverse proxy that terminates TLS.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use axum::body::Bytes;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, State as AxumState};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Json, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use hyper_util::rt::{TokioExecutor, TokioIo, TokioTimer};
use hyper_util::server::conn::auto::Builder;
use hyper_util::service::TowerToHyperService;
use plaza_proto::ids::DeviceId;
use plaza_proto::sign::{self, Context};
use plaza_proto::v1;
use prost::Message;
use serde::Serialize;
use thiserror::Error;
use tokio::net::TcpListener;
use tokio::sync::Semaphore;

/// How long an announcement stays answerable.
pub const ENTRY_TTL: Duration = Duration::from_secs(60 * 60);
/// The most devices the server stores.
pub const MAX_ENTRIES: usize = 100_000;
/// How far in the future an announcement timestamp may lie, in seconds.
pub const MAX_FUTURE_SECS: i64 = 10 * 60;

/// The most announcements one client address may make in [`RATE_WINDOW`].
pub const RATE_LIMIT: u32 = 20;
/// The window of [`RATE_LIMIT`].
pub const RATE_WINDOW: Duration = Duration::from_secs(60);

const MAX_BODY: usize = 16 * 1024;
const MAX_ADDRESSES: usize = 32;
const MAX_ADDRESS_LEN: usize = 256;
const MAX_CONNECTIONS: usize = 1024;
const HEADER_TIMEOUT: Duration = Duration::from_secs(10);
const ACCEPT_BACKOFF: Duration = Duration::from_millis(100);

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

struct Window {
    start: Instant,
    count: u32,
}

struct Inner {
    entries: Mutex<HashMap<DeviceId, Entry>>,
    clients: Mutex<HashMap<IpAddr, Window>>,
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
                clients: Mutex::new(HashMap::new()),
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

    fn admit(&self, client: IpAddr) -> bool {
        let key = rate_key(client);
        let mut clients = self
            .inner
            .clients
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if clients.len() >= self.inner.max_entries && !clients.contains_key(&key) {
            clients.retain(|_, w| w.start.elapsed() < RATE_WINDOW);
            if clients.len() >= self.inner.max_entries {
                return false;
            }
        }
        let window = clients.entry(key).or_insert(Window {
            start: Instant::now(),
            count: 0,
        });
        if window.start.elapsed() >= RATE_WINDOW {
            *window = Window {
                start: Instant::now(),
                count: 0,
            };
        }
        window.count = window.count.saturating_add(1);
        window.count <= RATE_LIMIT
    }
}

fn rate_key(client: IpAddr) -> IpAddr {
    match client {
        IpAddr::V4(_) => client,
        IpAddr::V6(v6) => {
            let [a, b, c, d, ..] = v6.segments();
            IpAddr::V6(Ipv6Addr::new(a, b, c, d, 0, 0, 0, 0))
        }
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

/// Serves `state` on `listener`.
///
/// At most 1024 connections are served at once, and a client has 10 s to send a request
/// head. Fails only when the connection limit can no longer be taken.
pub async fn serve(listener: TcpListener, state: State) -> Result<(), ServeError> {
    let app = router(state);
    let slots = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    loop {
        let slot = Arc::clone(&slots)
            .acquire_owned()
            .await
            .map_err(std::io::Error::other)?;
        let (stream, remote) = match listener.accept().await {
            Ok(accepted) => accepted,
            Err(e) => {
                tracing::warn!(error = %e, "accept failed");
                tokio::time::sleep(ACCEPT_BACKOFF).await;
                continue;
            }
        };
        let service = TowerToHyperService::new(app.clone().layer(Extension(ConnectInfo(remote))));
        tokio::spawn(async move {
            let mut builder = Builder::new(TokioExecutor::new()).http1_only();
            builder
                .http1()
                .timer(TokioTimer::new())
                .header_read_timeout(HEADER_TIMEOUT);
            if let Err(e) = builder
                .serve_connection(TokioIo::new(stream), service)
                .await
            {
                tracing::debug!(error = %e, "connection ended with an error");
            }
            drop(slot);
        });
    }
}

async fn healthz() -> &'static str {
    "ok"
}

// REQ-NET-004
async fn announce(
    AxumState(state): AxumState<State>,
    ConnectInfo(client): ConnectInfo<SocketAddr>,
    body: Bytes,
) -> Response {
    if !state.admit(client.ip()) {
        return (StatusCode::TOO_MANY_REQUESTS, "rate limited").into_response();
    }
    let Ok(signed) = v1::Signed::decode(body.as_ref()) else {
        return (StatusCode::BAD_REQUEST, "undecodable envelope").into_response();
    };
    let Ok((announcement, signer)) = sign::open::<v1::Announcement>(Context::Announce, &signed)
    else {
        return (StatusCode::FORBIDDEN, "bad signature").into_response();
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
            let oldest = entries
                .iter()
                .min_by_key(|(_, e)| e.stored)
                .map(|(d, _)| *d);
            if let Some(d) = oldest {
                entries.remove(&d);
            }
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

    const CLIENT: ([u8; 4], u16) = ([192, 0, 2, 9], 5000);

    async fn post(state: &State, signed: &v1::Signed) -> StatusCode {
        post_from(state, signed, SocketAddr::from(CLIENT)).await
    }

    async fn post_from(state: &State, signed: &v1::Signed, client: SocketAddr) -> StatusCode {
        announce(
            AxumState(state.clone()),
            ConnectInfo(client),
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
        assert_eq!(post(&state, &tampered).await, StatusCode::FORBIDDEN);
        let forged = sign::sign_message(
            Context::Announce,
            &attacker,
            &announcement(&victim, unix_now()),
        );
        assert_eq!(post(&state, &forged).await, StatusCode::FORBIDDEN);
        let wrong_context =
            sign::sign_message(Context::AclOp, &victim, &announcement(&victim, unix_now()));
        assert_eq!(post(&state, &wrong_context).await, StatusCode::FORBIDDEN);
        let garbage = announce(
            AxumState(state.clone()),
            ConnectInfo(SocketAddr::from(CLIENT)),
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

    // verifies REQ-NET-004
    #[tokio::test]
    async fn full_store_evicts_the_oldest_entry() {
        let state = State::with_limits(2, ENTRY_TTL);
        let keys: Vec<SecretKey> = (1..=3).map(|i| SecretKey::from_seed([i; 32])).collect();
        for k in &keys {
            let signed = sign::sign_message(Context::Announce, k, &announcement(k, unix_now()));
            assert_eq!(post(&state, &signed).await, StatusCode::NO_CONTENT);
        }
        assert_eq!(get(&state, &keys[0]).await, StatusCode::NOT_FOUND);
        assert_eq!(get(&state, &keys[1]).await, StatusCode::OK);
        assert_eq!(get(&state, &keys[2]).await, StatusCode::OK);
    }

    // verifies REQ-NET-004
    #[tokio::test]
    async fn one_client_is_rate_limited_and_others_are_not() {
        let state = State::new();
        let key = SecretKey::from_seed([1; 32]);
        let signed = sign::sign_message(Context::Announce, &key, &announcement(&key, unix_now()));
        for _ in 0..RATE_LIMIT {
            assert_eq!(post(&state, &signed).await, StatusCode::NO_CONTENT);
        }
        assert_eq!(post(&state, &signed).await, StatusCode::TOO_MANY_REQUESTS);
        let same_net: SocketAddr = "[2001:db8:1:2::1]:5000".parse().unwrap();
        let next_host: SocketAddr = "[2001:db8:1:2::2]:5000".parse().unwrap();
        for _ in 0..RATE_LIMIT {
            assert_eq!(
                post_from(&state, &signed, same_net).await,
                StatusCode::NO_CONTENT
            );
        }
        assert_eq!(
            post_from(&state, &signed, next_host).await,
            StatusCode::TOO_MANY_REQUESTS,
            "a /64 counts as one client"
        );
        let other: SocketAddr = "198.51.100.4:5000".parse().unwrap();
        assert_eq!(
            post_from(&state, &signed, other).await,
            StatusCode::NO_CONTENT
        );
    }

    #[tokio::test]
    async fn bad_id_is_a_client_error() {
        let response = lookup(AxumState(State::new()), Path("not-an-id".into())).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
}
