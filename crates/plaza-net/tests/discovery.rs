// SPDX-License-Identifier: AGPL-3.0-only
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::arithmetic_side_effects
)]

mod common;

use std::net::SocketAddr;
use std::sync::Arc;

use common::{device, eventually, hello};
use plaza_discovery::{State, serve};
use plaza_net::discovery::global;
use plaza_net::discovery::local::{AddressSource, LocalDiscovery, encode_packet};
use plaza_net::pxp::Session;
use plaza_net::{ALPN_PXP, Net, NetConfig, RelayChoice};
use plaza_proto::ids::DeviceId;
use plaza_proto::keys::SecretKey;
use plaza_proto::sign::{self, Context};
use plaza_proto::v1;
use tokio::net::{TcpListener, UdpSocket};

const ADDR: &str = "192.0.2.7:4000";

fn key(seed: u8) -> SecretKey {
    SecretKey::from_seed([seed; 32])
}

fn source(addr: &'static str) -> AddressSource {
    Arc::new(move || vec![addr.to_string()])
}

fn loopback(port: u16) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], port))
}

fn announcement(device: &SecretKey) -> v1::Announcement {
    v1::Announcement {
        device: device.public().to_vec(),
        addresses: vec![ADDR.into()],
        instance_id: 1,
        timestamp: now(),
    }
}

fn now() -> i64 {
    i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    )
    .unwrap()
}

async fn send_raw(to: u16, packet: &[u8]) {
    let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    socket.send_to(packet, loopback(to)).await.unwrap();
}

async fn server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(serve(listener, State::new()));
    url
}

// verifies REQ-NET-003
#[tokio::test]
async fn announcements_cross_between_two_ports() {
    let (ka, kb) = (key(1), key(2));
    let a = LocalDiscovery::start_with_targets(&ka, 0, source("192.0.2.1:1111"), vec![]).unwrap();
    let b = LocalDiscovery::start_with_targets(&kb, 0, source("192.0.2.2:2222"), vec![]).unwrap();
    assert_ne!(a.port(), b.port());
    a.add_target(loopback(b.port()));
    b.add_target(loopback(a.port()));
    a.announce_now();
    b.announce_now();
    let (da, db) = (DeviceId::new(ka.public()), DeviceId::new(kb.public()));
    eventually("a learns b", || async {
        a.lookup(&db) == vec!["192.0.2.2:2222".to_string()]
    })
    .await;
    eventually("b learns a", || async {
        b.lookup(&da) == vec!["192.0.2.1:1111".to_string()]
    })
    .await;
}

// verifies REQ-NET-003
#[tokio::test]
async fn tampered_and_misattributed_packets_are_ignored() {
    let (victim, attacker, honest) = (key(3), key(4), key(5));
    let b =
        LocalDiscovery::start_with_targets(&key(2), 0, source("192.0.2.2:2222"), vec![]).unwrap();

    let mut tampered = sign::sign_message(Context::Announce, &victim, &announcement(&victim));
    let last = tampered.body.len() - 1;
    tampered.body[last] ^= 1;
    send_raw(b.port(), &encode_packet(&tampered)).await;
    let forged = sign::sign_message(Context::Announce, &attacker, &announcement(&victim));
    send_raw(b.port(), &encode_packet(&forged)).await;
    eventually("both bad packets counted", || async { b.rejected() == 2 }).await;

    let good = sign::sign_message(Context::Announce, &honest, &announcement(&honest));
    send_raw(b.port(), &encode_packet(&good)).await;
    let honest_id = DeviceId::new(honest.public());
    eventually("good packet cached", || async {
        !b.lookup(&honest_id).is_empty()
    })
    .await;
    assert!(b.lookup(&DeviceId::new(victim.public())).is_empty());
    assert_eq!(b.rejected(), 2);
}

// verifies REQ-NET-003
#[tokio::test]
async fn net_connects_using_local_discovery_alone() {
    let (mut cfg_a, mut cfg_b) = (NetConfig::new(key(1)), NetConfig::new(key(2)));
    for cfg in [&mut cfg_a, &mut cfg_b] {
        cfg.relay = RelayChoice::Disabled;
        cfg.discovery_port = 0;
    }
    let (a, b) = (
        Net::bind(cfg_a).await.unwrap(),
        Net::bind(cfg_b).await.unwrap(),
    );
    let (da, db) = (a.local_discovery().unwrap(), b.local_discovery().unwrap());
    da.add_target(loopback(db.port()));
    db.add_target(loopback(da.port()));
    da.announce_now();
    let b_id = b.device_id();
    eventually("a learns b's addresses", || async {
        !da.lookup(&b_id).is_empty()
    })
    .await;
    let accepted = tokio::spawn({
        let b = b.clone();
        async move { b.accept().await }
    });
    let conn = a.connect(b.device_id(), &[], ALPN_PXP).await;
    assert_eq!(conn.unwrap().remote(), b.device_id());
    assert_eq!(accepted.await.unwrap().unwrap().remote, a.device_id());
}

// verifies REQ-NET-004
#[tokio::test]
async fn global_announce_lookup_and_connect_by_id_only() {
    let url = server().await;
    assert!(global::lookup(&url, device(1)).await.unwrap().is_empty());
    let addresses = vec![ADDR.to_string()];
    global::announce(&url, &key(7), &addresses).await.unwrap();
    assert_eq!(global::lookup(&url, device(7)).await.unwrap(), addresses);

    let mut cfg = NetConfig::new(key(3));
    cfg.relay = RelayChoice::Disabled;
    cfg.local_discovery = false;
    cfg.discovery_servers = vec![url.clone()];
    let c = Net::bind(cfg).await.unwrap();
    eventually("node announces itself", || async {
        !global::lookup(&url, c.device_id())
            .await
            .unwrap()
            .is_empty()
    })
    .await;
    assert_eq!(
        global::lookup(&url, c.device_id()).await.unwrap(),
        c.addresses()
    );

    let mut cfg = NetConfig::new(key(4));
    cfg.relay = RelayChoice::Disabled;
    cfg.local_discovery = false;
    cfg.discovery_servers = vec![url];
    let d = Net::bind(cfg).await.unwrap();
    let accepted = tokio::spawn({
        let c = c.clone();
        async move { c.accept().await }
    });
    let conn = d.connect(c.device_id(), &[], ALPN_PXP).await.unwrap();
    assert_eq!(conn.remote(), c.device_id());
    let incoming = accepted.await.unwrap().unwrap();
    let (dialed, accepted) = tokio::join!(
        Session::dial(conn, hello("d")),
        Session::accept(incoming.connection, hello("c"))
    );
    dialed.unwrap();
    accepted.unwrap();
}
