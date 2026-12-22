<!-- SPDX-License-Identifier: CC-BY-4.0 -->
---
type: Decision
title: "ADR-0005: Linux core daemon and Iroh-backed QUIC"
description: "The initial architecture: a frontend-independent Rust core, Linux daemon, local API, and Iroh transport beneath a Plaza authorization protocol."
tags: [decision, architecture, linux, quic, iroh, prototype]
status: stable
generated: { by: codex/gpt-5, at: "2026-12-15T00:00:00Z" }
sources:
  - id: srs
    resource: ../requirements/srs.md
    title: "Software Requirements Specification: Plaza FS"
  - id: iroh-research
    resource: ../research/iroh-internet-connectivity.md
    title: "Iroh for Internet-wide QUIC connectivity"
  - id: scoped-capabilities
    resource: adr-0006-scoped-capabilities-and-replica-targets.md
    title: "ADR-0006: Scoped capabilities and encrypted replica targets"
---

# ADR-0005: Linux core daemon and Iroh-backed QUIC

Status: accepted for the prototype. Date: 2026-12-14. Decision-makers: project owner
(implementation authorization) and implementation team.

## Context and problem

Plaza FS needs a Linux-first core that can outlive and serve multiple frontends, synchronize
over the public Internet without manual firewall changes, and enforce Plaza sharing semantics.
The requirements mandate QUIC while retaining operator control of relay and
discovery infrastructure.[^srs]

## Decision outcome

The prototype has four replaceable layers:

1. **Core library**: deterministic repository, manifest, version, capability-grant, and
   authorization operations. It has no socket or GUI dependency.
2. **Daemon adapter**: owns local persistence, filesystem scanning, transport scheduling, and
   exposes the core through a local API.
3. **Plaza Protocol v1**: application handshake and messages for repository membership,
   manifests, blocks, and invitations. It runs on a QUIC connection with the
   `plaza-fs/1` ALPN.
4. **Iroh adapter**: supplies endpoint identity, address lookup, NAT traversal, direct QUIC
   paths, and relay fallback. Plaza validates membership and role after Iroh authenticates the
   transport peer.[^iroh-research]

Repository history is immutable manifests referencing immutable blocks. Scoped sharing,
membership policy, future-access revocation, and encrypted storage replicas are defined by
ADR-0006.[^scoped-capabilities]

## Consequences

* The first prototype can be tested locally without network infrastructure.
* The daemon and each frontend depend on the core API, not the storage representation.
* Iroh is a transport dependency, not Plaza's authorization or sharing protocol.
* A relay may transport encrypted bytes but is never a repository member and never receives
  content keys by virtue of relaying.
* The initial local API is in-process Rust. A Unix-socket RPC boundary is a follow-up once the
  core operations stabilize.
* This decision does not select production database, content encryption, filesystem mounting,
  or relay hosting policy.

[^srs]: [Software Requirements Specification: Plaza FS](../requirements/srs.md)
[^iroh-research]: [Iroh for Internet-wide QUIC connectivity](../research/iroh-internet-connectivity.md)
[^scoped-capabilities]: [ADR-0006: Scoped capabilities and encrypted replica targets](adr-0006-scoped-capabilities-and-replica-targets.md)
