<!-- SPDX-License-Identifier: CC-BY-4.0 -->
---
type: Decision
title: "ADR-0003: Infra: one set of skills, tickets, and a gate"
description: "How work is coordinated across agent harnesses and humans: in-repo tickets, plain-markdown skills, and a single quality gate."
tags: [decision, adr, process, agents]
status: "amended by ADR-0017"
generated: { by: opencode/qwen3.8-27b, at: "2026-12-14T21:30:00Z" }
---

# ADR-0003: Infra: one set of skills, tickets, and a gate

Status: accepted. Date: 2026-12-14. Decision-makers: project owner (stated in the
founding request, not yet re-reviewed).

Amended by: [ADR-0017](adr-0017-harness-neutral-agent-infrastructure.md).

## Context and problem

The project is worked on by several agent harnesses (opencode, lumo, codex, claude,
weirder) and by humans, often in parallel, with no shared service and no assumption that
any one harness is present. Coordination has to live in the repository, be readable by a
human with a text editor, and make the work of every actor auditable.

## Decision drivers

* Harness-neutral: the same standards hold whether the actor is opencode, codex, claude,
  or a human.
* Auditable: the history of what was decided, by whom, and when is in the repo.
* Lean: plain markdown and small shell tools over frameworks and SaaS.
* One definition of done: a single command that states whether the repo is in a good
  state.
* Skills as data: workflows are plain markdown followable by hand, so a harness without
  skill support can still use them.

## Considered options

* In-repo coordination: `.tickets/` driven by `scripts/tk`, `skills/` as plain markdown,
  `scripts/check` as the gate, `AGENTS.md` as the canonical guide
* An external ticket tracker (SaaS) plus per-harness configuration
* Per-harness silos: each tool keeps its own notes, skills, and checks

## Decision outcome

Chosen option: in-repo coordination. Tickets are the single source of work state, one
ticket per change; skills are shared plain-markdown workflows with symlinks into the
harness-specific skill directories; `AGENTS.md` is the canonical guide and `CLAUDE.md` a
thin shim; `scripts/check` is the gate every actor runs before claiming done.

## Consequences

* Every harness sees the same tickets, skills, and rules; nothing is harness-specific.
* Skills must stay plain markdown and harness-neutral; a skill that only one harness can
  read is a defect.
* The gate is the contract: a claim of done without a green `scripts/check` is not
  done, for any actor.
* `AGENTS.md` is the single onboarding document; it must be kept current in the same
  change as the thing it describes.
* Cost: coordination overhead (a ticket before every change) is paid deliberately, in
  exchange for auditability.
