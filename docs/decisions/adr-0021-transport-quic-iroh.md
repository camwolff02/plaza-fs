<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# ADR-0021: Transport: QUIC with raw public keys via iroh

Status: accepted. Date: 2026-12-22. Decided by: agent (design).

## Context

Peers need an encrypted, authenticated link that works across NATs, without a central service they cannot turn off.

## Decision

- Transport is QUIC with TLS 1.3 raw public keys, through iroh. The peer's device key is its identity.
- Relays are visible in the config and can be disabled.
- The iroh n0 discovery service is not used.
- Plaza has its own local and global discovery (`spec/discovery-v1.md`).
- A libp2p adapter is possible later behind the same trait.

## Consequences

- No hidden default server exists. This serves the no-telemetry rule.
- A user behind a hard NAT needs a relay that the user configures.
- The iroh version is pinned and reviewed on each upgrade.

Serves: REQ-NET-001..005, REQ-FLT-004
