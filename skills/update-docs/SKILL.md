---
name: update-docs
description: Keep docs true after a change, using OKF v0.3 fully. Use when a change touches commands, prerequisites, module layout, design decisions, or test tiers, when adding or editing anything under docs/, or when asked to check docs are up to date.
---

`docs/` is an OKF v0.3 bundle. The full rules are in `docs/okf-conventions.md`; read it first.
Docs hold durable facts only; work state belongs in tickets. Do not duplicate.

1. Find every affected concept (by `type`, path, or topic) via `docs/index.md`, and update
   all of them in one pass: body, `generated: { by: <your actor>, at: <now, RFC 3339 with Z> }`,
   each changed source's `last_modified`, and, if it applies, `stale_after`.
2. A new concept gets full frontmatter (`type`, `title`, `description`, `tags`, `status`,
   `generated`, plus `resource`, `sources`, `stale_after` where they apply), footnote
   attribution (`[^source-id]`) for sourced claims, bundle-relative links to related
   concepts, and a line in the nearest `index.md`.
3. Replaced or removed things become `status: deprecated` with `superseded_by`, not silent
   deletes. Append a dated entry to `docs/log.md` only for lifecycle events (creation,
   deprecation, supersession, regeneration, verification).
4. Never write a `human:` verifier. Only a person who confirmed the content may add one.
5. No status, roadmap, or to-do text in docs: that is a ticket. A stale claim you will not
   fix now gets a ticket (`tickets` skill).
6. Verify any command you changed or documented by running it, and report the output.
7. Run `scripts/check` (which runs `uv run --script scripts/okf_validate.py docs --strict`).
   It must report no errors and no warnings.
8. No em dashes anywhere in the bundle.
