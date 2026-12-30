// SPDX-License-Identifier: AGPL-3.0-only
//! The Control API server on loopback (control-v1), with the WebDAV gateway at `/dav/`.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::rejection::QueryRejection;
use axum::extract::{DefaultBodyLimit, Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post};
use data_encoding::{BASE64, HEXLOWER};
use plaza_proto::ids::{DeviceId, FolderId, OpId, PersonaId};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::json;
use tower::ServiceExt;

use crate::api::{parse_grant_role, parse_kind, parse_mode};
use crate::config::write_atomic;
use crate::dav::DavLocks;
use crate::error::{ErrorCode, NodeError};
use crate::files::LeaseAction;
use crate::folders::FolderPatch;
use crate::node::Node;

/// File name of the Control API base URL in the state directory.
pub const URL_FILE: &str = "control-url";
/// File name of the Control API bearer token in the state directory.
pub const TOKEN_FILE: &str = "control-token";
/// The largest request body, in bytes.
pub const MAX_BODY: usize = 256 * 1024 * 1024;
/// Browser origins of the desktop app that may call the API.
pub const ALLOWED_ORIGINS: [&str; 2] = ["tauri://localhost", "http://tauri.localhost"];
const DEV_ORIGIN: &str = "http://localhost:1420";
const LOOPBACK_PORT: u16 = 0;

/// A running Control API server.
#[derive(Clone, Debug)]
pub struct ControlHandle {
    /// The base URL, for example `http://127.0.0.1:52811`.
    pub url: String,
    /// The bearer token.
    pub token: String,
}

/// The node's own Control API, called in process as its local client.
#[derive(Clone, Debug)]
pub(crate) struct Loopback {
    app: Router,
    token: String,
}

impl Loopback {
    /// A router for `node` with a fresh token that only this value holds.
    pub(crate) fn new(node: Node) -> Self {
        let token = new_token();
        Self {
            app: router(node, &token, LOOPBACK_PORT),
            token,
        }
    }

    /// Runs `req` with the loopback Host and the token, through the same guard and
    /// handlers as a request over HTTP.
    pub(crate) async fn call(&self, mut req: Request) -> Response {
        let h = req.headers_mut();
        if let Ok(host) = HeaderValue::from_str(&format!("127.0.0.1:{LOOPBACK_PORT}")) {
            h.insert(header::HOST, host);
        }
        if let Ok(auth) = HeaderValue::from_str(&format!("Bearer {}", self.token)) {
            h.insert(header::AUTHORIZATION, auth);
        }
        match self.app.clone().oneshot(req).await {
            Ok(resp) => resp,
            Err(never) => match never {},
        }
    }
}

#[derive(Clone)]
struct Ctl {
    node: Node,
    token: Arc<str>,
    port: u16,
    locks: DavLocks,
}

#[derive(Debug)]
struct ApiError {
    code: ErrorCode,
    message: String,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status =
            StatusCode::from_u16(self.code.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let body = json!({ "error": self.code.as_str(), "message": self.message });
        (status, axum::Json(body)).into_response()
    }
}

impl From<NodeError> for ApiError {
    fn from(e: NodeError) -> Self {
        Self {
            code: e.code(),
            message: e.message(),
        }
    }
}

impl From<QueryRejection> for ApiError {
    fn from(e: QueryRejection) -> Self {
        bad(&e.to_string())
    }
}

type ApiResult = Result<Response, ApiError>;
type QueryResult<T> = Result<Query<T>, QueryRejection>;

#[derive(Deserialize)]
struct PatchSystem {
    device_name: Option<String>,
    display_name: Option<String>,
}

#[derive(Deserialize)]
struct NewFolder {
    label: String,
    path: PathBuf,
    kind: Option<String>,
    write_mode: Option<String>,
}

#[derive(Deserialize)]
struct PatchFolder {
    paused: Option<bool>,
    kind: Option<String>,
    versions_keep: Option<u32>,
}

#[derive(Deserialize)]
struct ShareBody {
    role: String,
    path_prefix: Option<String>,
    expires_at: Option<i64>,
    persona_id: Option<String>,
}

#[derive(Deserialize)]
struct RevokeBody {
    op_id: String,
}

#[derive(Deserialize)]
struct InvitationBody {
    invitation: String,
}

#[derive(Deserialize)]
struct JoinBody {
    invitation: String,
    path: PathBuf,
    kind: Option<String>,
}

#[derive(Deserialize)]
struct PathQuery {
    path: Option<String>,
}

#[derive(Deserialize)]
struct LeaseBody {
    path: String,
    action: String,
}

#[derive(Deserialize)]
struct RestoreBody {
    path: String,
    id: String,
}

#[derive(Deserialize)]
struct LinkBody {
    code: String,
    #[serde(default)]
    force: bool,
}

#[derive(Deserialize)]
struct NewDevice {
    id: String,
    name: Option<String>,
    addresses: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct EventsQuery {
    since: Option<u64>,
    timeout: Option<u64>,
}

/// Binds the Control API on `127.0.0.1`, writes `control-url` and `control-token` (mode
/// 0600), and serves until the node stops or asks to exit.
///
/// Fails when the port cannot be bound or the files cannot be written.
// REQ-API-002
pub async fn serve(node: &Node) -> Result<ControlHandle, NodeError> {
    let port = node.config().control.port;
    let listener = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port)))
        .await
        .map_err(NodeError::io("bind the control API"))?;
    let addr = listener
        .local_addr()
        .map_err(NodeError::io("read the control API address"))?;
    let token = new_token();
    let url = format!("http://{addr}");
    let dir = node.state_dir();
    write_atomic(&dir.join(TOKEN_FILE), token.as_bytes(), Some(0o600))
        .map_err(NodeError::io("write the control token"))?;
    write_atomic(&dir.join(URL_FILE), url.as_bytes(), Some(0o600))
        .map_err(NodeError::io("write the control url"))?;
    let app = router(node.clone(), &token, addr.port());
    let cancel = node.inner.cancel.clone();
    let exit = node.clone();
    node.spawn(async move {
        let stop = async move {
            tokio::select! {
                () = cancel.cancelled() => {}
                _ = exit.wait_exit() => {}
            }
        };
        if let Err(e) = axum::serve(listener, app)
            .with_graceful_shutdown(stop)
            .await
        {
            tracing::error!(error = %e, "control API stopped");
        }
    });
    tracing::info!(port = addr.port(), "control API listening");
    Ok(ControlHandle { url, token })
}

/// The Control API router for `node`, accepting `token` and the Host `127.0.0.1:<port>`.
pub fn router(node: Node, token: &str, port: u16) -> Router {
    let ctl = Ctl {
        node,
        token: Arc::from(token),
        port,
        locks: DavLocks::default(),
    };
    Router::new()
        .route(
            "/healthz",
            get(|| async { axum::Json(json!({ "ok": true })) }),
        )
        .route("/v1/system", get(system).patch(patch_system))
        .route("/v1/folders", get(folders).post(create_folder))
        .route(
            "/v1/folders/{id}",
            get(folder).patch(patch_folder).delete(remove_folder),
        )
        .route("/v1/folders/{id}/rescan", post(rescan))
        .route("/v1/folders/{id}/members", get(members))
        .route("/v1/folders/{id}/share", post(share))
        .route("/v1/folders/{id}/revoke", post(revoke))
        .route("/v1/invitations/inspect", post(inspect))
        .route("/v1/join", post(join))
        .route("/v1/folders/{id}/files", get(files))
        .route(
            "/v1/folders/{id}/content",
            get(get_content).put(put_content).delete(delete_content),
        )
        .route("/v1/folders/{id}/lease", post(lease))
        .route("/v1/folders/{id}/versions", get(versions))
        .route("/v1/folders/{id}/versions/restore", post(restore))
        .route("/v1/devices", get(devices).post(add_device))
        .route("/v1/devices/link-code", post(link_code))
        .route("/v1/devices/link", post(link))
        .route("/v1/events", get(events))
        .route("/v1/telemetry", get(telemetry))
        .route("/v1/shutdown", post(shutdown))
        .route("/dav/{id}", any(dav))
        .route("/dav/{id}/", any(dav))
        .route("/dav/{id}/{*rest}", any(dav))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .layer(middleware::from_fn_with_state(ctl.clone(), guard))
        .with_state(ctl)
}

// control-v1 sections 1 and 4
async fn guard(State(ctl): State<Ctl>, req: Request, next: Next) -> Response {
    if !host_allowed(req.headers(), ctl.port) {
        return forbidden("Host is not a loopback address");
    }
    let origin = allowed_origin(req.headers());
    let preflight = req.method() == Method::OPTIONS
        && req.headers().contains_key(header::ORIGIN)
        && req
            .headers()
            .contains_key(header::ACCESS_CONTROL_REQUEST_METHOD);
    if preflight {
        let Some(origin) = origin else {
            return forbidden("origin not allowed");
        };
        let mut resp = StatusCode::NO_CONTENT.into_response();
        let h = resp.headers_mut();
        h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
        h.insert(
            header::ACCESS_CONTROL_ALLOW_METHODS,
            HeaderValue::from_static("GET, POST, PUT, PATCH, DELETE, OPTIONS"),
        );
        h.insert(
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            HeaderValue::from_static("authorization, content-type, range"),
        );
        h.insert(
            header::ACCESS_CONTROL_MAX_AGE,
            HeaderValue::from_static("600"),
        );
        return resp;
    }
    if req.uri().path() != "/healthz" && !authorized(req.headers(), &ctl.token) {
        let mut resp = ApiError {
            code: ErrorCode::Unauthorized,
            message: "missing or wrong token".into(),
        }
        .into_response();
        if req.uri().path().starts_with("/dav/") {
            resp.headers_mut().insert(
                header::WWW_AUTHENTICATE,
                HeaderValue::from_static("Basic realm=\"plaza\""),
            );
        }
        return resp;
    }
    let mut resp = next.run(req).await;
    if let Some(origin) = origin {
        resp.headers_mut()
            .insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
    }
    resp
}

fn forbidden(message: &str) -> Response {
    ApiError {
        code: ErrorCode::Forbidden,
        message: message.to_owned(),
    }
    .into_response()
}

fn host_allowed(headers: &HeaderMap, port: u16) -> bool {
    let Some(host) = headers.get(header::HOST).and_then(|h| h.to_str().ok()) else {
        return false;
    };
    [
        format!("127.0.0.1:{port}"),
        format!("localhost:{port}"),
        format!("[::1]:{port}"),
    ]
    .iter()
    .any(|h| h == host)
}

fn allowed_origin(headers: &HeaderMap) -> Option<HeaderValue> {
    let origin = headers.get(header::ORIGIN)?;
    origin_allowed(origin.as_bytes(), cfg!(debug_assertions)).then(|| origin.clone())
}

fn origin_allowed(origin: &[u8], dev: bool) -> bool {
    (dev && origin == DEV_ORIGIN.as_bytes())
        || ALLOWED_ORIGINS.iter().any(|o| origin == o.as_bytes())
}

// REQ-API-002
fn authorized(headers: &HeaderMap, token: &str) -> bool {
    let Some(value) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    else {
        return false;
    };
    if let Some(bearer) = value.strip_prefix("Bearer ") {
        return same(bearer.trim().as_bytes(), token.as_bytes());
    }
    if let Some(basic) = value.strip_prefix("Basic ") {
        let Ok(decoded) = BASE64.decode(basic.trim().as_bytes()) else {
            return false;
        };
        let password = decoded
            .iter()
            .position(|&b| b == b':')
            .and_then(|i| decoded.get(i.saturating_add(1)..));
        return password.is_some_and(|p| same(p, token.as_bytes()));
    }
    false
}

fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn new_token() -> String {
    let mut b = [0u8; 32];
    rand::fill(&mut b);
    HEXLOWER.encode(&b)
}

fn bad(message: &str) -> ApiError {
    ApiError {
        code: ErrorCode::BadRequest,
        message: message.to_owned(),
    }
}

fn body<T: DeserializeOwned>(bytes: &Bytes) -> Result<T, ApiError> {
    serde_json::from_slice(bytes).map_err(|e| bad(&format!("body: {e}")))
}

fn folder_id(text: &str) -> Result<FolderId, ApiError> {
    text.parse().map_err(|_| bad("malformed folder id"))
}

fn json_ok<T: serde::Serialize>(value: &T) -> ApiResult {
    Ok(axum::Json(serde_json::to_value(value).map_err(NodeError::from)?).into_response())
}

fn required(q: QueryResult<PathQuery>) -> Result<String, ApiError> {
    q?.0.path.ok_or_else(|| bad("path is required"))
}

async fn system(State(c): State<Ctl>) -> ApiResult {
    json_ok(&c.node.system())
}

async fn patch_system(State(c): State<Ctl>, b: Bytes) -> ApiResult {
    let p: PatchSystem = body(&b)?;
    json_ok(
        &c.node
            .update_system(p.device_name.as_deref(), p.display_name.as_deref())?,
    )
}

async fn folders(State(c): State<Ctl>) -> ApiResult {
    json_ok(&c.node.folders().await?)
}

async fn create_folder(State(c): State<Ctl>, b: Bytes) -> ApiResult {
    let f: NewFolder = body(&b)?;
    let kind = parse_kind(f.kind.as_deref().unwrap_or("send_receive"))?;
    let mode = parse_mode(f.write_mode.as_deref().unwrap_or("open"))?;
    json_ok(&c.node.create_folder(&f.label, &f.path, kind, mode).await?)
}

async fn folder(State(c): State<Ctl>, Path(id): Path<String>) -> ApiResult {
    let detail = c.node.folder(folder_id(&id)?).await?;
    Ok(axum::Json(detail.to_json()?).into_response())
}

async fn patch_folder(State(c): State<Ctl>, Path(id): Path<String>, b: Bytes) -> ApiResult {
    let p: PatchFolder = body(&b)?;
    let kind = p.kind.as_deref().map(parse_kind).transpose()?;
    let patch = FolderPatch {
        paused: p.paused,
        kind,
        versions_keep: p.versions_keep,
    };
    json_ok(&c.node.patch_folder(folder_id(&id)?, patch).await?)
}

async fn remove_folder(State(c): State<Ctl>, Path(id): Path<String>) -> ApiResult {
    c.node.remove_folder(folder_id(&id)?)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn rescan(State(c): State<Ctl>, Path(id): Path<String>) -> ApiResult {
    c.node.rescan(Some(folder_id(&id)?))?;
    Ok(StatusCode::ACCEPTED.into_response())
}

async fn members(State(c): State<Ctl>, Path(id): Path<String>) -> ApiResult {
    json_ok(&c.node.members(folder_id(&id)?)?)
}

async fn share(State(c): State<Ctl>, Path(id): Path<String>, b: Bytes) -> ApiResult {
    let s: ShareBody = body(&b)?;
    let role = parse_grant_role(&s.role)?;
    let persona = match s.persona_id.as_deref() {
        Some(p) => Some(
            p.parse::<PersonaId>()
                .map_err(|_| bad("malformed persona id"))?,
        ),
        None => None,
    };
    let prefix = s.path_prefix.unwrap_or_default();
    json_ok(
        &c.node
            .share(
                folder_id(&id)?,
                role,
                &prefix,
                s.expires_at.unwrap_or(0),
                persona,
            )
            .await?,
    )
}

async fn revoke(State(c): State<Ctl>, Path(id): Path<String>, b: Bytes) -> ApiResult {
    let r: RevokeBody = body(&b)?;
    let op: OpId = r.op_id.parse().map_err(|_| bad("malformed op id"))?;
    c.node.revoke(folder_id(&id)?, op).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn inspect(State(c): State<Ctl>, b: Bytes) -> ApiResult {
    let i: InvitationBody = body(&b)?;
    json_ok(&c.node.inspect_invitation(&i.invitation)?)
}

async fn join(State(c): State<Ctl>, b: Bytes) -> ApiResult {
    let j: JoinBody = body(&b)?;
    let kind = parse_kind(j.kind.as_deref().unwrap_or("send_receive"))?;
    json_ok(&c.node.join(&j.invitation, &j.path, kind).await?)
}

async fn files(
    State(c): State<Ctl>,
    Path(id): Path<String>,
    q: QueryResult<PathQuery>,
) -> ApiResult {
    let dir = q?.0.path.unwrap_or_default();
    json_ok(&c.node.list(folder_id(&id)?, &dir).await?)
}

// REQ-RMT-001
async fn get_content(
    State(c): State<Ctl>,
    Path(id): Path<String>,
    q: QueryResult<PathQuery>,
    headers: HeaderMap,
) -> ApiResult {
    let id = folder_id(&id)?;
    let name = required(q)?;
    let range = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let Some(range) = range else {
        let (data, _) = c.node.read(id, &name, 0, None).await?;
        return Ok(octets(StatusCode::OK, data));
    };
    let (_, size) = c.node.read(id, &name, 0, Some(0)).await?;
    let Some((start, end)) = parse_range(&range, size) else {
        let mut resp = StatusCode::RANGE_NOT_SATISFIABLE.into_response();
        if let Ok(v) = HeaderValue::from_str(&format!("bytes */{size}")) {
            resp.headers_mut().insert(header::CONTENT_RANGE, v);
        }
        return Ok(resp);
    };
    let len = end.saturating_sub(start).saturating_add(1);
    let (data, _) = c.node.read(id, &name, start, Some(len)).await?;
    let mut resp = octets(StatusCode::PARTIAL_CONTENT, data);
    if let Ok(v) = HeaderValue::from_str(&format!("bytes {start}-{end}/{size}")) {
        resp.headers_mut().insert(header::CONTENT_RANGE, v);
    }
    Ok(resp)
}

async fn put_content(
    State(c): State<Ctl>,
    Path(id): Path<String>,
    q: QueryResult<PathQuery>,
    b: Bytes,
) -> ApiResult {
    let name = required(q)?;
    c.node.write(folder_id(&id)?, &name, b.to_vec()).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn delete_content(
    State(c): State<Ctl>,
    Path(id): Path<String>,
    q: QueryResult<PathQuery>,
) -> ApiResult {
    let name = required(q)?;
    c.node.delete(folder_id(&id)?, &name).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn lease(State(c): State<Ctl>, Path(id): Path<String>, b: Bytes) -> ApiResult {
    let l: LeaseBody = body(&b)?;
    let action = match l.action.as_str() {
        "acquire" => LeaseAction::Acquire,
        "release" => LeaseAction::Release,
        _ => return Err(bad("action must be acquire or release")),
    };
    json_ok(&c.node.lease(folder_id(&id)?, &l.path, action).await?)
}

async fn versions(
    State(c): State<Ctl>,
    Path(id): Path<String>,
    q: QueryResult<PathQuery>,
) -> ApiResult {
    let name = required(q)?;
    json_ok(&c.node.versions(folder_id(&id)?, &name).await?)
}

async fn restore(State(c): State<Ctl>, Path(id): Path<String>, b: Bytes) -> ApiResult {
    let r: RestoreBody = body(&b)?;
    c.node.restore(folder_id(&id)?, &r.path, &r.id).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn devices(State(c): State<Ctl>) -> ApiResult {
    json_ok(&c.node.devices()?)
}

async fn add_device(State(c): State<Ctl>, b: Bytes) -> ApiResult {
    let d: NewDevice = body(&b)?;
    let id: DeviceId = d.id.parse().map_err(|_| bad("malformed device id"))?;
    json_ok(&c.node.add_device(
        id,
        d.name.as_deref().unwrap_or(""),
        d.addresses.unwrap_or_default(),
    )?)
}

async fn link_code(State(c): State<Ctl>) -> ApiResult {
    json_ok(&c.node.link_code()?)
}

async fn link(State(c): State<Ctl>, b: Bytes) -> ApiResult {
    let l: LinkBody = body(&b)?;
    json_ok(&c.node.link(&l.code, l.force).await?)
}

async fn events(State(c): State<Ctl>, q: QueryResult<EventsQuery>) -> ApiResult {
    let q = q?.0;
    let wait = Duration::from_secs(q.timeout.unwrap_or(0));
    json_ok(&c.node.events(q.since.unwrap_or(0), wait).await)
}

async fn telemetry(State(c): State<Ctl>) -> ApiResult {
    Ok(axum::Json(c.node.telemetry_json()).into_response())
}

async fn shutdown(State(c): State<Ctl>) -> ApiResult {
    c.node.request_exit(0);
    Ok(StatusCode::ACCEPTED.into_response())
}

async fn dav(
    State(c): State<Ctl>,
    Path(params): Path<Vec<(String, String)>>,
    req: Request,
) -> Response {
    let id = params
        .iter()
        .find(|(k, _)| k == "id")
        .map(|(_, v)| v.clone())
        .unwrap_or_default();
    match folder_id(&id) {
        Ok(id) => crate::dav::serve(c.node.clone(), &c.locks, id, req).await,
        Err(e) => e.into_response(),
    }
}

fn octets(status: StatusCode, data: Vec<u8>) -> Response {
    let mut resp = (status, Body::from(data)).into_response();
    let h = resp.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    resp
}

fn parse_range(value: &str, size: u64) -> Option<(u64, u64)> {
    let spec = value.trim().strip_prefix("bytes=")?;
    if spec.contains(',') {
        return None;
    }
    let (a, b) = spec.split_once('-')?;
    let last = size.checked_sub(1)?;
    let (start, end) = if a.is_empty() {
        let n: u64 = b.parse().ok()?;
        if n == 0 {
            return None;
        }
        (size.saturating_sub(n), last)
    } else {
        let start: u64 = a.parse().ok()?;
        let end = if b.is_empty() {
            last
        } else {
            b.parse::<u64>().ok()?.min(last)
        };
        (start, end)
    };
    (start <= end).then_some((start, end))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::arithmetic_side_effects)]
    use super::*;
    use crate::config::NodeConfig;
    use http_body_util::BodyExt;
    use plaza_core::role::Role;
    use plaza_store::{FolderKind, WriteMode};
    use serde_json::Value;
    use tower::ServiceExt;

    const PORT: u16 = 4567;
    const TOKEN: &str = "secret-token";
    const LOCK_BODY: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<D:lockinfo xmlns:D="DAV:"><D:lockscope><D:exclusive/></D:lockscope><D:locktype><D:write/></D:locktype></D:lockinfo>"#;

    struct Fixture {
        _dirs: Vec<tempfile::TempDir>,
        node: Node,
        app: Router,
        folder: String,
    }

    async fn fixture() -> Fixture {
        let state = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let node = Node::open(state.path(), NodeConfig::default_for("a")).unwrap();
        let f = node
            .create_folder(
                "F",
                &data.path().join("f"),
                FolderKind::SendReceive,
                WriteMode::Open,
            )
            .await
            .unwrap();
        let app = router(node.clone(), TOKEN, PORT);
        Fixture {
            _dirs: vec![state, data],
            node,
            app,
            folder: f.id,
        }
    }

    async fn viewer_of(owner: &Fixture) -> Fixture {
        let id: FolderId = owner.folder.parse().unwrap();
        let inv = owner
            .node
            .share(id, Role::Viewer, "", 0, None)
            .await
            .unwrap()
            .invitation
            .unwrap();
        let state = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let node = Node::open(state.path(), NodeConfig::default_for("b")).unwrap();
        node.join(&inv, &data.path().join("f"), FolderKind::SendReceive)
            .await
            .unwrap();
        let app = router(node.clone(), TOKEN, PORT);
        Fixture {
            _dirs: vec![state, data],
            node,
            app,
            folder: owner.folder.clone(),
        }
    }

    fn req(method: &str, uri: &str) -> axum::http::request::Builder {
        Request::builder()
            .method(method)
            .uri(uri)
            .header(header::HOST, format!("127.0.0.1:{PORT}"))
            .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
    }

    async fn call(app: &Router, r: Request) -> (StatusCode, HeaderMap, Vec<u8>) {
        let resp = app.clone().oneshot(r).await.unwrap();
        let status = resp.status();
        let headers = resp.headers().clone();
        let bytes = resp
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec();
        (status, headers, bytes)
    }

    async fn send(app: &Router, method: &str, uri: &str, body: &str) -> (StatusCode, Value) {
        let r = req(method, uri).body(Body::from(body.to_owned())).unwrap();
        let (s, _, b) = call(app, r).await;
        (s, serde_json::from_slice(&b).unwrap_or(Value::Null))
    }

    fn host(h: &str) -> Request {
        Request::get("/v1/system")
            .header(header::HOST, h)
            .body(Body::empty())
            .unwrap()
    }

    // verifies REQ-API-002
    #[tokio::test]
    async fn token_is_required_except_for_healthz() {
        let f = fixture().await;
        let health = Request::get("/healthz")
            .header(header::HOST, format!("localhost:{PORT}"))
            .body(Body::empty())
            .unwrap();
        assert_eq!(call(&f.app, health).await.0, StatusCode::OK);
        let (s, _, b) = call(&f.app, host(&format!("127.0.0.1:{PORT}"))).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);
        assert_eq!(
            serde_json::from_slice::<Value>(&b).unwrap()["error"],
            "unauthorized"
        );
        let wrong = Request::get("/v1/system")
            .header(header::HOST, format!("127.0.0.1:{PORT}"))
            .header(header::AUTHORIZATION, "Bearer nope")
            .body(Body::empty())
            .unwrap();
        assert_eq!(call(&f.app, wrong).await.0, StatusCode::UNAUTHORIZED);
        let basic = format!(
            "Basic {}",
            BASE64.encode(format!("anyone:{TOKEN}").as_bytes())
        );
        let dav = Request::get("/v1/system")
            .header(header::HOST, format!("127.0.0.1:{PORT}"))
            .header(header::AUTHORIZATION, basic)
            .body(Body::empty())
            .unwrap();
        assert_eq!(call(&f.app, dav).await.0, StatusCode::OK);
    }

    // verifies REQ-API-002
    #[tokio::test]
    async fn foreign_host_headers_are_refused() {
        let f = fixture().await;
        for h in [
            format!("evil.example:{PORT}"),
            format!("127.0.0.1:{}", PORT + 1),
            "127.0.0.1".to_owned(),
        ] {
            assert_eq!(
                call(&f.app, host(&h)).await.0,
                StatusCode::FORBIDDEN,
                "host {h}"
            );
        }
        let mut no_host = host("x");
        no_host.headers_mut().remove(header::HOST);
        assert_eq!(call(&f.app, no_host).await.0, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn cors_preflight_allows_only_the_desktop_origins() {
        let f = fixture().await;
        let pre = |origin: &str| {
            Request::builder()
                .method("OPTIONS")
                .uri("/v1/system")
                .header(header::HOST, format!("127.0.0.1:{PORT}"))
                .header(header::ORIGIN, origin)
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
                .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "authorization")
                .body(Body::empty())
                .unwrap()
        };
        let (s, h, _) = call(&f.app, pre("tauri://localhost")).await;
        assert_eq!(s, StatusCode::NO_CONTENT);
        assert_eq!(h[header::ACCESS_CONTROL_ALLOW_ORIGIN], "tauri://localhost");
        assert!(
            h[header::ACCESS_CONTROL_ALLOW_HEADERS]
                .to_str()
                .unwrap()
                .contains("authorization")
        );
        assert_eq!(
            call(&f.app, pre("https://evil.example")).await.0,
            StatusCode::FORBIDDEN
        );
        let dev = if cfg!(debug_assertions) {
            StatusCode::NO_CONTENT
        } else {
            StatusCode::FORBIDDEN
        };
        assert_eq!(call(&f.app, pre(TAURI_DEV_URL)).await.0, dev);
        let r = req("GET", "/v1/system")
            .header(header::ORIGIN, "http://tauri.localhost")
            .body(Body::empty())
            .unwrap();
        let (s, h, _) = call(&f.app, r).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(
            h[header::ACCESS_CONTROL_ALLOW_ORIGIN],
            "http://tauri.localhost"
        );
    }

    // verifies REQ-API-002, REQ-RMT-003

    const TAURI_DEV_URL: &str = "http://localhost:1420";

    // verifies REQ-API-002
    #[test]
    fn dev_origin_is_allowed_only_in_dev_builds() {
        assert!(origin_allowed(TAURI_DEV_URL.as_bytes(), true));
        assert!(!origin_allowed(TAURI_DEV_URL.as_bytes(), false));
        for near in [
            "http://localhost:1421",
            "https://localhost:1420",
            "http://127.0.0.1:1420",
            "http://localhost:1420/",
        ] {
            assert!(!origin_allowed(near.as_bytes(), true), "{near}");
        }
        for o in ALLOWED_ORIGINS {
            assert!(origin_allowed(o.as_bytes(), false), "{o}");
        }
    }
    #[tokio::test]
    async fn folder_content_and_share_endpoints() {
        let f = fixture().await;
        let (s, list) = send(&f.app, "GET", "/v1/folders", "").await;
        assert_eq!(
            (s, list.as_array().map(Vec::len)),
            (StatusCode::OK, Some(1))
        );
        let uri = format!("/v1/folders/{}/content?path=a.txt", f.folder);
        let put = req("PUT", &uri).body(Body::from("hello world")).unwrap();
        assert_eq!(call(&f.app, put).await.0, StatusCode::NO_CONTENT);
        let get = req("GET", &uri)
            .header(header::RANGE, "bytes=6-")
            .body(Body::empty())
            .unwrap();
        let (s, h, b) = call(&f.app, get).await;
        assert_eq!(
            (s, b.as_slice()),
            (StatusCode::PARTIAL_CONTENT, b"world".as_slice())
        );
        assert_eq!(h[header::CONTENT_RANGE], "bytes 6-10/11");
        let (s, files) = send(
            &f.app,
            "GET",
            &format!("/v1/folders/{}/files?path=", f.folder),
            "",
        )
        .await;
        assert_eq!(
            (s, files[0]["name"].as_str()),
            (StatusCode::OK, Some("a.txt"))
        );
        let (s, detail) = send(&f.app, "GET", &format!("/v1/folders/{}", f.folder), "").await;
        assert_eq!(
            (s, detail["members"][0]["role"].as_str()),
            (StatusCode::OK, Some("owner"))
        );
        let (s, err) = send(&f.app, "GET", "/v1/folders/zzzz", "").await;
        assert_eq!(
            (s, err["error"].as_str()),
            (StatusCode::BAD_REQUEST, Some("bad_request"))
        );
        let share = format!("/v1/folders/{}/share", f.folder);
        let (s, shared) = send(&f.app, "POST", &share, r#"{"role":"viewer"}"#).await;
        assert_eq!(s, StatusCode::OK);
        let inv = shared["invitation"].as_str().unwrap().to_owned();
        let body = json!({ "invitation": inv }).to_string();
        let (s, info) = send(&f.app, "POST", "/v1/invitations/inspect", &body).await;
        assert_eq!((s, info["role"].as_str()), (StatusCode::OK, Some("viewer")));
        assert_eq!(
            send(&f.app, "POST", &share, r#"{"role":"owner"}"#).await.0,
            StatusCode::BAD_REQUEST
        );
        let (s, ev) = send(&f.app, "GET", "/v1/events?since=0&timeout=0", "").await;
        assert!(s == StatusCode::OK && ev.as_array().is_some_and(|e| !e.is_empty()));
    }

    // verifies REQ-RMT-002
    #[tokio::test]
    async fn webdav_lists_reads_writes_and_locks() {
        let f = fixture().await;
        let base = format!("/dav/{}", f.folder);
        let (s, h, _) = call(
            &f.app,
            req("OPTIONS", &format!("{base}/"))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert!(s.is_success(), "OPTIONS gave {s}");
        let dav = h["DAV"].to_str().unwrap().to_owned();
        assert!(
            dav.split(',').any(|c| c.trim() == "2"),
            "DAV header {dav:?} lacks class 2"
        );
        let put = req("PUT", &format!("{base}/note.txt"))
            .body(Body::from("dav body"))
            .unwrap();
        let (s, _, _) = call(&f.app, put).await;
        assert!(s.is_success(), "PUT gave {s}");
        let (s, _, b) = call(
            &f.app,
            req("GET", &format!("{base}/note.txt"))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!((s, b.as_slice()), (StatusCode::OK, b"dav body".as_slice()));
        let find = req("PROPFIND", &format!("{base}/"))
            .header("Depth", "1")
            .body(Body::empty())
            .unwrap();
        let (s, _, b) = call(&f.app, find).await;
        assert_eq!(s.as_u16(), 207);
        assert!(String::from_utf8_lossy(&b).contains("note.txt"));
        let lock = req("LOCK", &format!("{base}/note.txt"))
            .body(Body::from(LOCK_BODY))
            .unwrap();
        let (s, h, _) = call(&f.app, lock).await;
        assert_eq!(s, StatusCode::OK, "LOCK by the owner");
        assert!(h.contains_key("Lock-Token"));
        assert!(
            call(
                &f.app,
                req("MKCOL", &format!("{base}/sub"))
                    .body(Body::empty())
                    .unwrap()
            )
            .await
            .0
            .is_success()
        );
    }

    // verifies REQ-SHR-005, REQ-RMT-002
    #[tokio::test]
    async fn viewers_cannot_write_or_lock() {
        let owner = fixture().await;
        let id: FolderId = owner.folder.parse().unwrap();
        owner.node.write(id, "a.txt", b"x".to_vec()).await.unwrap();
        let v = viewer_of(&owner).await;
        let base = format!("/dav/{}", v.folder);
        let lock = req("LOCK", &format!("{base}/a.txt"))
            .body(Body::from(LOCK_BODY))
            .unwrap();
        assert_eq!(call(&v.app, lock).await.0, StatusCode::FORBIDDEN);
        let put = req("PUT", &format!("{base}/b.txt"))
            .body(Body::from("no"))
            .unwrap();
        assert_eq!(call(&v.app, put).await.0, StatusCode::FORBIDDEN);
        let api = req(
            "PUT",
            &format!("/v1/folders/{}/content?path=b.txt", v.folder),
        )
        .body(Body::from("no"))
        .unwrap();
        assert_eq!(call(&v.app, api).await.0, StatusCode::FORBIDDEN);
    }

    #[test]
    fn ranges_parse_against_the_size() {
        const SIZE: u64 = 11;
        assert_eq!(parse_range("bytes=0-4", SIZE), Some((0, 4)));
        assert_eq!(parse_range("bytes=6-", SIZE), Some((6, SIZE - 1)));
        assert_eq!(parse_range("bytes=-3", SIZE), Some((SIZE - 3, SIZE - 1)));
        assert_eq!(parse_range("bytes=4-100", SIZE), Some((4, SIZE - 1)));
        assert_eq!(parse_range("bytes=20-", SIZE), None);
        assert_eq!(parse_range("bytes=0-1,3-4", SIZE), None);
        assert_eq!(parse_range("items=0-1", SIZE), None);
    }
}
