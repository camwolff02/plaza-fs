---
name: update-docs
description: Keep docs true after a change. Use when a change touches commands, layout, requirements, decisions or test tiers, or when asked to check that docs are up to date.
---
<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Update docs

Docs hold durable facts. Work state belongs in tickets. Say each fact in one place and link to it.
Map of `docs/`: [docs/index.md](../../docs/index.md).

## Which doc states what

| Fact | Where |
|---|---|
| Bytes on the wire, protocol rules | `spec/` and `spec/proto/plaza.proto` (change spec first) |
| What the system must do | `docs/requirements/<area>.md` |
| How this implementation is built | `docs/design/architecture.md`, `docs/design/verification.md` |
| Why a choice was made | `docs/decisions/` (one ADR) and its row in `docs/decisions/index.md` |
| How we work | `AGENTS.md`, `docs/process/`, `skills/` |
| Commands, tools, setup | `docs/development-environment.md` and the commands block in `AGENTS.md` |
| Vocabulary | `docs/glossary.md` |
| Cited outside facts | `docs/research/` (OKF bundle, see [grounded-research](../grounded-research/SKILL.md)) |
| History of major doc changes | `docs/log.md` |

## Steps

1. List what your change touched: a command, a crate, a requirement, a decision, a test tier.
2. Open each row above that applies. Fix the text in the same change as the code.
3. A requirement ID is never changed or reused. A dropped one is marked `deprecated` with a reason.
4. A replaced ADR gets a `Superseded by:` line and a new `status:`. Update the decision table.
5. Run every command you wrote down and quote its output.
6. Add a dated entry to `docs/log.md` for a creation, supersession or large rewrite.
7. If you touched `docs/research/`, run `python3 scripts/okf_validate.py docs/research --strict`
   (or `uv run --script` when PyYAML is missing). It must print no issues.
8. No status or to-do text in docs; make a ticket (`scripts/tk create`).
9. No em dashes. Every `.md` you write has an SPDX line in the first five lines.
10. Run `scripts/check` and quote the last lines.

## Done looks like

- Each fact is in its one place, and links point there.
- Every documented command was run.
- `scripts/check` passes.
