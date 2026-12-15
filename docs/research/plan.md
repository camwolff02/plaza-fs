---
type: Research
title: "Research plan: Plaza FS foundations"
description: "Which topics are researched, the question each must answer, and the design decision it feeds."
tags: [research, plan, design]
status: draft
generated: { by: opencode/qwen3.8-27b, at: "2026-12-14T21:30:00Z" }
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
| `pf-5j9u` | Crypto and key management | How should content be encrypted and keys managed across devices the user owns? | the security model |
| `pf-6q28` | Networking and NAT traversal | How do devices find and connect to each other behind NAT, with what fallbacks? | the transport layer |
| `pf-ydqw` | Platform tiers | What does a Linux-first, macOS/Android-second, Windows/iOS-third stack look like in Rust? | the platform strategy |
| `pf-vqkk` | State and indexing | What local index of files, versions, and peers keeps sync correct and fast? | the index design |
| `pf-u6x2` | Performance and delta transfer | How do you transfer only the changes of a file, and at what cost? | the delta-transfer design |

# Exit criteria

All eight tickets closed, each with at least one cited concept under `docs/research/`,
and the gate (`scripts/check`) green. Design work starts only after the epic `pf-vru5`
unblocks.
