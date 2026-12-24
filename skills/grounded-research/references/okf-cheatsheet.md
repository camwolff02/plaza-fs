<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# OKF v0.3 producer cheat sheet

The exact rules for writing concepts into an OKF v0.3 bundle. Source: OKF v0.3 `SPEC.md`,
sections 3-9 and 11. This file is a working summary for producers (you); the spec is
authoritative when they disagree.

## Bundle structure

- A bundle is a directory of Markdown files. `docs/research/` is this repo's bundle.
- `index.md` and `log.md` are reserved: they are listings and history, never concepts.
- Any other file with frontmatter is a **concept** (a file without frontmatter is a plain
  file, not an error).
- Subdirectories may have their own `index.md`; the root `index.md` may carry bundle
  metadata frontmatter.

## Frontmatter

- The file starts with a line that is exactly `---`; the block ends at the next `---`.
- It must parse as a YAML **mapping**. The only required key is `type` (a short string, e.g.
  `Research Finding`, `Reference`, `Decision`). Unknown types are fine.
- Quote values that look like numbers or booleans: `okf_version: "0.3"`.
- No duplicate keys. Keep keys you do not recognize when editing.
- Custom keys are allowed; name your own `x-<producer>-<name>`.
- Timestamps appear only as **quoted RFC 3339** values, date-time or full-date:
  `"2026-06-30T14:00:00Z"` or `"2026-06-30"`. Nothing else is valid. Use the date-time
  form for `generated.at` and `verified[].at`.

## The field families

| Field | Meaning | Notes |
|---|---|---|
| `type` | Kind of concept | REQUIRED, the only required key |
| `title` | Display name | Optional; otherwise the filename stands in |
| `description` | One-line summary | Used by indexes and previews |
| `resource` | URI of the underlying asset | For concepts about concrete things |
| `tags` | List of short strings | Cross-cutting categories |
| `sources` | What the concept derives from | See below |
| `generated` | How the current content was made | `{ by: <actor>, at: "<RFC3339>" }`; `by` required in the mapping |
| `verified` | Who confirmed the content | List of `{ by: <actor>, at: "<RFC3339>" }`; both keys required per event |
| `status` | `draft` \| `stable` \| `deprecated` | Absent means `stable` |
| `superseded_by` | Path to the replacement | Only with `status: deprecated` |
| `stale_after` | Stale on or after this instant | Quoted RFC 3339; omit when unknown, do not invent |

### `sources` entries

- `resource`: REQUIRED per entry. An absolute URL, a path in the bundle, or a scope
  descriptor a consumer cannot follow.
- `id`: stable key; SHOULD be present whenever the body cites the source. The footnote
  label in the body must equal this `id`.
- `title`: label for humans.
- `author`: actor of the source (authority signal).
- `last_modified`: when the source itself last changed (recency signal). Only if observed.
- `usage_count` + `usage_window`: liveness signal, only if observed.

### Per-claim attribution

```markdown
The `events_` table is sharded daily.[^ga4-schema]

[^ga4-schema]: GA4 BigQuery Export schema
```

The footnote **label** is the join key into `sources[].id`; consumers do not parse the
footnote text. No citation lists in the body.

## Actors

- `<producer>/<version>` for agents and tools: `reference_agent/gemini-2.5-pro`.
- `<scheme>:<id>` otherwise: `human:cam`, `team:plaza`, `process:nightly`.
- Only `human:` gives the human-reviewed trust tier. A `team:` verifier counts as
  machine-confirmed.

## Trust tiers (what your output looks like)

A `verified` event is **current** when `at >= generated.at` (or `generated` is absent).
The tier is computed only from current events:

| Current events | Tier |
|---|---|
| none | `unverified` |
| non-`human:` actors only | `machine-confirmed` |
| at least one `human:<id>` | `human-reviewed` |

Consequences for you, the producer:

- An agent-written concept with no `verified` events is `unverified`. That is the honest
  state; report it.
- Rewriting a concept **after** a human reviewed it drops it back to `unverified` until a
  human confirms the new text. Old `verified` events stay in the file as history.
- **Never** add `verified` events for content you generated. Only a person who actually
  confirmed the content may be recorded as a verifier.

## Index and log files

`index.md` (subdirectory: no frontmatter; root: optional bundle metadata):

```markdown
---
okf_version: "0.3"
title: Plaza FS knowledge base
description: Research, requirements, and decisions for Plaza FS.
---

# Research

* [Syncthing architecture](research/syncthing.md) - How Syncthing organizes devices, blocks, and discovery.
```

- Entries: `* [Title](relative/path) - description` (the concept's `description`).
- A producer that regenerates `index.md` must keep the root frontmatter.

`log.md` (any level, no frontmatter, newest date first):

```markdown
# Update Log

## 2026-12-14
* **Creation**: Added [Syncthing architecture](research/syncthing.md) from research ticket pf-xxxx.
```

Date headings are ISO `YYYY-MM-DD`. Entries are prose.

## Conformance (what `scripts/check` enforces)

A bundle is conformant when:

1. Every frontmatter block in a `.md` file parses as a YAML mapping.
2. Every reserved file (`index.md`, `log.md`) follows the index/log format.

A file without frontmatter is not a concept and is not an error. Unknown types, unknown
keys, and broken links do not break conformance (broken links may be warned about). Your
validator is stricter than the minimum: it also flags concepts with cited-but-undefined
footnotes, malformed timestamps, and missing index entries.
