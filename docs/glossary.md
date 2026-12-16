---
type: Glossary
title: "Plaza FS glossary"
description: "The project vocabulary: one entry per term, with the meaning used in this repo."
tags: [glossary]
status: stable
generated: { by: codex/gpt-5, at: "2026-12-15T00:00:00Z" }
---

# Terms

## Plaza FS

A decentralized, self-hosted file storage and sync system: device-to-device sync inspired
by Syncthing with a Google-Drive-like experience (folder trees, versions, sharing), data
staying on the user's machines. Rust core, Linux first-class.

## OKF

Open Knowledge Format, a versioned format for bundles of Markdown knowledge. This repo
uses v0.3. See the [conventions](okf-conventions.md).

## Bundle

A directory of Markdown files forming one OKF unit of distribution. In this repo: `docs/`.

## Concept

One knowledge file in a bundle: Markdown with a frontmatter mapping carrying at least a
`type`. The path minus `.md` is its ID. `index.md` and `log.md` are reserved and never
concepts.

## Trust tier

The confidence a reader may place in a concept, computed from its `verified` events:
`unverified`, `machine-confirmed`, or `human-reviewed`. Advisory, not access control.

## Ticket

One unit of work in `.tickets/`, one markdown file, driven by `scripts/tk`. See the
[ticket conventions](tickets.md).

## Epic

A ticket that groups a phase of work: it depends on its topic tickets and stays blocked
until they close. The research phase is epic `pf-vru5`.

## Gate

`scripts/check`: OKF validation plus `cargo fmt`, `clippy`, and `test`. It is the single
definition of done.

## ADR

Architecture Decision Record: a concept of type `Decision` recording a decision, its
drivers, the options considered, and the consequences. In `docs/decisions/`.

## SRS

Software Requirements Specification. This repo's draft lives at
[requirements/srs.md](requirements/srs.md), structured after IEEE 830 / ISO 29148.

## Research phase

The current phase (epic `pf-vru5`): gather cited, trustworthy information about the
problem space, one concept per topic, no design decisions. Design starts only after the
research tickets close (ADR-0002).

## Platform tier

The support level of an OS. Tier 1 (first-class): Linux. Tier 2: macOS, Android.
Tier 3 (best effort): Windows, iOS.

## Content addressing

Storing and referring to data by a cryptographic digest of its content rather than by a
path, enabling deduplication and integrity checks. A research topic (ticket `pf-31wf`).

## Delta transfer

Transferring only the difference between two versions of a file rather than the whole
file. A research topic (ticket `pf-u6x2`).

## NAT traversal

Techniques for establishing a direct connection between two devices that sit behind
network address translators (hole punching, relays, STUN/TURN). A research topic
(ticket `pf-6q28`).

## Conflict resolution

The policy for deciding what happens when two or more devices edit the same file
concurrently. A research topic (ticket `pf-f0td`).

## Knowledge base first

The research method: look up the local bundle and cached knowledge before searching the
web, and record web findings as cited concepts.

## Capability grant

A signed, scoped statement of authority. Plaza uses distinct read, write,
membership-management, and storage grants so authority does not imply unrelated power.

## Scope

The exact object tree controlled by a capability grant: an individual file or a collection.

## Key epoch

The monotonically advancing encryption-key generation for a scope. New content after a
recipient removal uses a fresh epoch that the removed recipient does not receive.

## Storage peer

A device authorized to retain encrypted replica objects for a scope, without being given a
content-decryption, write, or membership-management capability.

## Replica receipt

A signed statement from a storage peer that it accepted specified encrypted objects at a
given time. It is evidence of acceptance, not proof of indefinite retention.
