---
type: Specification
title: "Software Requirements Specification: Plaza FS"
description: "Product requirements for Plaza FS, structured after IEEE 830 / ISO 29148 and traceable to the completed research bundle."
tags: [requirements, srs, design]
status: draft
generated: { by: codex/gpt-5, at: "2026-12-14T00:00:00Z" }
sources:
  - id: ieee830
    resource: https://standards.ieee.org/ieee/830/2652/
    title: "IEEE 830-1998: Recommended Practice for Software Requirements Specifications"
  - id: srs-template
    resource: https://github.com/jam01/SRS-Template
    title: "jam01/SRS-Template (CC0)"
  - id: iroh-research
    resource: ../research/iroh-internet-connectivity.md
    title: "Iroh for Internet-wide QUIC connectivity"
---

# 1. Introduction

## 1.1 Document purpose

This specification states what Plaza FS must do and how well, in verifiable terms. It
contains no design: design decisions live in [decisions](../decisions/index.md). The
structure follows IEEE 830 / ISO 29148[^ieee830] as shaped by the jam01 SRS
template.[^srs-template]

## 1.2 Product scope

Plaza FS ("the system") is a decentralized, self-hosted file storage and sync system for
one or more devices owned by a person or a small group. It provides folder trees, file
versions, and sharing across the user's own machines, with no central server. It is
inspired by Syncthing (device-to-device sync) and by the everyday experience of Google
Drive. The data stays on the user's machines.

The system is a Rust core with platform frontends. Platform tiers: Linux first-class;
macOS and Android second; Windows and iOS best effort.

## 1.3 Definitions

See the [glossary](../glossary.md).

## 1.4 References

* IEEE 830-1998, Recommended Practice for Software Requirements Specifications.[^ieee830]
* jam01/SRS-Template (CC0), the structural template.[^srs-template]
* OKF v0.3 specification, the format of this bundle. See the [conventions](../okf-conventions.md).
* The [research plan](../research/plan.md) and its findings, which feed the sections
  below.

## 1.5 Document overview

Section 2 describes the product in the abstract; section 3 states the specific
requirements; section 4 holds appendices. Requirements are identified by
`<AREA>-<number>` and marked with their status.

# 2. Overall description

## 2.1 Product perspective

Plaza FS consists of a Rust core, a long-running Linux daemon, and replaceable clients. A
repository is a named logical collection of paths, versions, members, and content. The core
must not depend on a particular GUI or virtual filesystem. Devices exchange authenticated
metadata and content directly where possible and may use a relay path when necessary. The
product is not a centralized storage service, mesh VPN, collaborative text editor, or a
Syncthing-protocol implementation.

## 2.2 User classes

* **Owner** creates repositories, adds devices and members, controls membership, and can
  grant or revoke write access.
* **Editor** may read, synchronize, copy, back up, and create new versions in a repository
  where the owner granted owner-level access.
* **Viewer** may read, synchronize, copy, and back up content shared with them but cannot
  create repository versions or modify membership.
* **Client or daemon** acts only through a local authenticated API and never gains authority
  merely by discovering a peer.

## 2.3 Operating environment

Linux is the Tier 1 prototype target and must support a persistent daemon and local API.
macOS and Android are Tier 2 targets; Windows and iOS are Tier 3 targets. The network may be
a LAN, public Internet, NAT, mobile network, or relay-only path. The core requires Rust and
an embedded local-state store; frontends are not part of the core process.

## 2.4 Constraints

Content authority remains with participating devices. A relay or discovery service may assist
connectivity but is not an authority for repository membership or content access. The wire
transport must use QUIC with authenticated encryption. The prototype may depend on Iroh for
QUIC traversal and relay fallback.[^iroh-research]

## 2.5 Assumptions and dependencies

Users verify or otherwise securely receive a device or sharing invitation identity before
granting access. Filesystem watchers are treated as accelerators and periodic scans establish
completeness. Relay operators can observe connection metadata but must not receive content
keys. The prototype deliberately defers multi-user recovery, encrypted-content deduplication,
and automated key revocation guarantees.

# 3. Specific requirements

Each requirement is uniquely identified, has a priority, and has a verification method.
`accepted` requirements were stated or authorized by the owner. `draft` requirements are
implementation constraints inferred from research and remain reviewable.

## 3.1 Functional requirements

| ID | Requirement | Priority | Verification |
|---|---|---|---|
| PF-FR-001 | The core shall create and open a repository with a stable repository identifier and a path tree. | Must | API test |
| PF-FR-002 | The core shall record each committed file change as an immutable version with content identity and author device identity. | Must | API test |
| PF-FR-003 | The core shall synchronize missing authorized versions between connected members without a central content server. | Must | two-node integration test |
| PF-FR-004 | The core shall detect concurrent incompatible opaque-file versions and preserve every version for user resolution. | Must | two-node conflict test |
| PF-FR-005 | The core shall create a backup snapshot that is immutable, named, and restorable into a new repository path. | Must | snapshot/restore test |
| PF-FR-006 | The core shall copy a selected version to a caller-selected local destination without changing the source version. | Must | API test |
| PF-FR-007 | An owner shall be able to share a repository or selected item with a recipient as viewer or owner. | Must | authorization test |
| PF-FR-008 | A viewer shall be able to read, synchronize, copy, and back up shared content but shall be denied version creation and membership changes. | Must | authorization test |
| PF-FR-009 | An owner shall be able to create versions and manage membership in shared content. | Must | authorization test |
| PF-FR-010 | The system shall export a compact invitation that a recipient can import without manual address or firewall configuration. | Must | invitation round-trip test |

## 3.2 Performance requirements

| ID | Requirement | Priority | Verification |
|---|---|---|---|
| PF-PR-001 | The core shall reuse already-present verified blocks before requesting them from a peer. | Must | transfer test |
| PF-PR-002 | The core shall expose transfer byte counts and selected path type (direct or relay) through the local API. | Should | API test |
| PF-PR-003 | Compression and rolling deltas shall be optional transfer policies, disabled by default until benchmarked. | Should | configuration test |

## 3.3 Data requirements

| ID | Requirement | Priority | Verification |
|---|---|---|---|
| PF-DR-001 | The core shall address immutable content blocks and manifests by a versioned content-identity format. | Must | format test |
| PF-DR-002 | The local index shall be transactional and rebuildable from local repository data plus a filesystem scan. | Must | corruption/rebuild test |
| PF-DR-003 | A manifest shall preserve sparse extents where the host filesystem supports them. | Should | Linux sparse-file test |

## 3.4 Interface requirements

| ID | Requirement | Priority | Verification |
|---|---|---|---|
| PF-IR-001 | The Rust core shall expose a documented library API independent of a GUI. | Must | compile and API tests |
| PF-IR-002 | The Linux daemon shall expose a local authenticated API for repository, version, share, backup, and transfer operations. | Must | daemon integration test |
| PF-IR-003 | The peer protocol shall be published as an open, versioned specification with message limits and state transitions. | Must | specification review and codec tests |

## 3.5 Security requirements

| ID | Requirement | Priority | Verification |
|---|---|---|---|
| PF-SR-001 | Every peer connection shall use QUIC authenticated encryption and bind the peer transport identity to a Plaza device identity before authorization. | Must | integration test |
| PF-SR-002 | Repository authorization shall be checked for every operation that reads, writes, shares, or changes membership. | Must | authorization matrix test |
| PF-SR-003 | The system shall not send repository content keys to relay or discovery services. | Must | protocol review |
| PF-SR-004 | The system shall support key-version metadata sufficient to rotate future content keys without making prior versions unreadable. | Should | format test |

## 3.6 Network requirements

| ID | Requirement | Priority | Verification |
|---|---|---|---|
| PF-NR-001 | The implementation shall use QUIC for Plaza peer sessions. | Must | integration test |
| PF-NR-002 | The implementation shall attempt a direct authenticated path and may use a relay fallback without requiring firewall port forwarding or a mesh VPN. | Must | NAT/relay integration test |
| PF-NR-003 | The operator shall be able to configure relay and discovery infrastructure. | Must | configuration test |
| PF-NR-004 | The implementation shall report relay use and reconnect after an address or network-path change. | Should | simulated path-change test |

## 3.7 Platform requirements

| ID | Requirement | Priority | Verification |
|---|---|---|---|
| PF-PL-001 | Linux Tier 1 shall provide the daemon, core API, local repository operations, and peer sync integration tests. | Must | CI test matrix |
| PF-PL-002 | Android and iOS work shall model sync as resumable, constraint-aware work rather than assume an always-running process. | Must | platform design review |
| PF-PL-003 | Tier 3 platform gaps shall be documented before release. | Should | release checklist |

# 4. Appendices

## 4.1 Research findings index

The findings that ground this document, one concept per topic, live in
[research](../research/index.md).

## 4.2 Requirements traceability

| Requirement area | Research grounding | Design output |
|---|---|---|
| Sync, versions, conflicts | [sync architectures](../research/sync-architectures.md), [conflict resolution](../research/conflict-resolution.md) | replication and conflict model |
| Content, index, backup | [content storage](../research/content-addressed-storage.md), [state and indexing](../research/state-and-indexing.md) | manifest and local-state model |
| Permissions and key scope | [crypto and key management](../research/crypto-key-management.md) | authorization and key model |
| Internet connectivity | [networking](../research/networking-nat-traversal.md), [Iroh](../research/iroh-internet-connectivity.md) | QUIC session and relay policy |
| Platform and performance | [platform tiers](../research/platform-tiers.md), [delta transfer](../research/performance-delta-transfer.md) | daemon and transfer policies |

[^ieee830]: IEEE 830-1998, <https://standards.ieee.org/ieee/830/2652/>
[^srs-template]: jam01/SRS-Template, <https://github.com/jam01/SRS-Template>
[^iroh-research]: [Iroh for Internet-wide QUIC connectivity](../research/iroh-internet-connectivity.md)
