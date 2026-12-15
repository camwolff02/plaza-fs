---
type: Research Finding
title: "Networking and NAT traversal: direct first, relay fallback"
description: "How discovery, candidate-based connectivity checks, relays, and QUIC address distinct peer-to-peer networking concerns."
tags: [research, networking, nat, relay, discovery, quic]
status: stable
generated: { by: codex/gpt-5, at: "2026-12-14T00:00:00Z" }
stale_after: "2027-06-14T00:00:00Z"
sources:
  - id: syncthing-relay
    resource: https://docs.syncthing.net/users/relaying.html
    title: "Syncthing Relaying"
  - id: ice
    resource: https://datatracker.ietf.org/doc/html/rfc8445
    title: "RFC 8445: Interactive Connectivity Establishment"
  - id: quic
    resource: https://www.rfc-editor.org/rfc/rfc9000.html
    title: "RFC 9000: QUIC"
  - id: syncthing-discovery
    resource: https://docs.syncthing.net/specs/localdisco-v4.html
    title: "Syncthing Local Discovery Protocol v4"
---

# Summary

Syncthing uses relays only when it cannot establish a direct device connection, trading
connectivity for lower transfer rates.[^syncthing-relay]
ICE exchanges multiple candidate addresses and ports, then tests candidate pairs with STUN;
it can obtain relay candidates through TURN.[^ice]
QUIC provides encrypted, flow-controlled streams and supports network-path migration over
UDP.[^quic]

# Details

ICE distinguishes host, server-reflexive, peer-reflexive, and relayed candidates.[^ice]
It requires a controlling agent to nominate one successful candidate pair for each data-stream
component, making path selection a defined protocol phase rather than a one-shot guess.[^ice]
Syncthing's local discovery protocol periodically sends UDP announcements and retains observed
announcements, which provides a separate local-LAN discovery mechanism.[^syncthing-discovery]

Syncthing documents relay traffic as a fallback when direct connectivity is impossible and
states that relay transfers are much slower than direct transfers.[^syncthing-relay]
QUIC combines its transport handshake with TLS key negotiation, carries application data in
ordered uni- or bidirectional streams, and applies both stream and connection flow control.[^quic]
QUIC connection identifiers allow an established connection to survive a network-path change,
including a NAT rebinding.[^quic]

# Implications for Plaza FS

Analysis: Adapt a staged connection strategy: discover authenticated device endpoints, attempt
direct paths, use candidate-based traversal when supported, and fall back to a user-selectable
or self-hosted relay. Keep discovery, candidate exchange, relay operation, and encrypted data
transport as separately replaceable protocols. QUIC is a strong transport candidate for mobile
path changes and multiplexed transfers, but its deployment and Rust ecosystem fit need later
validation before selection. Relay operators must not receive content keys, and the metadata
they can observe belongs in the future threat model.

# Verdict

Verdict: **adapt** direct-first connectivity with relay fallback, **inspire** from ICE's
candidate model, and **evaluate** QUIC versus a simpler TLS-over-TCP transport during design.

# See also

* [Sync architectures](sync-architectures.md) - discovery and peer sync behavior.
* [Crypto and key management](crypto-key-management.md) - transport identity and content keys.

[^syncthing-relay]: Syncthing Relaying, <https://docs.syncthing.net/users/relaying.html>
[^ice]: RFC 8445: Interactive Connectivity Establishment, <https://datatracker.ietf.org/doc/html/rfc8445>
[^quic]: RFC 9000: QUIC, <https://www.rfc-editor.org/rfc/rfc9000.html>
[^syncthing-discovery]: Syncthing Local Discovery Protocol v4, <https://docs.syncthing.net/specs/localdisco-v4.html>
