<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Contributing to Plaza

Humans and agents are both welcome. Read [AGENTS.md](AGENTS.md) first. It is the one guide
for how to work here: tickets, requirements, the gate and reviews.

1. Pick or create a ticket: `scripts/tk ready`, `scripts/tk create`.
2. Make a topic branch. Never commit to `main`.
3. Change the spec first when the wire changes, then code, then tests. Cite requirement IDs.
4. Run `scripts/check` (or `scripts/check --full`) and put its output in the pull request.
5. A fresh-context agent that is not the author reviews it once, adversarially
   ([skills/review-change](skills/review-change/SKILL.md)). Answer every finding; when CI
   is green, an agent or maintainer with write access merges it ([one round, then merge](docs/process/review.md#one-round-then-merge)).

Step-by-step procedures are in [skills/](skills/README.md). Setup is in
[docs/development-environment.md](docs/development-environment.md).

## Licensing of contributions

There is no contributor agreement and no sign-off line. By opening a pull request you agree
that your contribution is licensed under the license of the files it changes: AGPL-3.0-only
for code, CC-BY-4.0 for specs and docs. Every source file keeps its SPDX line. Do not
contribute code or data that you may not license this way.

## Rules in short

- No em dashes in code, comments or docs.
- No telemetry, update checks or default servers (REQ-FLT-004).
- No secrets or personal data in commits. This repository is public.
