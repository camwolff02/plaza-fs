<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Connectivity and discovery (NET)

## REQ-NET-001: Encrypted transport
- Statement: All peer traffic uses QUIC with TLS 1.3, and the transport identity is the device key.
- Source: ADR-0005; docs/research/iroh-internet-connectivity.md.
- Durability: fluid
- Verify: test
- Status: implemented

## REQ-NET-002: Works across NAT without setup
- Statement: Two devices behind NAT connect without port forwarding, VPN or account, through hole punching or a relay that sees only ciphertext, and the relay can be configured or disabled.
- Source: ADR-0005, ADR-0009.
- Durability: accepted
- Verify: demonstration
- Status: implemented

## REQ-NET-003: Local discovery
- Statement: Devices on the same LAN learn each other's addresses from signed multicast announcements, and an announcement with a bad signature is ignored.
- Source: Syncthing Local Discovery Protocol v4.
- Durability: fluid
- Verify: test
- Status: implemented

## REQ-NET-004: Optional global discovery
- Statement: A node can publish its addresses to, and look up peers from, user-configured discovery servers that accept only announcements signed by the announced device.
- Source: Syncthing Global Discovery v3.
- Durability: fluid
- Verify: test
- Status: implemented

## REQ-NET-005: Reconnect
- Statement: A node retries connecting to known member devices with back-off, and reconnects within 60 seconds after a peer becomes reachable again.
- Source: Syncthing behavior; prototype was one-shot.
- Durability: fluid
- Verify: test
- Status: implemented
