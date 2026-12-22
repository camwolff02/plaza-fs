// SPDX-License-Identifier: AGPL-3.0-only
//! Conversion between address strings and iroh endpoint addresses.

use std::net::SocketAddr;

use iroh::{Endpoint, EndpointAddr, EndpointId, RelayUrl};
use plaza_proto::ids::DeviceId;

use crate::error::{NetError, Result};

const RELAY_PREFIX: &str = "relay:";

/// Builds the dial address for `device` from `hints`; unusable hints are skipped.
pub(crate) fn endpoint_addr(device: DeviceId, hints: &[String]) -> Result<EndpointAddr> {
    let id = EndpointId::from_bytes(device.as_bytes()).map_err(|e| NetError::Connect {
        device,
        reason: format!("not a valid public key: {e}"),
    })?;
    let mut addr = EndpointAddr::new(id);
    for hint in hints {
        if let Some(url) = hint.strip_prefix(RELAY_PREFIX) {
            match url.parse::<RelayUrl>() {
                Ok(url) => addr = addr.with_relay_url(url),
                Err(e) => tracing::debug!(error = %e, "skipping bad relay hint"),
            }
        } else {
            match hint.parse::<SocketAddr>() {
                Ok(ip) if !ip.ip().is_unspecified() && ip.port() != 0 => {
                    addr = addr.with_ip_addr(ip)
                }
                Ok(_) | Err(_) => tracing::debug!("skipping unusable address hint"),
            }
        }
    }
    Ok(addr)
}

/// The address strings of `endpoint`: `ip:port` first, then `relay:<url>`.
pub(crate) fn local_addresses(endpoint: &Endpoint) -> Vec<String> {
    let addr = endpoint.addr();
    let mut out: Vec<String> = addr.ip_addrs().map(ToString::to_string).collect();
    out.extend(addr.relay_urls().map(|u| format!("{RELAY_PREFIX}{u}")));
    out
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::indexing_slicing,
        clippy::panic
    )]
    use super::*;

    #[test]
    fn parses_ip_and_relay_and_skips_junk() {
        let key = iroh::SecretKey::from_bytes(&[5; 32]).public();
        let device = DeviceId::new(*key.as_bytes());
        let hints = vec![
            "192.0.2.1:4000".to_string(),
            "relay:https://relay.example.org".to_string(),
            "0.0.0.0:4000".to_string(),
            "garbage".to_string(),
            "relay:::".to_string(),
        ];
        let addr = endpoint_addr(device, &hints).unwrap();
        assert_eq!(addr.ip_addrs().count(), 1);
        assert_eq!(addr.relay_urls().count(), 1);
        assert_eq!(addr.id, key);
    }
}
