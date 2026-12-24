// SPDX-License-Identifier: AGPL-3.0-only
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::future::Future;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use plaza_net::{Net, NetConfig, RelayChoice};
use plaza_proto::ids::DeviceId;
use plaza_proto::keys::SecretKey;
use plaza_proto::v1;

pub const WAIT: Duration = Duration::from_secs(15);

pub fn hello(name: &str) -> v1::Hello {
    v1::Hello {
        device_name: name.to_string(),
        client_name: "test".into(),
        ..Default::default()
    }
}

pub async fn node(seed: u8) -> Net {
    let mut cfg = NetConfig::new(SecretKey::from_seed([seed; 32]));
    cfg.relay = RelayChoice::Disabled;
    cfg.local_discovery = false;
    Net::bind(cfg).await.unwrap()
}

pub fn device(seed: u8) -> DeviceId {
    DeviceId::new(SecretKey::from_seed([seed; 32]).public())
}

/// A loopback dial string for `net`, built from the port of its first direct IPv4 address.
pub async fn loopback(net: &Net) -> Vec<String> {
    let deadline = Instant::now() + WAIT;
    loop {
        let port = net
            .addresses()
            .iter()
            .filter_map(|a| a.parse::<SocketAddr>().ok())
            .find(SocketAddr::is_ipv4)
            .map(|a| a.port());
        if let Some(port) = port {
            return vec![format!("127.0.0.1:{port}")];
        }
        assert!(
            Instant::now() < deadline,
            "node never reported a direct IPv4 address"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Dials `b` from `a` and returns both ends of the connection.
pub async fn connect_pair(a: &Net, b: &Net) -> (plaza_net::Connection, plaza_net::Connection) {
    let hints = loopback(b).await;
    let (dialed, accepted) = tokio::join!(
        a.connect(b.device_id(), &hints, plaza_net::ALPN_PXP),
        b.accept()
    );
    let dialed = dialed.unwrap();
    let accepted = accepted.expect("incoming connection");
    assert_eq!(accepted.remote, a.device_id());
    (dialed, accepted.connection)
}

pub async fn eventually<F, Fut>(what: &str, mut check: F)
where
    F: FnMut() -> Fut,
    Fut: Future<Output = bool>,
{
    let deadline = Instant::now() + WAIT;
    while Instant::now() < deadline {
        if check().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("did not happen within {WAIT:?}: {what}");
}
