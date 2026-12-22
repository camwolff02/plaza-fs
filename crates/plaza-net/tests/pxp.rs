// SPDX-License-Identifier: AGPL-3.0-only
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::wildcard_enum_match_arm
)]

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::{connect_pair, device, hello, loopback, node};
use plaza_net::pxp::{Session, SessionOptions};
use plaza_net::{ALPN_PXP, NetError};
use plaza_proto::frame::{read_frame, write_frame};
use plaza_proto::v1::{self, frame::Message};

const CONCURRENT: usize = 32;

async fn session_pair() -> (Arc<Session>, Arc<Session>, [plaza_net::Net; 2]) {
    let (a, b) = (node(1).await, node(2).await);
    let (ca, cb) = connect_pair(&a, &b).await;
    let (dialed, accepted) = tokio::join!(
        Session::dial(ca, hello("a")),
        Session::accept(cb, hello("b"))
    );
    let ((sa, peer_b), (sb, peer_a)) = (dialed.unwrap(), accepted.unwrap());
    assert_eq!(peer_b.device_name, "b");
    assert_eq!(peer_a.device_name, "a");
    assert_eq!(sa.remote(), b.device_id());
    assert_eq!(sb.remote(), a.device_id());
    (Arc::new(sa), Arc::new(sb), [a, b])
}

fn request(name: &str) -> v1::Request {
    v1::Request {
        name: name.to_string(),
        ..Default::default()
    }
}

// verifies REQ-NET-001
#[tokio::test]
async fn hello_exchange_and_identity() {
    let (a, b) = (node(1).await, node(2).await);
    assert_eq!(a.device_id(), device(1));
    let (ca, cb) = connect_pair(&a, &b).await;
    assert_eq!(ca.remote(), device(2));
    assert_eq!(cb.remote(), device(1));
    assert_eq!(ca.alpn(), ALPN_PXP);
}

// verifies REQ-NET-001
#[tokio::test]
async fn concurrent_requests_answered_out_of_order() {
    let (client, server, _nets) = session_pair().await;
    let responder = Arc::clone(&server);
    tokio::spawn(async move {
        let mut held = Vec::new();
        while let Some(frame) = responder.next_inbound().await {
            if let Some(Message::Request(req)) = frame.message {
                held.push(req);
                if held.len() == CONCURRENT {
                    break;
                }
            }
        }
        for req in held.into_iter().rev() {
            let reply = v1::Frame {
                message: Some(Message::Response(v1::Response {
                    id: req.id,
                    data: req.name.into_bytes(),
                    code: 0,
                })),
            };
            responder.send(reply).await.unwrap();
        }
    });
    let mut calls = tokio::task::JoinSet::new();
    for i in 0..CONCURRENT {
        let client = Arc::clone(&client);
        calls.spawn(async move {
            let name = format!("file-{i}");
            let resp = client.request(request(&name)).await.unwrap();
            (name, resp)
        });
    }
    let mut seen = 0usize;
    while let Some(done) = calls.join_next().await {
        let (name, resp) = done.unwrap();
        assert_eq!(resp.data, name.into_bytes());
        seen += 1;
    }
    assert_eq!(seen, CONCURRENT);
}

// verifies REQ-NET-001
#[tokio::test]
async fn lease_round_trip_and_non_request_frames() {
    let (client, server, _nets) = session_pair().await;
    let responder = Arc::clone(&server);
    tokio::spawn(async move {
        while let Some(frame) = responder.next_inbound().await {
            if let Some(Message::LeaseRequest(req)) = frame.message {
                let reply = v1::LeaseResponse {
                    id: req.id,
                    decision: v1::LeaseDecision::Busy as i32,
                    transfer: req.epoch.to_be_bytes().to_vec(),
                };
                responder
                    .send(v1::Frame {
                        message: Some(Message::LeaseResponse(reply)),
                    })
                    .await
                    .unwrap();
            }
        }
    });
    let resp = client
        .lease_request(v1::LeaseRequest {
            name: "n".into(),
            epoch: 7,
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(resp.decision, v1::LeaseDecision::Busy as i32);
    assert_eq!(resp.transfer, 7u64.to_be_bytes().to_vec());

    let acl = v1::Frame {
        message: Some(Message::AclWant(v1::AclWant {
            folder: vec![1],
            heads: vec![],
        })),
    };
    client.send(acl.clone()).await.unwrap();
    server.close("done").await;
    assert!(
        matches!(client.next_inbound().await, Some(v1::Frame { message: Some(Message::Close(c)) }) if c.reason == "done")
    );
    assert!(client.next_inbound().await.is_none());
    assert!(matches!(
        client.request(request("x")).await,
        Err(NetError::Closed(_))
    ));
}

// verifies REQ-NET-001
#[tokio::test]
async fn oversized_frame_disconnects_the_sender() {
    let (a, b) = (node(1).await, node(2).await);
    let (ca, cb) = connect_pair(&a, &b).await;
    let (dialed, accepted) = tokio::join!(Session::dial(ca, hello("a")), async {
        let (mut send, mut recv) = cb.accept_bi().await.unwrap();
        let first = read_frame(&mut recv).await.unwrap().unwrap();
        assert!(matches!(first.message, Some(Message::Hello(_))));
        write_frame(
            &mut send,
            &v1::Frame {
                message: Some(Message::Hello(hello("raw"))),
            },
        )
        .await
        .unwrap();
        (send, recv)
    });
    let (session, _) = dialed.unwrap();
    let (mut raw_send, _raw_recv) = accepted;
    let too_big = (plaza_proto::frame::MAX_FRAME_LEN + 1).to_be_bytes();
    tokio::io::AsyncWriteExt::write_all(&mut raw_send, &too_big)
        .await
        .unwrap();
    assert!(session.next_inbound().await.is_none());
    let err = session.request(request("x")).await.unwrap_err();
    assert!(
        matches!(err, NetError::Closed(ref why) if why.contains("oversized")),
        "{err}"
    );
}

// verifies REQ-SEC-001
#[tokio::test]
async fn connecting_with_the_wrong_device_id_fails() {
    let (a, b) = (node(1).await, node(2).await);
    let hints = loopback(&b).await;
    let err = a.connect(device(9), &hints, ALPN_PXP).await.unwrap_err();
    assert!(
        matches!(err, NetError::Connect { .. } | NetError::Timeout { .. }),
        "{err}"
    );
}

#[tokio::test]
async fn connect_without_any_address_fails() {
    let a = node(1).await;
    let err = a.connect(device(2), &[], ALPN_PXP).await.unwrap_err();
    assert!(matches!(err, NetError::NoAddress(d) if d == device(2)));
}

// verifies REQ-NET-005
#[tokio::test]
async fn pings_keep_an_idle_session_alive_and_silence_kills_it() {
    let (a, b) = (node(1).await, node(2).await);
    let opts = SessionOptions {
        ping_after: Duration::from_millis(100),
        dead_after: Duration::from_millis(600),
        request_timeout: Duration::from_secs(5),
        ..SessionOptions::default()
    };
    let (ca, cb) = connect_pair(&a, &b).await;
    let (dialed, accepted) = tokio::join!(
        Session::dial_with(ca, hello("a"), opts),
        Session::accept_with(cb, hello("b"), opts)
    );
    let ((client, _), (server, _)) = (dialed.unwrap(), accepted.unwrap());
    let (client, server) = (Arc::new(client), Arc::new(server));
    let responder = Arc::clone(&server);
    tokio::spawn(async move {
        while let Some(frame) = responder.next_inbound().await {
            if let Some(Message::Request(req)) = frame.message {
                let reply = v1::Response {
                    id: req.id,
                    ..Default::default()
                };
                responder
                    .send(v1::Frame {
                        message: Some(Message::Response(reply)),
                    })
                    .await
                    .unwrap();
            }
        }
    });
    tokio::time::sleep(Duration::from_millis(1500)).await;
    client.request(request("still-alive")).await.unwrap();

    let (c, d) = (node(3).await, node(4).await);
    let (cc, cd) = connect_pair(&c, &d).await;
    let (dialed, silent) = tokio::join!(Session::dial_with(cc, hello("c"), opts), async {
        let (mut send, mut recv) = cd.accept_bi().await.unwrap();
        read_frame(&mut recv).await.unwrap().unwrap();
        write_frame(
            &mut send,
            &v1::Frame {
                message: Some(Message::Hello(hello("silent"))),
            },
        )
        .await
        .unwrap();
        (send, recv)
    });
    let (session, _) = dialed.unwrap();
    let _keep_open = silent;
    assert!(session.next_inbound().await.is_none());
    let err = session.request(request("x")).await.unwrap_err();
    assert!(
        matches!(err, NetError::Closed(ref why) if why.contains("dead-peer")),
        "{err}"
    );
}

#[tokio::test]
async fn unanswered_request_times_out() {
    let (a, b) = (node(1).await, node(2).await);
    let opts = SessionOptions {
        request_timeout: Duration::from_millis(300),
        ..SessionOptions::default()
    };
    let (ca, cb) = connect_pair(&a, &b).await;
    let (dialed, accepted) = tokio::join!(
        Session::dial_with(ca, hello("a"), opts),
        Session::accept_with(cb, hello("b"), opts)
    );
    let ((client, _), (_server, _)) = (dialed.unwrap(), accepted.unwrap());
    let err = client.request(request("nobody-answers")).await.unwrap_err();
    assert!(matches!(err, NetError::RequestTimeout { .. }), "{err}");
}

#[tokio::test]
async fn connection_loss_fails_pending_calls_with_a_named_error() {
    let (client, server, _nets) = session_pair().await;
    let pending = {
        let client = Arc::clone(&client);
        tokio::spawn(async move { client.request(request("lost")).await })
    };
    tokio::time::sleep(Duration::from_millis(100)).await;
    drop(server);
    let err = pending.await.unwrap().unwrap_err();
    assert!(matches!(err, NetError::Closed(_)), "{err}");
}
