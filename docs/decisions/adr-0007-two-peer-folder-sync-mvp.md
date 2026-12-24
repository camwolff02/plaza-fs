<!-- SPDX-License-Identifier: CC-BY-4.0 -->
---
type: Decision
title: "ADR-0007: Two-peer encrypted folder-sync MVP"
description: "A deliberately narrow vertical slice from local folders through Iroh peer transfer, conflict preservation, and CLI control."
tags: [decision, mvp, sync, filesystem, iroh, security]
status: "superseded by ADR-0011..0013"
generated: { by: codex/gpt-5, at: "2026-12-17T02:34:00Z" }
sources:
  - id: srs
    resource: ../requirements/srs.md
    title: "Software Requirements Specification: Plaza FS"
  - id: protocol
    resource: ../protocol/v1.md
    title: "Plaza Protocol v1"
  - id: architecture
    resource: adr-0005-linux-core-and-iroh-quic.md
    title: "ADR-0005: Linux core daemon and Iroh-backed QUIC"
  - id: governance
    resource: adr-0006-scoped-capabilities-and-replica-targets.md
    title: "ADR-0006: Scoped capabilities and encrypted replica targets"
---

# ADR-0007: Two-peer encrypted folder-sync MVP

Status: accepted for the MVP. Date: 2026-12-17. Decision-makers: project owner and
implementation team.

Superseded by: [ADR-0011](adr-0011-wire-format-protobuf.md), [ADR-0012](adr-0012-personas-and-acl-log.md) and [ADR-0013](adr-0013-single-writer-write-leases.md).

## Context and problem

The current core persists capability and version metadata but does not transfer filesystem bytes
or connect peers. The SRS requires peer synchronization, conflict preservation, a local daemon
boundary, and QUIC transport.[^srs] Plaza Protocol v1 already defines an authorization-aware
application protocol above authenticated QUIC.[^protocol] ADR-0005 selects Iroh as the initial
transport adapter and keeps it separate from Plaza authorization.[^architecture]

The first usable milestone must exercise the complete path without pretending to solve all
sharing, recovery, storage-replica, or multi-device problems.

## Decision outcome

The MVP is a manual, two-peer, bidirectional folder synchronizer for Linux. Its supported user
story is: two people or two devices exchange each other's Iroh node addresses out of band,
explicitly allow the other device for one repository, run a receiving daemon, and synchronize
one configured folder.

### Identity and pairing

Iroh's persistent endpoint key is the MVP device identity. The daemon stores its public node
identifier alongside a local repository configuration. A peer is accepted only when its
authenticated Iroh identity is in that configuration and is associated with the same repository
identifier. A manually exchanged node address is connectivity information, not authority.

The MVP has no clickable invitation import, automatic discovery, relay configuration UI, trust
attestations, or membership changes over the network. Its allowlist is a temporary concrete
realization of an existing read/write grant. Dynamic grants, signatures, epochs, and scoped
file sharing remain protocol work after the vertical slice.

### Content protection and object identity

Iroh's QUIC connection provides authenticated encryption for bytes in flight. The peer daemon
stores synchronized working-tree files in plaintext, like a normal local folder, and each member
can read files for which it has been manually authorized. Relay nodes only carry the QUIC
ciphertext.

The MVP deliberately does not claim encrypted-at-rest objects, recipient-specific key wrapping,
or storage-only replicas. Those are requirements of the target protocol and must be added before
calling the sharing implementation secure for untrusted storage peers.[^governance] Object
identities are BLAKE3 digests of plaintext regular-file bytes, represented in lower-case
hexadecimal. They are transfer and reconciliation integrity checks, not secrecy-preserving
identifiers.

### Folder snapshot and reconciliation

Each synchronization builds a deterministic snapshot of one configured root: normalized relative
path, BLAKE3 content identifier, byte length, and modification time for each regular file.
`.plaza/` is excluded. The MVP rejects paths escaping the root, symlinks, special files,
directories-as-content, files larger than the configured transfer limit, and names not
representable as normalized UTF-8 relative paths.

Each side persists the last mutually acknowledged snapshot. Reconciliation is per path:

| Local change since base | Remote change since base | Action |
|---|---|---|
| no | no | no transfer |
| no | yes | atomically install the remote file |
| yes | no | send the local file |
| yes, same digest | yes, same digest | no transfer |
| yes, different digest | yes, different digest | keep the local file and install the remote file as a conflict copy |

A conflict copy is placed alongside the requested path as
`<name>.plaza-conflict-<remote-device-short-id>-<digest-prefix>`. It is never silently
overwritten. Deletion propagation, rename detection, metadata synchronization, sparse files,
permissions, and symlinks are excluded from the MVP. A received file is written under `.plaza`
and atomically renamed only after its digest and size verify.

### Session and wire profile

The `plaza-fs/1` application handshake opens one Iroh QUIC bidirectional stream, binds the
authenticated Iroh public key to the claimed device identifier, confirms repository identity,
and rejects unknown peers. The two sides then exchange bounded snapshots, request missing file
content by digest and path, and acknowledge the final snapshot. The implementation may use a
small versioned JSON frame profile for this MVP while preserving message types and authorization
semantics from Protocol v1. Canonical CBOR compatibility is deferred until the peer protocol is
otherwise stable.

Every request has a maximum frame size, maximum file size, and bounded concurrent transfers.
The first implementation uses one request/response stream per transfer and returns a machine
readable failure to the initiating CLI. It reports whether Iroh used a direct or relayed path
when the adapter can determine it.

The implemented JSON profile limits a file to 256 KiB and an encoded request or response to
1 MiB. This is a deliberate demonstrator bound, not a transfer architecture. Chunked streaming
objects are required before increasing the supported file size.

### CLI and acceptance tests

The MVP commands are:

```text
plaza init <state-dir> <repository-id> <folder>
plaza identity <state-dir>
plaza peer-add <state-dir> <peer-node-address>
plaza serve <state-dir>
plaza sync <state-dir> <peer-node-address>
plaza status <state-dir>
```

`serve` holds the receiver endpoint open and prints its node address. `sync` performs one
bidirectional reconciliation and exits with transfer and path results. The implementation proves
the MVP with a two-daemon integration test that synchronizes a newly created file in each
direction, preserves a conflicting concurrent edit, rejects an unpaired peer, and detects a
corrupted transfer.

## Consequences

* A user can test Internet-capable, direct-or-relay, device-to-device folder synchronization
  without a mesh VPN or inbound firewall rule, subject to Iroh connectivity.
* The vertical slice is honest about its security boundary: encrypted transport, trusted
  endpoints, plaintext working trees, and no storage-only encryption yet.
* Existing grants and epochs remain the future authority model, but the initial transport
  allowlist intentionally does not claim complete grant enforcement.
* The implementation creates seams for a production object store and wire codec without
  blocking a usable two-peer command-line demonstration.
* `plaza_fs::mvp` exposes the bounded sync workflow to a native macOS or Android shell without
  requiring that shell to invoke the Linux-oriented CLI. The shell owns lifecycle, storage
  permission, and background-work policy.

[^srs]: [Software Requirements Specification: Plaza FS](../requirements/srs.md)
[^protocol]: [Plaza Protocol v1](../protocol/v1.md)
[^architecture]: [ADR-0005: Linux core daemon and Iroh-backed QUIC](adr-0005-linux-core-and-iroh-quic.md)
[^governance]: [ADR-0006: Scoped capabilities and encrypted replica targets](adr-0006-scoped-capabilities-and-replica-targets.md)
