---
type: Specification
title: "Software Requirements Specification: Plaza FS"
description: "Draft requirements for Plaza FS, structured after IEEE 830 / ISO 29148; sections to be completed from the research phase."
tags: [requirements, srs, design]
status: draft
generated: { by: opencode/qwen3.8-27b, at: "2026-12-14T21:30:00Z" }
sources:
  - id: ieee830
    resource: https://standards.ieee.org/ieee/830/2652/
    title: "IEEE 830-1998: Recommended Practice for Software Requirements Specifications"
  - id: srs-template
    resource: https://github.com/jam01/SRS-Template
    title: "jam01/SRS-Template (CC0)"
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

**Status: draft.** To be completed from the research phase. Expected content: the system
as a node in a peer-to-peer network of the user's devices, its relationship to existing
tools (Syncthing, rsync, WebDAV), and the boundaries of the product.

## 2.2 User classes

**Status: draft.** To be completed. Expected content: the owner of the devices; a member
of a shared folder; an agent or service acting on the user's behalf; the platform
differences that matter to each.

## 2.3 Operating environment

**Status: draft.** To be completed. Expected content: Linux (first-class), macOS and
Android (second), Windows and iOS (best effort); the network conditions assumed (LAN,
NAT, mobile data); the Rust toolchain and the frontend runtimes.

## 2.4 Constraints

**Status: draft.** To be completed. Expected content: no central server, self-hosted data,
privacy of content at rest and in transit, the platform tier commitments, the licensing
of dependencies.

## 2.5 Assumptions and dependencies

**Status: draft.** To be completed. Expected content: assumptions about device identity,
clocks, and trust boundaries; dependencies on the research findings in
[research](../research/index.md).

# 3. Specific requirements

Each requirement below is a placeholder for a verifiable statement. A requirement is
complete when it names a subject, a behavior, a measurable criterion, and a priority.
Statuses: `draft` (stated, not yet grounded), `verified` (grounded in a cited concept),
`accepted` (agreed by the owner).

## 3.1 Functional requirements

**Status: draft.** To be completed from tickets `pf-3iw1` (sync architectures),
`pf-f0td` (conflict resolution), and `pf-31wf` (storage and content addressing).
Expected areas: folder trees and file versions; device-to-device sync; sharing within a
group; conflict handling; local search.

## 3.2 Performance requirements

**Status: draft.** To be completed from ticket `pf-u6x2` (performance and delta
transfer). Expected areas: sync latency on LAN and WAN, transfer volume for edited files,
index rebuild time, memory and CPU envelopes per tier.

## 3.3 Data requirements

**Status: draft.** To be completed from tickets `pf-31wf` and `pf-vqkk` (state and
indexing). Expected areas: content addressing scheme, version retention, index contents,
backup and restore of the index.

## 3.4 Interface requirements

**Status: draft.** To be completed. Expected areas: the Rust core API, the platform
frontend surface, the wire protocol, local IPC, and the CLI.

## 3.5 Security requirements

**Status: draft.** To be completed from ticket `pf-5j9u` (crypto and key management).
Expected areas: encryption of content at rest and in transit, key management across
devices, authentication of peers, authorization for shared folders, revocation.

## 3.6 Network requirements

**Status: draft.** To be completed from ticket `pf-6q28` (networking and NAT
traversal). Expected areas: discovery, connection establishment behind NAT, relay
fallback, behavior on network changes, privacy of endpoint information.

## 3.7 Platform requirements

**Status: draft.** To be completed from ticket `pf-ydqw` (platform tiers). Expected
areas: the concrete commitments per tier, the documented gaps allowed in tier 3, and the
test obligations per tier.

# 4. Appendices

## 4.1 Research findings index

The findings that ground this document, one concept per topic, live in
[research](../research/index.md).

## 4.2 Requirements traceability

**Status: draft.** To be completed as requirements are accepted: each requirement maps to
the research concept(s) and ticket(s) that ground it, and each ADR cites the
requirements it serves.

[^ieee830]: IEEE 830-1998, <https://standards.ieee.org/ieee/830/2652/>
[^srs-template]: jam01/SRS-Template, <https://github.com/jam01/SRS-Template>
