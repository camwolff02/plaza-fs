<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# ADR-0017: Harness-neutral agent infrastructure

Status: accepted. Date: 2026-12-22. Decided by: agent (design).

## Context

ADR-0003 chose in-repo coordination. The refactor needs stronger checks, so that a small model or a human can follow it.

## Decision

- `AGENTS.md` is canonical. Harness files only point to it.
- Skills are plain markdown in `skills/`, linked into each harness discovery directory.
- Tickets use `scripts/tk`. One gate, `scripts/check` (fast) and `scripts/check --full`, defines done.
- `scripts/trace` builds the requirement matrix and fails on gaps.
- Reviews are verdict-symmetric: every item is tabled, every verdict costs the same, and a distribution line is stated.
- Any harness and any model size can follow the process.

## Consequences

- Amends ADR-0003. Its core stays: no harness-specific state.
- Review quality depends on the reviewer not being the author.
- The process costs a ticket and a trace line per change.

Serves: REQ-PRJ-003
