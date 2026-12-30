<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Log

Newest first. Entries before 2026-12-22 describe the prototype.

## 2026-12-29

- **Creation**: Added the cited finding on where Plaza aligns with and diverges from
  Syncthing, including the Syncthing features Plaza does not plan to adopt, for ticket
  `dc-p1wi`.

## 2026-12-22 (MVP refactor)

- **Refactor**: The repository was rebuilt as a spec-first MVP: `spec/`, a Rust workspace in
  `crates/`, and a new desktop app. Added ADR-0010 to ADR-0021, rewrote the decision log,
  glossary, ticket conventions, development environment and skills, and scoped the OKF
  conventions to `docs/research`. ADR-0001, ADR-0002, ADR-0003 and ADR-0007 were marked
  superseded or amended. Tickets for the prototype were closed as superseded by ADR-0010.

## 2026-12-22

- **Creation**: Added ADR-0009 and SRS section 3.7 specifying account-free invitation
  pairing, consent, identity binding, and device-loss recovery for ticket `pf-0633`.

- **Regeneration**: Updated the documented macOS CI runner for ticket `mus-y1zt`.

- **Regeneration**: Added ticket dependency-cycle detection to `scripts/check` and documented
  the gate behavior for ticket `pf-o5lu`.

- **Creation**: Added cited research on per-file durability posture, Signal/libsignal,
  agent-oriented verification, Zenoh, and OpenPGP Web of Trust for tickets `pf-7ao0`,
  `pf-kymj`, `pf-eaxz`, `pf-gkio`, and `pf-cwxr`. Added dogfood direction to `pf-3und`.

## 2026-12-18

- **Creation**: Added the temporary development channel (dev flavor, signed manifest
  verification, frontend/backend flash with rollback, devenv commands) for tickets `pf-oirg`
  and `pf-gz91`.

- **Regeneration**: Added the Apple Silicon macOS source-build and package workflow for ticket
  `pf-2svn`; physical Mac and Linux-to-Mac validation remains an explicit smoke-test boundary.

- **Regeneration**: Documented the tested Linux Tauri UI build and the bounded two-PC
  application workflow for tickets `pf-ifxm`, `pf-0633`, `pf-n76x`, and `pf-c9ww`.

## 2026-12-17

- **Creation**: Added the project devenv contract and documented Nix-provided Linux Tauri
  dependencies for ticket `pf-cotw`.

- **Creation**: Added cited UI, native-filesystem, observability, self-hosted app, and Supernote
  findings for tickets `pf-yh5r`, `pf-enxw`, `pf-ay31`, `pf-d7nb`, `pf-nklr`, and `pf-tvow`.

- **Regeneration**: Exposed the bounded MVP workflow as a platform-neutral Rust facade and
  documented the verified Linux state plus macOS and Android native-build blockers for ticket
  `pf-2svn`.

- **Regeneration**: Documented the implemented Iroh-backed two-peer CLI workflow, conflict
  behavior, transport security boundary, and demonstrator size limits for tickets `pf-orop` and
  `pf-ntem`.

- **Creation**: Added ADR-0007 and the Protocol v1 MVP profile for a bounded two-peer Iroh
  folder-sync vertical slice under ticket `pf-mdjy`.

- **Creation**: Added a cited direction study covering file-first artifacts, local trust,
  agent context, privacy-aware discovery, and streams for tickets `pf-dynq`, `pf-q7js`,
  `pf-nhas`, and `pf-fr1l`.

## 2026-12-15

- **Regeneration**: Added the persisted daemon API and prototype CLI walkthrough for ticket
  `pf-5ulf`.
- **Regeneration**: Fixed JSON persistence of file-scoped key epochs and added regression
  coverage for ticket `pf-13qc`.
- **Creation**: Added crash-safe local repository persistence with immutable version manifests
  and rebuildable derived heads indexes for ticket `pf-vu6q`.
- **Creation**: Added the cited programmable-data-layer trade study for agent workflows,
  realtime document types, and rebuildable application projections for tickets `pf-itry`,
  `pf-vgu2`, and `pf-k99r`.
- **Regeneration**: Replaced the in-memory owner/viewer core model with scoped capability
  grants, key epochs, storage-only replica receipts, and authorization tests for ticket
  `pf-k1g0`.
- **Creation**: Added scoped-capability, future-access revocation, and encrypted
  storage-replica requirements, protocol messages, glossary terms, and ADR-0006 for ticket
  `pf-gnsi`.
- **Creation**: Added cited findings on capability governance and future-access revocation,
  composable encrypted remote backup targets, and Iroh versus libp2p transport choices for
  tickets `pf-y5xr`, `pf-bs2z`, and `pf-gr3g`.

## 2026-12-14

- **Creation**: Added the dependency-free Linux core prototype for repositories, immutable
  versions, owner/viewer authorization, invitations, copies, backups, and conflict heads for
  ticket `pf-rpx4`.
- **Creation**: Added the accepted Linux-core and Iroh-QUIC architecture decision and the
  draft Plaza Protocol v1 for ticket `pf-mpum`.
- **Regeneration**: Replaced the SRS skeleton with testable requirements and research
  traceability for ticket `pf-wyfz`.
- **Creation**: Added the cited Iroh Internet-connectivity assessment for ticket `pf-vu69`.
- **Creation**: Added the cited research finding on performance and delta transfer for ticket
  `pf-u6x2`.
- **Creation**: Added the cited research finding on state and indexing for ticket `pf-vqkk`.
- **Creation**: Added the cited research finding on platform tiers for ticket `pf-ydqw`.
- **Creation**: Added the cited research finding on networking and NAT traversal for ticket
  `pf-6q28`.
- **Creation**: Added the cited research finding on crypto and key management for ticket
  `pf-5j9u`.
- **Creation**: Added the cited research finding on content-addressed storage and manifests
  for ticket `pf-31wf`.
- **Creation**: Added the cited research finding on conflict resolution across Syncthing, Git,
  and CRDTs for ticket `pf-f0td`.
- **Creation**: Added the cited research finding on sync architectures, comparing Syncthing,
  Unison, and rsync for ticket `pf-3iw1`.

## 2026-12-14

- **Creation**: Bundle initialized: root index, conventions, glossary, ticket conventions,
  SRS skeleton, four ADRs (OKF v0.3, research-before-design, multi-harness infrastructure,
  codex privacy boundary), and the research plan for epic `pf-vru5`.

- 2026-12-18: Created ADR-0008 for opt-in debug telemetry.
