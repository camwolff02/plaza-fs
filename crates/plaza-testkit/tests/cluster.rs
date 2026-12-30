// SPDX-License-Identifier: AGPL-3.0-only
//! Two real nodes over loopback. These bind sockets, so `scripts/check` leaves them out.

use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use plaza_cli::client::ControlClient;
use plaza_core::role::Role;
use plaza_net::{Net, NetConfig, RelayChoice};
use plaza_node::NodeError;
use plaza_node::fleet::{FleetClient, OperatorIdentity};
use plaza_node::{LeaseAction, NodeOptions, WriteMode, update};
use plaza_proto::keys::SecretKey;
use plaza_proto::v1::{self, fleet_request::Op};
use plaza_testkit::{DEADLINE, QUIET, TestNode, share_and_join, wait_until};
use reqwest::Method;

// verifies REQ-SYN-001, REQ-SYN-004, REQ-PRJ-004
#[tokio::test]
async fn two_nodes_sync_writes_and_deletes() {
    let a = TestNode::start("a").await.unwrap();
    let b = TestNode::start("b").await.unwrap();
    let s = share_and_join(&a, &b, Role::Editor, WriteMode::Open)
        .await
        .unwrap();
    a.node
        .write(s.folder, "hello.txt", b"from a".to_vec())
        .await
        .unwrap();
    assert!(
        wait_until(DEADLINE, || b.has(s.folder, "hello.txt")).await,
        "b never received hello.txt"
    );
    let (bytes, _) = b.node.read(s.folder, "hello.txt", 0, None).await.unwrap();
    assert_eq!(bytes, b"from a");

    std::fs::write(b.root("member").join("reply.txt"), b"from b").unwrap();
    b.node.rescan(Some(s.folder)).unwrap();
    assert!(
        wait_until(DEADLINE, || a.has(s.folder, "reply.txt")).await,
        "a never received reply.txt"
    );

    a.node.delete(s.folder, "hello.txt").await.unwrap();
    assert!(
        wait_until(DEADLINE, || async { !b.has(s.folder, "hello.txt").await }).await,
        "delete did not propagate"
    );
    a.stop().await;
    b.stop().await;
}

// verifies REQ-SHR-001, REQ-SHR-004, REQ-SHR-007
#[tokio::test]
async fn share_join_and_claim_agree_on_the_member() {
    let a = TestNode::start("a").await.unwrap();
    let b = TestNode::start("b").await.unwrap();
    let s = share_and_join(&a, &b, Role::Editor, WriteMode::Open)
        .await
        .unwrap();
    let b_persona = b.node.persona_id().to_string();
    let claimed = wait_until(DEADLINE, || async {
        a.node.members(s.folder).is_ok_and(|m| {
            m.iter()
                .any(|m| m.persona_id == b_persona && m.role == "editor")
        })
    })
    .await;
    assert!(claimed, "the owner never saw the claim");
    let detail = b.node.folder(s.folder).await.unwrap().to_json().unwrap();
    assert_eq!(detail["role"], "editor");
    a.stop().await;
    b.stop().await;
}

// verifies REQ-SHR-005, REQ-RMT-002
#[tokio::test]
async fn a_viewer_cannot_write_by_sync_or_by_webdav() {
    let a = TestNode::start("a").await.unwrap();
    let b = TestNode::start("b").await.unwrap();
    let s = share_and_join(&a, &b, Role::Viewer, WriteMode::Open)
        .await
        .unwrap();

    std::fs::write(b.root("member").join("evil.txt"), b"viewer write").unwrap();
    b.node.rescan(Some(s.folder)).unwrap();
    a.node
        .write(s.folder, "good.txt", b"owner write".to_vec())
        .await
        .unwrap();
    assert!(
        wait_until(DEADLINE, || b.has(s.folder, "good.txt")).await,
        "the viewer never received good.txt"
    );
    assert!(
        !wait_until(QUIET, || a.has(s.folder, "evil.txt")).await,
        "the owner accepted a viewer's file"
    );

    let url = format!("{}/dav/{}/dav.txt", b.control.url, s.folder);
    let res = reqwest::Client::new()
        .put(url)
        .bearer_auth(&b.control.token)
        .body("x")
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), reqwest::StatusCode::FORBIDDEN);
    a.stop().await;
    b.stop().await;
}

// verifies REQ-SHR-006
#[tokio::test]
async fn revocation_stops_later_changes() {
    let a = TestNode::start("a").await.unwrap();
    let b = TestNode::start("b").await.unwrap();
    let s = share_and_join(&a, &b, Role::Editor, WriteMode::Open)
        .await
        .unwrap();
    a.node
        .write(s.folder, "before.txt", b"1".to_vec())
        .await
        .unwrap();
    assert!(
        wait_until(DEADLINE, || b.has(s.folder, "before.txt")).await,
        "sync never started"
    );

    let guest = b.node.persona_id().to_string();
    let detail = a.node.folder(s.folder).await.unwrap();
    let claimed = detail
        .members
        .iter()
        .find(|m| m.persona_id == guest && !m.invite)
        .expect("the owner never folded the guest's claim");
    a.node
        .revoke(s.folder, claimed.op_id.parse().unwrap())
        .await
        .unwrap();
    a.node
        .write(s.folder, "after.txt", b"2".to_vec())
        .await
        .unwrap();
    assert!(
        !wait_until(QUIET, || b.has(s.folder, "after.txt")).await,
        "a revoked member still received a change"
    );
    a.stop().await;
    b.stop().await;
}

// verifies REQ-SYN-009, REQ-SYN-005
#[tokio::test]
async fn a_write_without_the_lease_becomes_a_conflict_copy() {
    let a = TestNode::start("a").await.unwrap();
    let b = TestNode::start("b").await.unwrap();
    let s = share_and_join(&a, &b, Role::Editor, WriteMode::Leased)
        .await
        .unwrap();
    a.node
        .write(s.folder, "doc.txt", b"holder".to_vec())
        .await
        .unwrap();
    let lease = a
        .node
        .lease(s.folder, "doc.txt", LeaseAction::Acquire)
        .await
        .unwrap();
    assert!(
        lease.me,
        "the device that created doc.txt does not hold its lease"
    );
    assert!(
        wait_until(DEADLINE, || b.has(s.folder, "doc.txt")).await,
        "b never received doc.txt"
    );

    let path = b.root("member").join("doc.txt");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    std::fs::write(&path, b"not the holder").unwrap();
    b.node.rescan(Some(s.folder)).unwrap();
    let copied = wait_until(DEADLINE, || async {
        b.node.list(s.folder, "").await.is_ok_and(|v| {
            v.iter()
                .any(|e| e.path != "doc.txt" && e.path.starts_with("doc"))
        })
    })
    .await;
    assert!(copied, "the lease violation left no conflict copy");
    let (bytes, _) = a.node.read(s.folder, "doc.txt", 0, None).await.unwrap();
    assert_eq!(bytes, b"holder", "the holder's content was replaced");

    // pxp-v1 section 8: a holder whose file matches its announced record grants a request.
    let granted = b
        .node
        .lease(s.folder, "doc.txt", LeaseAction::Acquire)
        .await
        .expect("the holder refused a lease request with a clean file");
    assert!(granted.me, "the granted lease does not name the requester");
    a.stop().await;
    b.stop().await;
}

// verifies REQ-NET-003, REQ-NET-005
#[tokio::test]
async fn local_discovery_finds_a_device_with_no_address() {
    let lan = |cfg: &mut plaza_node::config::NodeConfig| cfg.network.local_discovery = true;
    let opts = || NodeOptions {
        discovery_port: 0,
        ..NodeOptions::default()
    };
    let a = TestNode::start_with("a", lan, opts()).await.unwrap();
    let b = TestNode::start_with("b", lan, opts()).await.unwrap();
    let a_lan = a.node.net().unwrap().local_discovery().unwrap();
    let b_lan = b.node.net().unwrap().local_discovery().unwrap();
    a_lan.add_target(([127, 0, 0, 1], b_lan.port()).into());
    a_lan.announce_now();
    let a_id = a.node.device_id();
    assert!(
        wait_until(DEADLINE, || async { !b_lan.lookup(&a_id).is_empty() }).await,
        "b never heard a"
    );

    b.node.add_device(a_id, "a", Vec::new()).unwrap();
    let connected = wait_until(DEADLINE, || async {
        b.node
            .devices()
            .is_ok_and(|d| d.iter().any(|d| d.id == a_id.to_string() && d.connected))
    })
    .await;
    assert!(
        connected,
        "b did not connect through the discovered address"
    );
    a.stop().await;
    b.stop().await;
}

// verifies REQ-FLT-001, REQ-FLT-002, REQ-FLT-004
#[tokio::test]
async fn an_operator_reads_status_and_a_signed_update_is_staged() {
    let ops = tempfile::tempdir().unwrap();
    let op = OperatorIdentity::load_or_create(ops.path()).unwrap();
    let release = SecretKey::generate();
    let other = SecretKey::generate();
    let operator = op.persona_id().to_string();
    let key = data_encoding::HEXLOWER.encode(&release.public());
    let node = TestNode::start_with(
        "fleet",
        |cfg| {
            cfg.fleet.operators = vec![operator];
            cfg.fleet.release_keys = vec![key];
        },
        NodeOptions::default(),
    )
    .await
    .unwrap();

    let mut cfg = NetConfig::new(op.device.clone());
    cfg.relay = RelayChoice::Disabled;
    cfg.local_discovery = false;
    let net = Net::bind(cfg).await.unwrap();
    let mut client = FleetClient::connect(&net, node.node.device_id(), &node.addresses(), &op)
        .await
        .unwrap();

    let status = client.call(Op::Status(v1::StatusQuery {})).await.unwrap();
    assert_eq!(status["device_id"], node.node.device_id().to_string());

    let binary = b"next release".to_vec();
    let next = update::installed_release(node.node.state_dir()).saturating_add(1);
    let target = update::own_target();
    let forged = update::sign_release(&other, "9.9.9", next, target, &binary, "", 0);
    let offer = v1::UpdateOffer {
        manifest: forged,
        binary: binary.clone(),
    };
    assert!(
        client.call(Op::Update(offer)).await.is_err(),
        "an offer from an unknown key was accepted"
    );
    assert!(
        update::read_pending(node.node.state_dir())
            .unwrap()
            .is_none()
    );

    let signed = update::sign_release(&release, "9.9.9", next, target, &binary, "", 0);
    let answer = client
        .call(Op::Update(v1::UpdateOffer {
            manifest: signed,
            binary,
        }))
        .await
        .unwrap();
    assert_eq!(answer["staged"], true);
    assert!(
        update::read_pending(node.node.state_dir())
            .unwrap()
            .is_some()
    );
    let code = tokio::time::timeout(Duration::from_secs(5), node.node.wait_exit())
        .await
        .unwrap();
    assert_eq!(code, update::EXIT_UPDATE);
    client.close();
    net.close().await;
    node.stop().await;
}

async fn remote(op: &OperatorIdentity, node: &TestNode) -> Result<ControlClient, NodeError> {
    let mut cfg = NetConfig::new(op.device.clone());
    cfg.relay = RelayChoice::Disabled;
    cfg.local_discovery = false;
    let net = Net::bind(cfg).await?;
    let fleet = FleetClient::connect(&net, node.node.device_id(), &node.addresses(), op).await?;
    Ok(ControlClient::remote(net, fleet))
}

// verifies REQ-FLT-005, REQ-FLT-004
#[tokio::test]
async fn an_operator_runs_control_api_calls_on_remote_nodes_and_others_are_refused() {
    let ops = tempfile::tempdir().unwrap();
    let op = OperatorIdentity::load_or_create(&ops.path().join("op")).unwrap();
    let stranger = OperatorIdentity::load_or_create(&ops.path().join("stranger")).unwrap();
    let operator = op.persona_id().to_string();
    let listed = |cfg: &mut plaza_node::config::NodeConfig| {
        cfg.fleet.operators = vec![operator.clone()];
    };
    let a = TestNode::start_with("a", listed, NodeOptions::default())
        .await
        .unwrap();
    let b = TestNode::start_with("b", listed, NodeOptions::default())
        .await
        .unwrap();
    let on_a = remote(&op, &a).await.unwrap();
    let on_b = remote(&op, &b).await.unwrap();

    let status = on_a.json(Method::GET, "/v1/system", None).await.unwrap();
    assert_eq!(status["device_id"], a.node.device_id().to_string());
    let none = on_a.json(Method::GET, "/v1/folders", None).await.unwrap();
    assert_eq!(none, serde_json::json!([]));

    let root = a.root("docs");
    let body = serde_json::json!({ "label": "Docs", "path": root, "kind": "send_receive", "write_mode": "open" });
    let added = on_a
        .json(Method::POST, "/v1/folders", Some(&body))
        .await
        .unwrap();
    let folder = added["id"].as_str().unwrap().to_owned();
    let folders = on_a.json(Method::GET, "/v1/folders", None).await.unwrap();
    assert_eq!(folders[0]["id"], folder.as_str());

    let share = serde_json::json!({ "role": "editor" });
    let shared = on_a
        .json(
            Method::POST,
            &format!("/v1/folders/{folder}/share"),
            Some(&share),
        )
        .await
        .unwrap();
    let invitation = shared["invitation"].as_str().unwrap();
    let join = serde_json::json!({ "invitation": invitation, "path": b.root("docs"), "kind": "send_receive" });
    on_b.json(Method::POST, "/v1/join", Some(&join))
        .await
        .unwrap();
    let joined = on_b.json(Method::GET, "/v1/folders", None).await.unwrap();
    assert_eq!(joined[0]["id"], folder.as_str());

    let refused = on_a.json(Method::GET, "/healthz", None).await;
    assert!(refused.is_err(), "a path outside /v1/ was served");
    let bad = on_a
        .json(Method::GET, "/v1/folders/not-a-folder", None)
        .await
        .unwrap_err();
    assert!(bad.to_string().contains("bad_request"), "{bad}");

    let outsider = match remote(&stranger, &a).await {
        Ok(c) => {
            let answer = c.json(Method::GET, "/v1/system", None).await;
            c.close().await;
            answer.map(drop).map_err(|e| e.to_string())
        }
        Err(e) => Err(e.to_string()),
    };
    assert!(
        outsider.is_err(),
        "a device of an unlisted persona was served"
    );

    on_a.close().await;
    on_b.close().await;
    a.stop().await;
    b.stop().await;
}
