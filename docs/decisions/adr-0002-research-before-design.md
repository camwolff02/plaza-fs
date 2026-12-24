<!-- SPDX-License-Identifier: CC-BY-4.0 -->
---
type: Decision
title: "ADR-0002: Process: research phase first"
description: "Why the design starts only after the research tickets close, and what the research phase must produce."
tags: [decision, adr, process, research]
status: "superseded by ADR-0010"
generated: { by: opencode/qwen3.8-27b, at: "2026-12-14T21:30:00Z" }
---

# ADR-0002: Process: research phase first

Status: accepted. Date: 2026-12-14. Decision-makers: project owner (stated in the
founding request, not yet re-reviewed).

Superseded by: [ADR-0010](adr-0010-spec-first-repository-layout.md): research is complete, and design and specification now proceed from the requirements.

## Context and problem

Plaza FS sits on top of a crowded, moving field: peer-to-peer sync (Syncthing and
successors), content addressing, NAT traversal, conflict resolution, cross-platform
Rust. Designing before reading what the field already knows would mean re-deriving (or
re-discovering) settled trade-offs, and the design would rest on unverified claims. A
related sketch project (`../plaza`) exists, but it is a sketch, not a source of truth,
and its decisions were made for a different product.

## Decision drivers

* Design decisions must rest on grounded, citable facts, not on memory.
* The field moves; a dated, cited record beats an undated assertion.
* One research batch is a bounded, reviewable unit of work for any harness.
* The owner wants the ability to redirect the design with full information, cheaply.

## Considered options

* Research phase first: close a set of research tickets, then design
* Design first, researching ad hoc as gaps appear
* Design and research interleaved from day one

## Decision outcome

Chosen option: research first. The research phase is epic `pf-vru5` with eight topic
tickets; the epic depends on all of them, so it cannot start design until they close.
Each topic produces at least one cited concept under `docs/research/`, per the
[research plan](../research/plan.md). The sketch may inform the research but is never a
source of truth.

## Consequences

* The first code after bootstrapping is the research infrastructure, not the product.
* Design ADRs cite research concepts; an ADR that cites nothing is suspect.
* The research phase has a clear exit: all eight tickets closed, gate green, at least
  one cited concept per topic.
* Cost: the design is delayed by the research phase; that cost is accepted deliberately.
