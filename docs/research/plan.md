---
type: Research
title: "Research plan: Plaza FS foundations"
description: "Which topics are researched, the question each must answer, and the design decision it feeds."
tags: [research, plan, design]
status: draft
generated: { by: codex/gpt-5, at: "2026-12-15T00:00:00Z" }
stale_after: "2027-06-01T00:00:00Z"
---

# Method

Each topic gets one or more concepts under `docs/research/`, written from primary sources
(specifications, project documentation, repositories) and cited per-claim. A concept
answers four fixed questions so topics compare like for like:

1. What is it? (the mechanism, in the field's own terms)
2. What does it give Plaza FS? (the capability the design would gain)
3. What does it cost Plaza FS? (complexity, dependencies, maintenance, privacy)
4. What is the verdict? `adopt`, `adapt`, `inspire`, or `ignore`

The verdict is a recommendation that feeds a design ADR, not a decision. Every concept
states its verdict and a reason, whichever way it falls, so an `ignore` costs the same
to write as an `adopt`.

Research is knowledge-base first: the local bundle and cached knowledge are consulted
before the web, and web findings are recorded as cited concepts. The sketch project
(`../plaza`) may inform the research but is never a source of truth.

# Topics and the decisions they feed

| Ticket | Topic | Question it must answer | Feeds |
|---|---|---|---|
| `pf-3iw1` | Sync architectures | Done: [replicated metadata, reconciliation, and delta transfer](sync-architectures.md), verdict: adapt/inspire. | the replication model |
| `pf-f0td` | Conflict resolution | Done: [causal detection and loss-avoiding reconciliation](conflict-resolution.md), verdict: adapt/inspire. | the versioning and conflict model |
| `pf-31wf` | Storage and content addressing | Done: [immutable blocks and manifests](content-addressed-storage.md), verdict: adapt/defer. | the storage layout |
| `pf-5j9u` | Crypto and key management | Done: [stable identities and scoped file keys](crypto-key-management.md), verdict: adapt/inspire/defer. | the security model |
| `pf-6q28` | Networking and NAT traversal | Done: [direct-first connectivity and relay fallback](networking-nat-traversal.md), verdict: adapt/inspire/evaluate. | the transport layer |
| `pf-ydqw` | Platform tiers | Done: [portable core and lifecycle adapters](platform-tiers.md), verdict: adapt/defer. | the platform strategy |
| `pf-vqkk` | State and indexing | Done: [transactional local indexes and rebuild paths](state-and-indexing.md), verdict: adapt/inspire/defer. | the index design |
| `pf-u6x2` | Performance and delta transfer | Done: [block reuse and optional deltas](performance-delta-transfer.md), verdict: adapt/inspire/defer. | the delta-transfer design |
| `pf-y5xr` | Capability governance and revocation | Done: [scoped capabilities and membership epochs](capability-governance-and-revocation.md), verdict: adapt/inspire/defer. | sharing and membership model |
| `pf-bs2z` | Encrypted remote backup targets | Done: [storage-only remote replicas](composable-encrypted-remote-backup.md), verdict: adapt/inspire/defer. | backup and replica model |
| `pf-gr3g` | Decentralized transport comparison | Done: [Iroh and libp2p comparison](decentralized-transport-comparison.md), verdict: adopt/evaluate/adapt. | transport adapter and prototype direction |
| `pf-itry` | Agent-scale source control | Done: [programmable data layer](decentralized-programmable-data-layer.md), verdict: adapt/ignore. | agent workspace and projection boundary |
| `pf-vgu2` | Realtime replicated documents | Done: [programmable data layer](decentralized-programmable-data-layer.md), verdict: adapt/evaluate. | typed-object layer |
| `pf-k99r` | Database models | Done: [programmable data layer](decentralized-programmable-data-layer.md), verdict: adapt/inspire/ignore. | projection adapter boundary |
| `pf-dynq` | File-first publishing and local trust | Done: [file-first data, local trust, agent context, and streams](file-first-trust-agent-search-and-streams.md), verdict: adapt/inspire. | portable artifacts, publishing, and optional attestations |
| `pf-q7js` | Agent context and interoperability | Done: [file-first data, local trust, agent context, and streams](file-first-trust-agent-search-and-streams.md), verdict: adapt/defer. | local agent-context adapter |
| `pf-nhas` | Discovery, search, and streams | Done: [file-first data, local trust, agent context, and streams](file-first-trust-agent-search-and-streams.md), verdict: inspire/adapt/defer. | discovery and stream-extension boundary |
| `pf-fr1l` | Cross-cutting direction | Done: [file-first data, local trust, agent context, and streams](file-first-trust-agent-search-and-streams.md), verdict: adapt/defer. | core-versus-extension boundary |
| `pf-yh5r` | Tauri shell standards | Done: [shells, native files, observability, and file-first apps](ui-platform-observability-and-file-first-apps.md), verdict: adopt. | shell toolchain and security |
| `pf-enxw` | Native filesystem integration | Done: [shells, native files, observability, and file-first apps](ui-platform-observability-and-file-first-apps.md), verdict: adapt/ignore. | sync-root and adapter boundary |
| `pf-ay31` | Self-hosted file-first apps | Done: [shells, native files, observability, and file-first apps](ui-platform-observability-and-file-first-apps.md), verdict: inspire/adapt. | app projection boundary |
| `pf-d7nb` | UI framework trade study | Done: [shells, native files, observability, and file-first apps](ui-platform-observability-and-file-first-apps.md), verdict: adopt. | Tauri plus Svelte choice |
| `pf-nklr` | Observability | Done: [shells, native files, observability, and file-first apps](ui-platform-observability-and-file-first-apps.md), verdict: adopt/defer. | tracing and OTLP boundary |
| `pf-tvow` | Supernote Nomad | Done: [shells, native files, observability, and file-first apps](ui-platform-observability-and-file-first-apps.md), verdict: adapt. | E-Ink Android test path |
| `dc-p1wi` | Syncthing alignment | Done: [Syncthing alignment and divergence](syncthing-alignment.md), verdict: adapt/ignore. | scope of Syncthing-derived features |
| `pf-7ao0` | File durability and recovery status | In progress: [file durability posture and recovery evidence](file-durability-and-recovery.md), verdict: adapt policy plus observed evidence; define a restore drill. | per-file backup posture and recovery UX |
| `pf-kymj` | Signal protocol and libsignal | In progress: [Signal protocol and libsignal lessons](signal-protocol-and-libsignal.md), verdict: inspire modularity and lifecycle discipline; evaluate protocol fit separately. | cryptographic architecture and repository workflow |
| `pf-eaxz` | Agent-oriented software verification | In progress: [verification methods](agent-software-verification.md), verdict: evaluate risk-based Loom/Kani/TLA+ pilot; defer broad proof gate. | agent development workflow and CI |
| `pf-gkio` | Zenoh distributed data abstractions | In progress: [Zenoh](zenoh.md), verdict: inspire and map abstractions; evaluate an adapter only if useful. | transport and data-layer boundary |
| `pf-cwxr` | Web of Trust and scoped trust attestations | In progress: [OpenPGP Web of Trust](web-of-trust.md), verdict: adapt signed claims with local policy; no global score or implied authority. | identity and trust policy |

# Exit criteria

All eight tickets closed, each with at least one cited concept under `docs/research/`,
and the gate (`scripts/check`) green. Design work starts only after the epic `pf-vru5`
unblocks.
