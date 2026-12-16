---
type: Research Finding
title: "Decentralized transport comparison: Iroh and libp2p"
description: "Comparison of Iroh and rust-libp2p for key-addressed QUIC, NAT traversal, relays, discovery, and a replaceable Plaza transport adapter."
tags: [research, networking, transport, quic, iroh, libp2p, nat]
status: stable
generated: { by: codex/gpt-5, at: "2026-12-15T00:00:00Z" }
stale_after: "2027-06-15T00:00:00Z"
sources:
  - id: iroh
    resource: https://github.com/n0-computer/iroh
    title: "n0-computer/iroh"
  - id: iroh-relay
    resource: https://github.com/n0-computer/iroh/blob/main/iroh-relay/README.md
    title: "iroh-relay README"
  - id: libp2p-hole-punching
    resource: https://docs.libp2p.io/concepts/hole-punching
    title: "libp2p Hole Punching"
  - id: libp2p-dcutr
    resource: https://libp2p.io/docs/dcutr/
    title: "libp2p DCUtR"
  - id: rust-libp2p
    resource: https://docs.rs/libp2p/latest/libp2p/
    title: "libp2p Rust crate documentation"
---

# Summary

Iroh is a Rust library that dials endpoints by public key, attempts direct hole punching, and falls back to relays over QUIC.[^iroh]
The Iroh project includes both a relay implementation and a DNS server implementation for endpoint discovery.[^iroh]
libp2p supplies a decentralized hole-punching design using relay reservations and DCUtR coordination, and DCUtR supports both TCP and QUIC connections.[^libp2p-hole-punching][^libp2p-dcutr]

# Details

Iroh states that its QUIC connections provide authenticated encryption, concurrent streams, priorities, and datagrams.[^iroh]
Its relay README documents a local relay configuration and an in-process relay test utility for applications using the Rust library.[^iroh-relay]
The libp2p hole-punching documentation describes reserving a relay address for a peer that cannot accept inbound connections directly.[^libp2p-hole-punching]
Its DCUtR documentation describes a relay-coordinated direct-connection upgrade intended to avoid a centralized signaling server.[^libp2p-dcutr]
The Rust libp2p crate exposes optional components including AutoNAT, DCUtR, Kademlia, relay-related protocols, and QUIC-capable transports.[^rust-libp2p]

# Implications for Plaza FS

Analysis: Both candidates can support the product's direct-first, relay-fallback requirement. Iroh offers a focused Rust API for a key-addressed QUIC application and an accessible self-hosted relay test path. libp2p offers broader composable overlay, discovery, and traversal protocols, but would make Plaza responsible for choosing, configuring, and securing more constituent behaviors.

Analysis: Retain Iroh for the first peer-session prototype, but treat it as one implementation of a `PeerTransport` adapter. The adapter must expose authenticated peer identity, dial or accept, bidirectional streams, datagrams when available, candidate or relay status, and explicit relay or discovery configuration. It must not expose Iroh identities or addresses in Plaza authorization records.

Analysis: Schedule a libp2p adapter spike after the Iroh baseline test exists. Compare same-host relay fallback, peer authorization, endpoint recovery after address change, and operational configuration. The acceptance metric is a behavioral transport contract, not a permanent ecosystem commitment.

# Verdict

Verdict: **adopt Iroh for the prototype**, **evaluate libp2p through the same adapter contract**, and **adapt self-hosted relay and discovery configuration for production**.

# See also

* [Iroh Internet connectivity](iroh-internet-connectivity.md) - Iroh's existing privacy and operations assessment.
* [Networking and NAT traversal](networking-nat-traversal.md) - direct-first and relay-fallback model.

[^iroh]: n0-computer/iroh, <https://github.com/n0-computer/iroh>
[^iroh-relay]: iroh-relay README, <https://github.com/n0-computer/iroh/blob/main/iroh-relay/README.md>
[^libp2p-hole-punching]: libp2p Hole Punching, <https://docs.libp2p.io/concepts/hole-punching>
[^libp2p-dcutr]: libp2p DCUtR, <https://libp2p.io/docs/dcutr/>
[^rust-libp2p]: libp2p Rust crate documentation, <https://docs.rs/libp2p/latest/libp2p/>
