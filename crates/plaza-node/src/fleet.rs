// SPDX-License-Identifier: AGPL-3.0-only
//! Fleet administration over ALPN `plaza/fleet/1`: the node side and the operator client
//! (fleet-v1).

use std::path::Path;
use std::time::Duration;

use plaza_net::{ALPN_FLEET, Connection, Net, RecvStream, SendStream};
use plaza_proto::frame::{read_msg, write_msg};
use plaza_proto::identity::{issue_device_cert, verify_device_cert};
use plaza_proto::ids::{DeviceId, FolderId, PersonaId};
use plaza_proto::keys::{SecretKey, load_or_create};
use plaza_proto::v1::{self, fleet_request::Op};
use serde_json::{Value, json};

use crate::error::{NodeError, Result};
use crate::node::{Node, now};
use crate::telemetry::Event;
use crate::update::{self, EXIT_RESTART, EXIT_UPDATE, UpdateRecord, UpdateResult};

/// The most events one telemetry query returns.
pub const MAX_FLEET_EVENTS: u32 = 1000;
const OPERATOR_PERSONA_FILE: &str = "operator-persona.key";
const OPERATOR_DEVICE_FILE: &str = "operator-device.key";
const HANDSHAKE: Duration = Duration::from_secs(20);
const CALL_TIMEOUT: Duration = Duration::from_secs(120);
const EXIT_DELAY: Duration = Duration::from_millis(500);
const REDACTED_FIELDS: [&str; 2] = ["path", "copy"];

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
    /// Fails when the node refuses the operator, answers `ok = false`, or the call times out.
    pub async fn call(&mut self, op: Op) -> Result<Value> {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let req = v1::FleetRequest { id, op: Some(op) };
        let resp = tokio::time::timeout(CALL_TIMEOUT, async {
            write_msg(&mut self.send, &req).await?;
            let resp: Option<v1::FleetResponse> = read_msg(&mut self.recv).await?;
            Ok::<_, NodeError>(resp)
        })
        .await
        .map_err(|_| NodeError::Unavailable("fleet call timed out".into()))??;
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
        let (resp, exit) = handle(&node, req).await;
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

async fn handle(node: &Node, req: v1::FleetRequest) -> (v1::FleetResponse, Option<i32>) {
    let (result, exit) = match req.op {
        Some(Op::Status(_)) => (status(node).await, None),
        Some(Op::Telemetry(q)) => (Ok(telemetry(node, &q)), None),
        Some(Op::Rescan(r)) => (rescan(node, &r.folder), None),
        Some(Op::Restart(_)) => (Ok(json!({})), Some(EXIT_RESTART)),
        Some(Op::Update(offer)) => match accept_update(node, &offer) {
            Ok(v) => (Ok(v), Some(EXIT_UPDATE)),
            Err(e) => (Err(e), None),
        },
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
    Ok(json!({
        "device_id": sys.device_id,
        "device_name": sys.device_name,
        "version": sys.version,
        "release_number": sys.release_number,
        "target": update::own_target(),
        "uptime_s": sys.uptime_s,
        "folders": node.folders().await?,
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

// REQ-FLT-002
fn accept_update(node: &Node, offer: &v1::UpdateOffer) -> Result<Value> {
    let cfg = node.config();
    let keys = cfg.release_key_bytes()?;
    let installed = update::installed_release(node.state_dir());
    match update::verify_offer(
        &offer.manifest,
        &offer.binary,
        &keys,
        update::own_target(),
        installed,
    ) {
        Ok(manifest) => {
            update::stage(node.state_dir(), &manifest, &offer.manifest, &offer.binary)?;
            tracing::info!(release = manifest.release_number, "update staged");
            Ok(json!({ "staged": true, "release_number": manifest.release_number }))
        }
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
            Err(e.into())
        }
    }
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

    // verifies REQ-FLT-002
    #[test]
    fn unsigned_update_is_rejected_and_recorded() {
        let dir = tempfile::tempdir().unwrap();
        let node = Node::open(dir.path(), NodeConfig::default_for("a")).unwrap();
        let rogue = SecretKey::from_seed([9; 32]);
        let binary = b"binary".to_vec();
        let manifest =
            update::sign_release(&rogue, "0.2.0", 1, update::own_target(), &binary, "", 1);
        let offer = v1::UpdateOffer { manifest, binary };
        assert!(accept_update(&node, &offer).is_err());
        let rec = update::last_update(dir.path()).unwrap();
        assert_eq!(rec.result, UpdateResult::Rejected);
        assert!(update::read_pending(dir.path()).unwrap().is_none());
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
