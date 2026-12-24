// SPDX-License-Identifier: AGPL-3.0-only
//! Linking a new device to this persona over ALPN `plaza/link/1` (identity-v1 section 3.1).

use std::time::Duration;

use data_encoding::BASE64URL_NOPAD;
use plaza_net::{ALPN_LINK, Connection};
use plaza_proto::frame::{read_msg, write_msg};
use plaza_proto::identity::issue_device_cert;
use plaza_proto::ids::DeviceId;
use plaza_proto::v1;
use prost::Message;

use crate::api::{LinkCodeInfo, System};
use crate::error::{NodeError, Result};
use crate::folders::has_any_role;
use crate::identity::adopt_persona;
use crate::node::{Node, lock, now};

/// The text prefix of a link code.
pub const LINK_PREFIX: &str = "plaza-link:";
/// How long a link code is valid, in seconds (identity-v1 caps it at 10 minutes).
pub const LINK_TTL_S: i64 = 600;
const LINK_IO: Duration = Duration::from_secs(20);
const MAX_CODE: usize = 8 * 1024;

pub(crate) struct IssuedLink {
    secret: [u8; 32],
    expires_at: i64,
    used: bool,
}

impl Node {
    /// Issues a single-use link code that lets a new device join this persona.
    ///
    /// Fails when the node is not started.
    // REQ-SHR-008
    pub fn link_code(&self) -> Result<LinkCodeInfo> {
        let net = self.require_net()?;
        let mut secret = [0u8; 32];
        rand::fill(&mut secret);
        let expires_at = now().saturating_add(LINK_TTL_S);
        let code = v1::LinkCode {
            device: self.device_id().as_bytes().to_vec(),
            address_hints: net.addresses(),
            link_secret: secret.to_vec(),
            expires_at,
        };
        let mut links = lock(&self.inner.links);
        let t = now();
        links.retain(|l| !l.used && l.expires_at > t);
        links.push(IssuedLink {
            secret,
            expires_at,
            used: false,
        });
        Ok(LinkCodeInfo {
            code: format!(
                "{LINK_PREFIX}{}",
                BASE64URL_NOPAD.encode(&code.encode_to_vec())
            ),
            expires_at,
        })
    }

    /// Joins the persona that issued `code`, replacing this device's persona.
    ///
    /// The old persona key is kept as a backup file. Unless `force` is set, linking is
    /// refused while this device's persona owns or is a member of a folder, because that
    /// folder would lose its owner or member here. Fails when the code is malformed or
    /// expired, the issuing device cannot be reached, or it refuses the request.
    // REQ-SHR-008
    pub async fn link(&self, code: &str, force: bool) -> Result<System> {
        let code = decode_code(code)?;
        if code.expires_at <= now() {
            return Err(NodeError::Conflict("the link code has expired".into()));
        }
        let me = self.persona_id();
        if !force
            && self
                .runtimes()
                .iter()
                .any(|rt| has_any_role(&rt.view(), me, now()))
        {
            return Err(NodeError::Conflict(
                "this device's persona has folders; linking would replace it (use force)".into(),
            ));
        }
        let device = DeviceId::from_bytes(&code.device)?;
        let net = self.require_net()?;
        let conn = net.connect(device, &code.address_hints, ALPN_LINK).await?;
        let req = v1::LinkRequest {
            link_secret: code.link_secret.clone(),
            device: self.device_id().as_bytes().to_vec(),
            device_name: self.config().device_name,
        };
        let exchanged = tokio::time::timeout(LINK_IO, async {
            let (mut send, mut recv) = conn.open_bi().await?;
            write_msg(&mut send, &req).await?;
            let resp: Option<v1::LinkResponse> = read_msg(&mut recv).await?;
            Ok::<_, NodeError>(resp)
        })
        .await
        .map_err(|_| NodeError::Unavailable("link timed out".into()))??;
        conn.close("linked");
        let resp = exchanged.ok_or_else(|| NodeError::Unavailable("link closed early".into()))?;
        if !resp.ok {
            return Err(NodeError::Forbidden(format!(
                "link refused: {}",
                resp.error
            )));
        }
        let persona = adopt_persona(
            self.state_dir(),
            self.device_id(),
            &resp.persona_secret,
            &resp.device_certificate,
            &resp.persona_profile,
        )?;
        self.set_persona(persona);
        Ok(self.system())
    }

    fn redeem(&self, secret: &[u8]) -> bool {
        let t = now();
        let mut links = lock(&self.inner.links);
        match links.iter_mut().find(|l| l.secret.as_slice() == secret) {
            Some(l) if !l.used && l.expires_at > t => {
                l.used = true;
                true
            }
            Some(_) | None => false,
        }
    }
}

/// Answers one link request on an accepted `plaza/link/1` connection.
// REQ-SHR-008
pub(crate) async fn serve(node: Node, conn: Connection) {
    let done = tokio::time::timeout(LINK_IO, async {
        let (mut send, mut recv) = conn.accept_bi().await?;
        let Some(req): Option<v1::LinkRequest> = read_msg(&mut recv).await? else {
            return Ok(());
        };
        let resp = answer(&node, &req, conn.remote());
        write_msg(&mut send, &resp).await?;
        // The peer reads the answer before the connection ends; failing to wait is harmless.
        let _ = send.finish();
        let _ = send.stopped().await;
        Ok::<_, NodeError>(())
    })
    .await;
    match done {
        Ok(Ok(())) => {}
        Ok(Err(e)) => tracing::debug!(error = %e, "link request failed"),
        Err(_) => tracing::debug!("link request timed out"),
    }
    conn.close("done");
}

fn answer(node: &Node, req: &v1::LinkRequest, remote: DeviceId) -> v1::LinkResponse {
    let refuse = |why: &str| v1::LinkResponse {
        ok: false,
        error: why.to_owned(),
        ..Default::default()
    };
    if req.device != remote.as_bytes().as_slice() {
        return refuse("device does not match the connection");
    }
    if !node.redeem(&req.link_secret) {
        node.inner.telemetry.incr("link_refused", 1);
        return refuse("unknown, used or expired link code");
    }
    let persona = node.persona();
    let cert = issue_device_cert(
        &persona.secret,
        *remote.as_bytes(),
        &req.device_name,
        now(),
        0,
    );
    tracing::info!(device = %remote, "device linked");
    v1::LinkResponse {
        ok: true,
        error: String::new(),
        persona_secret: persona.secret.seed().to_vec(),
        device_certificate: cert.encode_to_vec(),
        persona_profile: persona.profile,
    }
}

fn decode_code(text: &str) -> Result<v1::LinkCode> {
    let text = text.trim();
    if text.len() > MAX_CODE {
        return Err(NodeError::BadRequest("link code too long".into()));
    }
    let body = text
        .strip_prefix(LINK_PREFIX)
        .ok_or_else(|| NodeError::BadRequest("missing plaza-link: prefix".into()))?;
    let bytes = BASE64URL_NOPAD
        .decode(body.as_bytes())
        .map_err(|e| NodeError::BadRequest(format!("link code: {e}")))?;
    v1::LinkCode::decode(bytes.as_slice())
        .map_err(|e| NodeError::BadRequest(format!("link code: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::NodeConfig;

    // verifies REQ-SHR-008
    #[test]
    fn link_secret_is_single_use_and_bound_to_the_device() {
        let dir = tempfile::tempdir().unwrap();
        let node = Node::open(dir.path(), NodeConfig::default_for("a")).unwrap();
        let secret = [4u8; 32];
        lock(&node.inner.links).push(IssuedLink {
            secret,
            expires_at: now() + 60,
            used: false,
        });
        let newcomer = DeviceId::new([8; 32]);
        let req = v1::LinkRequest {
            link_secret: secret.to_vec(),
            device: vec![1; 32],
            device_name: "b".into(),
        };
        assert!(!answer(&node, &req, newcomer).ok);
        let req = v1::LinkRequest {
            device: newcomer.as_bytes().to_vec(),
            ..req
        };
        let first = answer(&node, &req, newcomer);
        assert!(first.ok);
        assert_eq!(first.persona_secret, node.persona().secret.seed().to_vec());
        assert!(!answer(&node, &req, newcomer).ok);
    }

    // verifies REQ-SHR-008
    #[tokio::test]
    async fn linking_is_refused_while_the_persona_has_folders() {
        let dir = tempfile::tempdir().unwrap();
        let node = Node::open(&dir.path().join("s"), NodeConfig::default_for("a")).unwrap();
        node.create_folder(
            "Docs",
            &dir.path().join("docs"),
            plaza_store::FolderKind::SendReceive,
            plaza_store::WriteMode::Open,
        )
        .await
        .unwrap();
        let code = v1::LinkCode {
            device: vec![1; 32],
            address_hints: vec![],
            link_secret: vec![2; 32],
            expires_at: now() + 60,
        };
        let text = format!(
            "{LINK_PREFIX}{}",
            BASE64URL_NOPAD.encode(&code.encode_to_vec())
        );
        assert!(matches!(
            node.link(&text, false).await,
            Err(NodeError::Conflict(_))
        ));
        assert!(matches!(
            node.link(&text, true).await,
            Err(NodeError::NotRunning)
        ));
    }

    #[test]
    fn codes_need_the_prefix() {
        assert!(decode_code("nope").is_err());
        let code = v1::LinkCode {
            device: vec![1; 32],
            address_hints: vec![],
            link_secret: vec![2; 32],
            expires_at: 5,
        };
        let text = format!(
            "{LINK_PREFIX}{}",
            BASE64URL_NOPAD.encode(&code.encode_to_vec())
        );
        assert_eq!(decode_code(&text).unwrap(), code);
    }
}
