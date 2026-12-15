---
type: Research Finding
title: "Iroh for Internet-wide QUIC connectivity"
description: "Assessment of Iroh's key-addressed QUIC, direct-path traversal, and relay fallback for Plaza FS prototypes."
tags: [research, iroh, quic, nat, relay]
status: stable
generated: { by: codex/gpt-5, at: "2026-12-14T00:00:00Z" }
stale_after: "2027-06-14T00:00:00Z"
sources:
  - id: iroh-repo
    resource: https://github.com/n0-computer/iroh
    title: "n0-computer/iroh"
  - id: iroh-security
    resource: https://docs.iroh.computer/deployment/security-privacy
    title: "Iroh Security & Privacy"
  - id: iroh-relay
    resource: https://github.com/n0-computer/docs.iroh.computer/blob/main/add-a-relay.mdx
    title: "Iroh Add a Relay"
---

# Summary

Iroh is a Rust library that lets applications dial a public-key identity, attempts direct
hole-punched QUIC paths, and falls back to relays when direct connectivity fails.[^iroh-repo]
Its QUIC connections provide authenticated encryption, concurrent streams, and datagrams.[^iroh-repo]
Iroh public relays cannot read relayed content but can observe connection metadata including
endpoint IP addresses, times, and relayed-data volume.[^iroh-security]

# Details

Iroh packages a relay client and server, and its project documentation states that its relay
fallback uses an open ecosystem of public relay servers.[^iroh-repo]
Its deployment guidance says its shared public relays are for development and testing, and
recommends dedicated infrastructure for production control, capacity, uptime, and privacy.[^iroh-relay]
Iroh relay deployments can be configured as multiple stateless relays, with clients failing over
between configured relays.[^iroh-relay]
Iroh's security guidance recommends self-managed infrastructure for production-sensitive use and
states that public relays have no privacy or uptime guarantees.[^iroh-security]

# Implications for Plaza FS

Analysis: Adopt Iroh as the Linux prototype's transport substrate, with a Plaza-specific ALPN
and application authorization layered above Iroh endpoint authentication. It satisfies the
product goal of working across NATs without manual firewall changes or a separately installed
mesh VPN, but does not eliminate infrastructure: a relay and address-discovery service remain
necessary when direct paths cannot be made. The prototype may use Iroh's development relay
configuration only for interoperability experiments. A production requirement must allow a user
or operator to choose self-hosted or managed relay and discovery infrastructure, disclose relay
metadata exposure, and continue safely when only a relay path is available.

# Verdict

Verdict: **adopt for the prototype** and **adapt for production**. Iroh supplies the required
QUIC and NAT-traversal machinery, but Plaza FS must own its authorization protocol, sharing
semantics, relay policy, and production infrastructure choice.

# See also

* [Networking and NAT traversal](networking-nat-traversal.md) - the general direct-first model.
* [Crypto and key management](crypto-key-management.md) - Plaza-level identities and key scope.

[^iroh-repo]: n0-computer/iroh, <https://github.com/n0-computer/iroh>
[^iroh-security]: Iroh Security & Privacy, <https://docs.iroh.computer/deployment/security-privacy>
[^iroh-relay]: Iroh Add a Relay, <https://github.com/n0-computer/docs.iroh.computer/blob/main/add-a-relay.mdx>
