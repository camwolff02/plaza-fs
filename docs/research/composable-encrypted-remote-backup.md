---
type: Research Finding
title: "Composable encrypted remote backup targets"
description: "How encrypted immutable objects, storage-only authority, and retention leases form a remote buddy-backup design without granting content access."
tags: [research, backup, storage, encryption, capabilities]
status: stable
generated: { by: codex/gpt-5, at: "2026-12-15T00:00:00Z" }
stale_after: "2027-06-15T00:00:00Z"
sources:
  - id: tahoe-architecture
    resource: https://tahoe-lafs.readthedocs.io/en/stable/architecture.html
    title: "Tahoe-LAFS Architecture"
  - id: restic-design
    resource: https://restic.readthedocs.io/en/v0.18.0/design.html
    title: "restic design and threat model"
---

# Summary

Tahoe-LAFS clients encrypt data before storing shares on storage servers, and its repair capability excludes the decryption key.[^tahoe-architecture]
Its storage-server leases let clients request retention while allowing a server to remove shares whose leases expire when garbage collection is enabled.[^tahoe-architecture]
restic documents that encrypted and authenticated storage protects confidentiality and detects modification, but does not stop a storage operator from deleting backup data.[^restic-design]

# Details

Tahoe-LAFS splits file segments into encoded shares, stores a share on each chosen server, and requires only a configured subset of shares to reconstruct a segment.[^tahoe-architecture]
It uses authenticated ciphertext and records the key material required to decrypt in the file capability.[^tahoe-architecture]
Its repair capability can locate and regenerate missing ciphertext shares without including the decryption key.[^tahoe-architecture]
The Tahoe-LAFS documentation describes leases as a client-maintained retention signal and says a server may delete shares after all leases expire when garbage collection is enabled.[^tahoe-architecture]
restic's threat model says that a party with write access to storage can delete or manipulate backup data, impairing recovery even though tampering is detected during decryption.[^restic-design]
It also states that securely revoking a leaked repository key requires re-encrypting the repository under its documented key design.[^restic-design]

# Implications for Plaza FS

Analysis: A designated remote peer is a first-class replica target, not a member of the content scope. The core composes this from four primitives: immutable encrypted objects, a signed storage grant naming an allowed target and quota or retention policy, an append-only replica receipt, and a restore capability held by the data owner or an authorized reader.

Analysis: "Buddy backup" is the user-facing composition of a storage grant to a friend's device plus encrypted object replication and receipt verification. The friend receives object-placement authority and ciphertext only, not a read, write, or membership capability. A frontend can call this buddy backup, off-site replica, or scheduled backup without changing the backend.

Analysis: Replica receipts confirm that a peer accepted named ciphertext objects at a point in time; they do not prove continued retention or protect against deletion. A backup policy therefore needs explicit freshness checks, retention leases, and at least one independently verified restore path. Erasure coding is an optional later placement strategy, not part of the initial primitive set.

# Verdict

Verdict: **adapt** encrypted immutable objects, storage-only authority, retention signaling, and restore verification; **inspire** from repair capability separation; **defer** erasure coding, quota negotiation, and an append-only enforcement mechanism.

# See also

* [Capability governance and future-access revocation](capability-governance-and-revocation.md) - separated read, write, management, and storage authority.
* [Content-addressed storage](content-addressed-storage.md) - immutable block and manifest model.

[^tahoe-architecture]: Tahoe-LAFS Architecture, <https://tahoe-lafs.readthedocs.io/en/stable/architecture.html>
[^restic-design]: restic design and threat model, <https://restic.readthedocs.io/en/v0.18.0/design.html>
