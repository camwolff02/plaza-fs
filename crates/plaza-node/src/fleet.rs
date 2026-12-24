// SPDX-License-Identifier: AGPL-3.0-only
//! Fleet administration over ALPN `plaza/fleet/1`: the node side and the operator client
//! (fleet-v1).

use std::path::{Path, PathBuf};
use std::time::Duration;

use plaza_net::{ALPN_FLEET, Connection, Net, RecvStream, SendStream};
use plaza_proto::frame::{MAX_FRAME_LEN, read_msg, write_msg};
use plaza_proto::identity::{issue_device_cert, verify_device_cert};
use plaza_proto::ids::{DeviceId, FolderId, PersonaId};
use plaza_proto::keys::{SecretKey, load_or_create};
use plaza_proto::v1::{self, fleet_request::Op};
use serde_json::{Value, json};
use tokio::io::AsyncRead;
use tokio::sync::mpsc;

use crate::error::{NodeError, Result};
use crate::node::{Node, now};
use crate::telemetry::Event;
use crate::update::{
    self, EXIT_RESTART, EXIT_UPDATE, Staging, UpdateError, UpdateRecord, UpdateResult,
};

/// The most events one telemetry query returns.
pub const MAX_FLEET_EVENTS: u32 = 1000;
const OPERATOR_PERSONA_FILE: &str = "operator-persona.key";
const OPERATOR_DEVICE_FILE: &str = "operator-device.key";
const HANDSHAKE: Duration = Duration::from_secs(20);
const CALL_TIMEOUT: Duration = Duration::from_secs(120);
const EXIT_DELAY: Duration = Duration::from_millis(500);
const REDACTED_FIELDS: [&str; 2] = ["path", "copy"];
const REDACTED: &str = "redacted";
const UPDATE_CHUNK: u32 = 4 * 1024 * 1024;
const _: () = assert!(UPDATE_CHUNK < MAX_FRAME_LEN);

/// The keys an operator tool dials nodes with.
#[derive(Clone, Debug)]
pub struct OperatorIdentity {
    /// The operator persona; nodes list its id in `fleet.operators`.
    pub persona: SecretKey,
    /// The tool's device key, certified by the persona.
    pub device: SecretKey,
}

impl OperatorIdentity {
    /// Loads the operator keys in `dir`, creating them on first use.
    ///
    /// Fails when a key file cannot be read or written.
    pub fn load_or_create(dir: &Path) -> Result<Self> {
        Ok(Self {
            persona: load_or_create(&dir.join(OPERATOR_PERSONA_FILE))?,
            device: load_or_create(&dir.join(OPERATOR_DEVICE_FILE))?,
        })
    }

    /// The operator persona id.
    pub fn persona_id(&self) -> PersonaId {
        PersonaId::new(self.persona.public())
    }

    /// A fresh encoded `Signed(DeviceCertificate)` for the tool's device key.
    pub fn certificate(&self) -> Vec<u8> {
        use prost::Message;
        issue_device_cert(
            &self.persona,
            self.device.public(),
            "plaza operator",
            now(),
            0,
        )
        .encode_to_vec()
    }
}

/// A fleet session from an operator to one node.
#[derive(Debug)]
pub struct FleetClient {
    conn: Connection,
    send: SendStream,
    recv: RecvStream,
    next_id: u64,
}

impl FleetClient {
    /// Dials `device` with `net` (bound with the operator's device key) and presents the
    /// operator certificate.
    ///
    /// Fails when the node cannot be reached.
    // REQ-FLT-001
    pub async fn connect(
        net: &Net,
        device: DeviceId,
        hints: &[String],
        op: &OperatorIdentity,
    ) -> Result<Self> {
        let conn = net.connect(device, hints, ALPN_FLEET).await?;
        let (mut send, recv) = conn.open_bi().await?;
        let cert = op.certificate();
        let signed: v1::Signed = prost::Message::decode(cert.as_slice())
            .map_err(|e| NodeError::BadRequest(format!("certificate: {e}")))?;
        write_msg(&mut send, &signed).await?;
        Ok(Self {
            conn,
            send,
            recv,
            next_id: 1,
        })
    }

    /// Sends one request and returns the response's JSON document.
    ///
    /// The binary of an `UpdateOffer` is sent after the offer as `UpdateChunk` requests
    /// (fleet-v1 section 4). Fails when the node refuses the operator, answers
    /// `ok = false`, or a step times out.
    pub async fn call(&mut self, op: Op) -> Result<Value> {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let (op, binary) = match op {
            Op::Update(mut offer) => {
                let binary = std::mem::take(&mut offer.binary);
                (Op::Update(offer), Some(binary))
            }
            other @ (Op::Status(_)
            | Op::Telemetry(_)
            | Op::Restart(_)
            | Op::Rescan(_)
            | Op::Chunk(_)) => (other, None),
        };
        let req = v1::FleetRequest { id, op: Some(op) };
        timed(write_msg(&mut self.send, &req)).await?;
        if let Some(binary) = binary {
            for chunk in update_chunks(id, &binary) {
                timed(write_msg(&mut self.send, &chunk)).await?;
            }
        }
        let resp: Option<v1::FleetResponse> = timed(read_msg(&mut self.recv)).await?;
        let resp =
            resp.ok_or_else(|| NodeError::Forbidden("the node closed the fleet session".into()))?;
        if resp.id != id {
            return Err(NodeError::BadRequest("fleet response id mismatch".into()));
        }
        if !resp.ok {
            return Err(NodeError::Conflict(resp.error));
        }
        Ok(serde_json::from_slice(&resp.json)?)
    }

    /// Closes the session.
    pub fn close(self) {
        self.conn.close("done");
    }
}

/// Serves one accepted fleet connection, refusing it unless fleet is on and the peer
/// presents a certificate from a listed operator.
// REQ-FLT-001, REQ-FLT-004
pub(crate) async fn serve(node: Node, conn: Connection) {
    let cfg = node.config();
    if !cfg.fleet_enabled() {
        node.inner.telemetry.incr("fleet_refused", 1);
        conn.close("fleet administration is off");
        return;
    }
    let operators = cfg.operator_ids().unwrap_or_default();
    let opened = tokio::time::timeout(HANDSHAKE, async {
        let (send, mut recv) = conn.accept_bi().await?;
        let cert: Option<v1::Signed> = read_msg(&mut recv).await?;
        Ok::<_, NodeError>((send, recv, cert))
    })
    .await;
    let Ok(Ok((mut send, mut recv, Some(cert)))) = opened else {
        conn.close("no operator certificate");
        return;
    };
    if !operator_allowed(&cert, conn.remote(), &operators) {
        node.inner.telemetry.incr("fleet_refused", 1);
        conn.close("not an operator of this node");
        return;
    }
    loop {
        let req: v1::FleetRequest = match read_msg(&mut recv).await {
            Ok(Some(r)) => r,
            Ok(None) | Err(_) => break,
        };
        let (resp, exit) = handle(&node, req, &mut recv).await;
        if write_msg(&mut send, &resp).await.is_err() {
            break;
        }
        if let Some(code) = exit {
            // Let the operator read the answer before the process exits.
            let _ = send.finish();
            let _ = tokio::time::timeout(EXIT_DELAY, send.stopped()).await;
            node.request_exit(code);
            break;
        }
    }
    conn.close("done");
}

fn operator_allowed(cert: &v1::Signed, remote: DeviceId, operators: &[PersonaId]) -> bool {
    let Ok(c) = verify_device_cert(cert, now()) else {
        return false;
    };
    if c.device != remote.as_bytes().as_slice() {
        return false;
    }
    PersonaId::from_bytes(&c.persona).is_ok_and(|p| operators.contains(&p))
}

async fn handle<R: AsyncRead + Unpin>(
    node: &Node,
    req: v1::FleetRequest,
    recv: &mut R,
) -> (v1::FleetResponse, Option<i32>) {
    let (result, exit) = match req.op {
        Some(Op::Status(_)) => (status(node).await, None),
        Some(Op::Telemetry(q)) => (Ok(telemetry(node, &q)), None),
        Some(Op::Rescan(r)) => (rescan(node, &r.folder), None),
        Some(Op::Restart(_)) => (Ok(json!({})), Some(EXIT_RESTART)),
        Some(Op::Update(offer)) => match receive_update(node, req.id, &offer, recv).await {
            Ok(v) => (Ok(v), Some(EXIT_UPDATE)),
            Err(e) => (Err(e), None),
        },
        Some(Op::Chunk(_)) => (
            Err(NodeError::BadRequest(
                "update chunk without an offer".into(),
            )),
            None,
        ),
        None => (
            Err(NodeError::BadRequest("empty fleet request".into())),
            None,
        ),
    };
    let resp = match result.and_then(|v| Ok(serde_json::to_vec(&v)?)) {
        Ok(json) => v1::FleetResponse {
            id: req.id,
            ok: true,
            error: String::new(),
            json,
        },
        Err(e) => v1::FleetResponse {
            id: req.id,
            ok: false,
            error: e.to_string(),
            json: Vec::new(),
        },
    };
    (resp, exit)
}

// REQ-FLT-001, REQ-FLT-003
async fn status(node: &Node) -> Result<Value> {
    let sys = node.system();
    let mut folders = node.folders().await?;
    if node.config().fleet.redact_paths {
        for f in &mut folders {
            REDACTED.clone_into(&mut f.path);
            if f.last_error.is_some() {
                f.last_error = Some(REDACTED.to_owned());
            }
        }
    }
    Ok(json!({
        "device_id": sys.device_id,
        "device_name": sys.device_name,
        "version": sys.version,
        "release_number": sys.release_number,
        "target": update::own_target(),
        "uptime_s": sys.uptime_s,
        "folders": folders,
        "devices": node.devices()?,
        "last_update": update::last_update(node.state_dir()),
    }))
}

fn telemetry(node: &Node, q: &v1::TelemetryQuery) -> Value {
    let max = usize::try_from(q.max_events.clamp(1, MAX_FLEET_EVENTS)).unwrap_or(1);
    let t = node.telemetry();
    let mut events = t.since(q.since_event, max);
    if node.config().fleet.redact_paths {
        events.iter_mut().for_each(redact);
    }
    let next = events.last().map_or(q.since_event, |e| e.seq);
    json!({ "events": events, "counters": t.counters(), "next": next })
}

fn redact(e: &mut Event) {
    if let Some(map) = e.data.as_object_mut() {
        for f in REDACTED_FIELDS {
            map.remove(f);
        }
    }
}

fn rescan(node: &Node, folder: &[u8]) -> Result<Value> {
    let id = if folder.is_empty() {
        None
    } else {
        Some(FolderId::from_bytes(folder)?)
    };
    node.rescan(id)?;
    Ok(json!({}))
}

enum Piece {
    Data(Vec<u8>),
    End,
}

async fn timed<T>(
    fut: impl std::future::Future<Output = std::result::Result<T, plaza_proto::ProtoError>>,
) -> Result<T> {
    tokio::time::timeout(CALL_TIMEOUT, fut)
        .await
        .map_err(|_| NodeError::Unavailable("fleet call timed out".into()))?
        .map_err(NodeError::from)
}

fn update_chunks(id: u64, binary: &[u8]) -> Vec<v1::FleetRequest> {
    let size = usize::try_from(UPDATE_CHUNK).unwrap_or(usize::MAX);
    let mut pieces: Vec<&[u8]> = binary.chunks(size).collect();
    if pieces.is_empty() {
        pieces.push(&[]);
    }
    let count = pieces.len();
    pieces
        .into_iter()
        .enumerate()
        .map(|(i, data)| v1::FleetRequest {
            id,
            op: Some(Op::Chunk(v1::UpdateChunk {
                data: data.to_vec(),
                last: i.saturating_add(1) == count,
            })),
        })
        .collect()
}

// REQ-FLT-002
async fn receive_update<R: AsyncRead + Unpin>(
    node: &Node,
    id: u64,
    offer: &v1::UpdateOffer,
    recv: &mut R,
) -> Result<Value> {
    let staging = if offer.binary.is_empty() {
        open_staging(node, offer)
    } else {
        Err(NodeError::BadRequest(
            "the binary must follow the offer in chunks".into(),
        ))
    };
    let release = staging.as_ref().map_or(0, Staging::release_number);
    let received = match staging {
        Ok(s) => receive_binary(id, recv, Some(s)).await,
        Err(e) => receive_binary(id, recv, None).await.and(Err(e)),
    };
    match received {
        Ok(Some(bin)) => {
            tracing::info!(release, path = %bin.display(), "update staged");
            Ok(json!({ "staged": true, "release_number": release }))
        }
        Ok(None) => Err(NodeError::BadRequest("nothing was staged".into())),
        Err(e) => {
            let rec = UpdateRecord {
                release_number: 0,
                result: UpdateResult::Rejected,
                reason: e.to_string(),
                time: now(),
            };
            if let Err(err) = update::record_update(node.state_dir(), &rec) {
                tracing::warn!(error = %err, "cannot record rejected update");
            }
            node.inner.telemetry.incr("updates_rejected", 1);
            Err(e)
        }
    }
}

fn open_staging(node: &Node, offer: &v1::UpdateOffer) -> Result<Staging> {
    let keys = node.config().release_key_bytes()?;
    let installed = update::installed_release(node.state_dir());
    let manifest =
        update::verify_manifest(&offer.manifest, &keys, update::own_target(), installed)?;
    Ok(Staging::create(
        node.state_dir(),
        manifest,
        &offer.manifest,
    )?)
}

async fn receive_binary<R: AsyncRead + Unpin>(
    id: u64,
    recv: &mut R,
    staging: Option<Staging>,
) -> Result<Option<PathBuf>> {
    let (tx, mut rx) = mpsc::channel::<Piece>(2);
    let writer = tokio::task::spawn_blocking(move || {
        let Some(mut staging) = staging else {
            while rx.blocking_recv().is_some() {}
            return Ok::<_, UpdateError>(None);
        };
        while let Some(piece) = rx.blocking_recv() {
            match piece {
                Piece::Data(data) => staging.write(&data)?,
                Piece::End => return staging.finish().map(Some),
            }
        }
        Ok(None)
    });
    let mut sink = Some(tx);
    loop {
        let req: Option<v1::FleetRequest> = read_msg(recv).await?;
        let chunk = match req {
            Some(v1::FleetRequest {
                id: got,
                op: Some(Op::Chunk(chunk)),
            }) if got == id => chunk,
            Some(_) | None => {
                return Err(NodeError::BadRequest(
                    "the update binary ended before its last chunk".into(),
                ));
            }
        };
        if let Some(tx) = &sink
            && tx.send(Piece::Data(chunk.data)).await.is_err()
        {
            sink = None;
        }
        if chunk.last {
            break;
        }
    }
    if let Some(tx) = sink {
        // A writer that already stopped has its own error to report.
        let _ = tx.send(Piece::End).await;
    }
    Ok(writer.await??)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::NodeConfig;

    // verifies REQ-FLT-001, REQ-FLT-004
    #[test]
    fn only_listed_operators_with_matching_devices_pass() {
        let dir = tempfile::tempdir().unwrap();
        let op = OperatorIdentity::load_or_create(dir.path()).unwrap();
        let cert: v1::Signed = prost::Message::decode(op.certificate().as_slice()).unwrap();
        let device = DeviceId::new(op.device.public());
        assert!(operator_allowed(&cert, device, &[op.persona_id()]));
        assert!(!operator_allowed(&cert, device, &[]));
        assert!(!operator_allowed(
            &cert,
            DeviceId::new([1; 32]),
            &[op.persona_id()]
        ));
    }

    async fn chunk_stream(id: u64, binary: &[u8], chunk: usize) -> Vec<u8> {
        let mut out = Vec::new();
        let pieces: Vec<&[u8]> = binary.chunks(chunk).collect();
        for (i, data) in pieces.iter().enumerate() {
            let req = v1::FleetRequest {
                id,
                op: Some(Op::Chunk(v1::UpdateChunk {
                    data: data.to_vec(),
                    last: i.saturating_add(1) == pieces.len(),
                })),
            };
            write_msg(&mut out, &req).await.unwrap();
        }
        out
    }

    fn node_with_release_key(dir: &Path, release: &SecretKey) -> Node {
        let mut cfg = NodeConfig::default_for("a");
        cfg.fleet.release_keys = vec![data_encoding::HEXLOWER.encode(&release.public())];
        Node::open(dir, cfg).unwrap()
    }

    // verifies REQ-FLT-002
    #[tokio::test]
    async fn unsigned_update_is_rejected_and_recorded() {
        let dir = tempfile::tempdir().unwrap();
        let node = node_with_release_key(dir.path(), &SecretKey::from_seed([8; 32]));
        let rogue = SecretKey::from_seed([9; 32]);
        let binary = b"binary".to_vec();
        let manifest =
            update::sign_release(&rogue, "0.2.0", 1, update::own_target(), &binary, "", 1);
        let offer = v1::UpdateOffer {
            manifest,
            binary: Vec::new(),
        };
        let stream = chunk_stream(3, &binary, 4).await;
        let mut after = stream.as_slice();
        assert!(receive_update(&node, 3, &offer, &mut after).await.is_err());
        assert!(after.is_empty(), "the chunks were not drained");
        let rec = update::last_update(dir.path()).unwrap();
        assert_eq!(rec.result, UpdateResult::Rejected);
        assert!(update::read_pending(dir.path()).unwrap().is_none());
    }

    // verifies REQ-FLT-002
    #[tokio::test]
    async fn an_update_larger_than_one_frame_is_staged_from_chunks() {
        let dir = tempfile::tempdir().unwrap();
        let release = SecretKey::from_seed([8; 32]);
        let node = node_with_release_key(dir.path(), &release);
        let frame = usize::try_from(MAX_FRAME_LEN).unwrap();
        let binary: Vec<u8> = (0..=frame)
            .map(|i| u8::try_from(i % 251).unwrap())
            .collect();
        let manifest =
            update::sign_release(&release, "0.2.0", 1, update::own_target(), &binary, "", 1);
        let chunks = update_chunks(5, &binary);
        assert!(chunks.len() > 1);
        let mut stream = Vec::new();
        for c in &chunks {
            write_msg(&mut stream, c).await.unwrap();
        }
        let offer = v1::UpdateOffer {
            manifest,
            binary: Vec::new(),
        };
        let answer = receive_update(&node, 5, &offer, &mut stream.as_slice())
            .await
            .unwrap();
        assert_eq!(answer["release_number"], 1);
        let staged = std::fs::read(dir.path().join("bin/1/plazad")).unwrap();
        assert!(staged == binary, "the staged binary differs");
    }

    // verifies REQ-FLT-001
    #[tokio::test]
    async fn status_redacts_folder_paths_when_asked() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = NodeConfig::default_for("a");
        cfg.fleet.redact_paths = true;
        let node = Node::open(&dir.path().join("s"), cfg).unwrap();
        let root = dir.path().join("secret-place");
        node.create_folder(
            "Docs",
            &root,
            plaza_store::FolderKind::SendReceive,
            plaza_store::WriteMode::Open,
        )
        .await
        .unwrap();
        let text = status(&node).await.unwrap().to_string();
        assert!(!text.contains("secret-place"), "{text}");
    }

    #[test]
    fn redaction_drops_paths() {
        let mut e = Event {
            seq: 1,
            time: 0,
            kind: "file_synced".into(),
            folder: None,
            data: json!({"path": "a", "action": "updated"}),
        };
        redact(&mut e);
        assert_eq!(e.data, json!({"action": "updated"}));
    }
}
