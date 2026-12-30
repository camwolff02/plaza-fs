---
type: Research Finding
title: Syncthing alignment and divergence
description: Which Syncthing features Plaza adopts, which it rules out, and which it lacks without a decision; read before proposing a Syncthing feature for Plaza.
tags: [research, syncthing, scope]
status: stable
generated: { by: claude-code/opus-5.5, at: "2026-12-30T01:30:00Z" }
stale_after: "2027-06-29T00:00:00Z"
sources:
  - id: st-security
    resource: https://raw.githubusercontent.com/syncthing/docs/main/users/security.rst
    title: "Syncthing docs: Security Principles"
  - id: st-versioning
    resource: https://raw.githubusercontent.com/syncthing/docs/main/users/versioning.rst
    title: "Syncthing docs: File Versioning"
  - id: st-foldertypes
    resource: https://raw.githubusercontent.com/syncthing/docs/main/users/foldertypes.rst
    title: "Syncthing docs: Folder Types"
  - id: st-introducer
    resource: https://raw.githubusercontent.com/syncthing/docs/main/users/introducer.rst
    title: "Syncthing docs: Introducer Configuration"
  - id: st-untrusted
    resource: https://raw.githubusercontent.com/syncthing/docs/main/users/untrusted.rst
    title: "Syncthing docs: Untrusted (Encrypted) Devices"
  - id: st-bep
    resource: https://raw.githubusercontent.com/syncthing/docs/main/specs/bep-v1.rst
    title: "Syncthing docs: Block Exchange Protocol v1"
  - id: st-config
    resource: https://raw.githubusercontent.com/syncthing/docs/main/users/config.rst
    title: "Syncthing docs: Syncthing Configuration"
  - id: st-start
    resource: https://raw.githubusercontent.com/syncthing/docs/main/intro/getting-started.rst
    title: "Syncthing docs: Getting Started"
  - id: conflicts
    resource: conflict-resolution.md
    title: "Conflict resolution: preserve concurrent file versions"
  - id: state-idx
    resource: state-and-indexing.md
    title: "State and indexing"
  - id: tiers
    resource: platform-tiers.md
    title: "Platform tiers"
  - id: plaza-config
    resource: ../../crates/plaza-node/src/config.rs
    title: "plaza-node NetworkConfig default"
  - id: plaza-net
    resource: ../../crates/plaza-net/src/net.rs
    title: "plaza-net relay_mode"
  - id: sync-arch
    resource: sync-architectures.md
    title: "Sync architectures: replicated metadata and block transfer"
  - id: req-sync
    resource: ../requirements/sync.md
    title: "Plaza requirements: Folder synchronization (SYN)"
  - id: req-net
    resource: ../requirements/network.md
    title: "Plaza requirements: Connectivity and discovery (NET)"
  - id: req-fleet
    resource: ../requirements/fleet.md
    title: "Plaza requirements: Remote development operations (FLT)"
  - id: req-platform
    resource: ../requirements/platform.md
    title: "Plaza requirements: API, UI, platforms and performance"
  - id: pxp
    resource: ../../spec/pxp-v1.md
    title: "Plaza Exchange Protocol v1"
  - id: architecture
    resource: ../design/architecture.md
    title: "Plaza architecture"
  - id: adr-0006
    resource: ../decisions/adr-0006-scoped-capabilities-and-replica-targets.md
    title: "ADR-0006: Scoped capabilities and encrypted replica targets"
  - id: adr-0011
    resource: ../decisions/adr-0011-wire-format-protobuf.md
    title: "ADR-0011: Wire format: protobuf"
  - id: adr-0012
    resource: ../decisions/adr-0012-personas-and-acl-log.md
    title: "ADR-0012: Personas and the ACL log"
  - id: adr-0016
    resource: ../decisions/adr-0016-fleet-administration-and-signed-updates.md
    title: "ADR-0016: Fleet administration and signed updates"
  - id: adr-0021
    resource: ../decisions/adr-0021-transport-quic-iroh.md
    title: "ADR-0021: Transport: QUIC with raw public keys via iroh"

---

# Summary

Plaza follows Syncthing's sync engine: an index of versioned file records per device,
content addressed by block hash, and incremental index exchange.[^pxp] It rules out
Syncthing's servers that are on by default, its wire protocol and transport, and its
per-device trust model.[^req-fleet][^adr-0021][^adr-0012] A few Syncthing features are
missing with no decision either way.

# Details

## Adopted or planned

| Syncthing feature | Plaza |
| --- | --- |
| Block model and delta index exchange[^sync-arch] | REQ-SYN-002, REQ-SYN-003[^req-sync] |
| Per-file version vectors[^conflicts] | PXP file records,[^pxp] used by REQ-SYN-005[^req-sync] |
| Deletions as records with the `deleted` flag set[^st-bep] | Kept tombstones, REQ-SYN-004[^req-sync] |
| Conflict copies[^conflicts] | REQ-SYN-005[^req-sync] |
| `.stignore` | `.plazaignore`, REQ-SYN-006, whose source is Syncthing `.stignore`[^req-sync] |
| Send and receive, send only, receive only[^st-foldertypes] | REQ-SYN-007[^req-sync]; receive-only "Revert Local Changes"[^st-foldertypes] is ticket `rr-95qe` |
| Simple file versioning[^st-versioning] | REQ-SYN-008[^req-sync] |
| Watcher plus periodic full scans[^state-idx] | REQ-SYN-010; the full rescan still runs on an interval[^architecture] |
| Copying an identical local block instead of downloading it[^sync-arch] | REQ-PRF-001[^req-platform] |
| Local and global discovery protocols[^sync-arch] | REQ-NET-003, REQ-NET-004[^req-net] |
| A change reaches C through B: an Index describes only the sender's folder,[^st-bep] so B passes A's change on by announcing it in B's own index (Analysis, from the BEP example exchange) | Not yet: a node syncs only versions it got from the device that made them (ticket `rr-1dj9`); PXP allows relaying another device's index[^pxp] |

## Ruled out by a requirement or decision

1. **Services contacted by default.** Syncthing checks for upgrades by default, announces
   to global discovery servers by default, and uses public relays by default; usage
   reporting is opt-in but runs against a project server.[^st-security] Plaza contacts no
   service other than its peers and the relay and discovery servers named in its config
   (REQ-FLT-004),[^req-fleet] has no default global discovery server,[^architecture] and
   installs only updates that an opted-in operator pushes, signed by a release
   key.[^adr-0016] Exception: the default config sets the built-in relay
   setting,[^plaza-config] which selects iroh's default relays,[^plaza-net] and ADR-0021 lets
   the user disable relays.[^adr-0021] Analysis: this default sits uneasily with ADR-0021's
   consequence that a user behind a hard NAT needs a relay the user configures; ticket
   `dft-bupb` reconciles them.
2. **Syncthing's wire protocol and transport.** Plaza is QUIC with raw public keys through
   iroh, with its own discovery,[^adr-0021] and its own protobuf schema.[^adr-0011]
   Analysis: so a Plaza node cannot talk to a Syncthing node.
3. **Per-device trust and introducers.** In Syncthing, marking a device as an introducer
   makes your device add, automatically, the devices the introducer shares folders with,
   but only those on folders you share with the introducer.[^st-introducer] Plaza grants
   roles to personas through a signed ACL log, optionally per path,[^adr-0012] and a
   `DeviceHint` is dialed only for devices whose persona holds a role in the folder.[^pxp]
4. **Receive-encrypted folders in Syncthing's form.** Syncthing stores an encrypted folder
   on an untrusted device that has no password; its docs call this beta.[^st-untrusted]
   ADR-0006 describes a different shape: a storage-only grant with encrypted immutable
   objects and replica receipts.[^adr-0006] Analysis: no current requirement covers
   ADR-0006's storage grant, so today Plaza has neither form; ticket `dft-ldn6` settles
   ADR-0006's status.

## Deferred by a decision

- Windows. Syncthing runs on Windows.[^st-start] REQ-PLT-001 names Linux and
  macOS,[^req-platform] and the platform research defers the Windows and macOS
  placeholder adapters until the core stabilizes.[^tiers] Tickets `rr-igcf`, `rr-85l2`
  and `rr-jv4l` already plan Windows details.

## Missing with no decision

Analysis: no requirement or ticket covers these, and none rejects them.

- Trash can, staggered and external versioning.[^st-versioning]
- Bandwidth limits: Syncthing has per-device and global send and receive limits and a
  choice of whether they apply on the LAN.[^st-config]
- An option to ignore remote deletions: Syncthing's folder option `ignoreDelete`, which its
  docs call highly discouraged.[^st-config] REQ-SYN-004 always propagates them.[^req-sync]
- Syncing ownership and extended attributes (Syncthing `syncOwnership`, `syncXattrs`).[^st-config]
- A browser GUI. Syncthing serves its admin GUI at `http://localhost:8384/`.[^st-start]
  Analysis: Plaza plans the desktop app and the local Control API,[^req-platform] so a
  browser GUI is unlikely, but nothing rules it out.

# Implications for Plaza FS

Analysis: a proposal to add a Syncthing feature from "Ruled out" must first change the
requirement or ADR named there. A feature from "Deferred" waits for the decision it names.
A feature from "Missing" needs only a ticket and a requirement.

Verdict: **adapt** Syncthing's sync engine; **ignore** its default services, transport and
device-trust model.

# See also

- [Sync architectures](sync-architectures.md) - the Syncthing, Unison and rsync comparison
  behind the sync engine.
- [Conflict resolution](conflict-resolution.md) - why Plaza keeps conflict copies.
- [Composable encrypted remote backup targets](composable-encrypted-remote-backup.md) - the
  storage-only backup design that ADR-0006 builds on.

[^st-security]: Syncthing docs: Security Principles
[^st-versioning]: Syncthing docs: File Versioning
[^st-foldertypes]: Syncthing docs: Folder Types
[^st-introducer]: Syncthing docs: Introducer Configuration
[^st-untrusted]: Syncthing docs: Untrusted (Encrypted) Devices
[^st-bep]: Syncthing docs: Block Exchange Protocol v1
[^st-config]: Syncthing docs: Syncthing Configuration
[^st-start]: Syncthing docs: Getting Started
[^conflicts]: Conflict resolution: preserve concurrent file versions
[^state-idx]: State and indexing
[^tiers]: Platform tiers
[^plaza-config]: plaza-node NetworkConfig default
[^plaza-net]: plaza-net relay_mode
[^sync-arch]: Sync architectures: replicated metadata and block transfer
[^req-sync]: Plaza requirements: Folder synchronization (SYN)
[^req-net]: Plaza requirements: Connectivity and discovery (NET)
[^req-fleet]: Plaza requirements: Remote development operations (FLT)
[^req-platform]: Plaza requirements: API, UI, platforms and performance
[^pxp]: Plaza Exchange Protocol v1
[^architecture]: Plaza architecture
[^adr-0006]: ADR-0006: Scoped capabilities and encrypted replica targets
[^adr-0011]: ADR-0011: Wire format: protobuf
[^adr-0012]: ADR-0012: Personas and the ACL log
[^adr-0016]: ADR-0016: Fleet administration and signed updates
[^adr-0021]: ADR-0021: Transport: QUIC with raw public keys via iroh
