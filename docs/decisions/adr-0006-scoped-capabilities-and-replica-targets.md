<!-- SPDX-License-Identifier: CC-BY-4.0 -->
---
type: Decision
title: "ADR-0006: Scoped capabilities and encrypted replica targets"
description: "Plaza models sharing and backup as scoped least-authority grants, key epochs, and storage-only replica targets."
tags: [decision, sharing, capabilities, backup, revocation, governance]
status: stable
generated: { by: codex/gpt-5, at: "2026-12-15T00:00:00Z" }
sources:
  - id: srs
    resource: ../requirements/srs.md
    title: "Software Requirements Specification: Plaza FS"
  - id: governance
    resource: ../research/capability-governance-and-revocation.md
    title: "Capability governance and future-access revocation"
  - id: backup
    resource: ../research/composable-encrypted-remote-backup.md
    title: "Composable encrypted remote backup targets"
  - id: transport
    resource: ../research/decentralized-transport-comparison.md
    title: "Decentralized transport comparison: Iroh and libp2p"
---

# ADR-0006: Scoped capabilities and encrypted replica targets

Status: accepted for the prototype. Date: 2026-12-15. Decision-makers: project owner
(feature direction) and implementation team.

## Context and problem

Plaza must make an individual file as shareable as a whole collection, allow groups to form,
change, branch, and dissolve without a permanent global administrator, prevent removed members
from decrypting future content, and support off-site backup to a friend's device that need not
share the data.[^srs][^governance][^backup]

## Decision outcome

The core has four authority primitives: `read`, `write`, `manage`, and `store`. Every grant is
signed and explicitly targets either one file or a collection. A grant does not imply any other
authority.

Collections have an explicit policy that authorizes proposals and commits. The policy may name
one steward, multiple equal co-stewards, a threshold, or a terminal dissolved state. The
cryptographic record is therefore independent of the frontend's presentation of ownership or
group management.

Each scope has a monotonic content-key epoch. A commit that removes read or write authority
advances the epoch and distributes fresh key wrapping only to the remaining authorized
identities. Earlier objects remain readable to recipients who already acquired their keys or
plaintext; the UI and API must not imply otherwise.

A remote backup target is a storage grant plus encrypted immutable object transfer, signed
replica receipts, and a retention or freshness policy. A storage peer receives neither a read
grant nor a content-decryption key. "Buddy backup" is a frontend label for that composition,
not a separate backend feature.

The peer transport remains a `PeerTransport` adapter. Iroh is the initial implementation; a
libp2p spike will implement the same contract before a production transport commitment.[^transport]

## Consequences

* File sharing and collection sharing use one authorization model.
* A policy can make membership genuinely plural, but conflict and threshold details must be
  unambiguous in a future canonical policy format.
* Re-encryption applies to newly committed objects after removal; historical copies are an
  explicit non-goal of revocation.
* Backup availability requires active verification because a valid receipt cannot guarantee a
  peer will retain data indefinitely.
* The current in-memory owner/viewer prototype no longer matches the target authorization
  model and must be replaced behind a compatibility-breaking core API change.

[^srs]: [Software Requirements Specification: Plaza FS](../requirements/srs.md)
[^governance]: [Capability governance and future-access revocation](../research/capability-governance-and-revocation.md)
[^backup]: [Composable encrypted remote backup targets](../research/composable-encrypted-remote-backup.md)
[^transport]: [Decentralized transport comparison: Iroh and libp2p](../research/decentralized-transport-comparison.md)
