---
type: Guide
title: "Documentation conventions (OKF v0.3)"
description: "How agents and humans write and maintain this bundle, using the full OKF v0.3 feature set."
tags: [docs, okf, process]
status: stable
generated: { by: opencode/qwen3.8-27b, at: "2026-12-14T21:30:00Z" }
sources:
  - id: okf-spec
    resource: https://github.com/open-knowledge-format/open-knowledge-format/blob/main/SPEC.md
    title: "OKF v0.3 specification"
---

# Rule

`docs/` is an [OKF v0.3](https://github.com/open-knowledge-format/open-knowledge-format/blob/main/SPEC.md)
bundle.[^okf-spec] Docs hold durable facts only; work (planned, in progress, done) lives in
tickets ([tickets](tickets.md)). Every change to a doc follows this page and ends with
`scripts/check` green.

# Bundle structure

* A bundle is a directory of Markdown files; `docs/` is this repo's bundle.
* `index.md` and `log.md` are reserved: they are listings and history, never concepts.
* Any other file with frontmatter is a **concept**. A file without frontmatter is a plain
  file, not an error, but it is also not knowledge a consumer will find.
* Subdirectories may have their own `index.md` (no frontmatter); the root `index.md` may
  carry bundle metadata: `okf_version` (quoted), `title`, `description`, `license`, plus
  `x-` extension keys. This repo declares no license, so the key is omitted.
* One concept per file; the path minus `.md` is its ID. Keep directories flat unless
  nesting earns its keep.

# Frontmatter

The file starts with a line that is exactly `---`; the block ends at the next `---` and
must parse as a YAML mapping.[^okf-spec]

* The only required key is `type` (a short string, e.g. `Research Finding`, `Guide`,
  `Decision`). Unknown types are fine; do not invent a type to fit a file into a box.
* Recommended: `title`, `description` (one sentence: what this tells you and when to
  read it), `tags` (a list of short strings, or one bare string; never a comma-separated
  string), `status` (`draft` while partial, `stable` when complete, `deprecated` when
  superseded; absent means `stable`).
* `generated.by` is required for a concept that records knowledge; `generated.at` should
  be an RFC 3339 date-time.
* Timestamps are RFC 3339 date-time or full-date only. Quote values that look like numbers
  or booleans: `okf_version: "0.3"`.
* No duplicate keys. Keep keys you do not recognize when editing.
* Custom keys SHOULD be `x-<producer>-<name>`.

# Sources and trust

* `sources` is a list; each entry MUST have `resource` (a URL or a path in this bundle).
  Give each entry an `id` when the body cites it, and cite it with a footnote
  `[^<id>]`.
* Every factual claim in a research concept ends with a footnote whose id matches a
  `sources` entry. Your own analysis is labeled "Analysis:" and gets no footnote.
* `verified` records trust events. NEVER add one for agent-generated content; a
  `human:<id>` event is the only thing that raises a concept to the `human-reviewed`
  tier, and it may only be added by a human who actually reviewed it.
* `stale_after` means "must be re-checked after this date", not "false after this date".
  Set it where the review window in this page applies, and omit it where the knowledge is
  stable.
* Never record an unsourced claim as fact. If you cannot cite it, say so in the body and
  keep the concept `draft`.

# Review window

* Research findings: re-check within 6 months of `generated.at` (set `stale_after`
  accordingly).
* Requirements and decisions: re-check when the change that motivated them lands, or
  within 12 months, whichever is first.
* Conventions (this page): whenever the OKF spec or the validator changes.

# Indexes and log

* Every directory with more than one concept gets an `index.md` (no frontmatter) whose
  entries carry the concept's description.
* `log.md` records what changed and when: a flat list grouped by date, newest first, with
  `YYYY-MM-DD` headings. Add an entry in the same change as the doc change.
* The gate `scripts/check` runs `scripts/okf_validate.py docs --strict`; it must pass
  before a doc change is claimed done. Warnings are advisory; strict mode fails on them.

# Style

* No em dashes; use a plain ` - ` or split the sentence.
* No filler. Every sentence carries information.
* Mermaid diagrams where a diagram beats prose.

[^okf-spec]: OKF v0.3 specification, <https://github.com/open-knowledge-format/open-knowledge-format/blob/main/SPEC.md>
