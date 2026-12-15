---
name: grounded-research
description: Research a question and record the findings in an Open Knowledge Format (OKF) v0.3 bundle, with per-claim source citations and an honest trust tier. Use when the user asks to investigate, research, look into, or verify a technical fact for this repo; when a research ticket in .tickets/ is being worked; or when a design decision needs a grounded, citable fact. Look up the local knowledge bundle first, search the web only for the gaps, and record findings in docs/ with sources and footnotes.
license: Apache-2.0
metadata:
  version: "0.1.0"
  publisher: plaza-fs
---

# Grounded research

This skill answers a research question and writes the answer into the repo's OKF v0.3
knowledge bundle (`docs/`), so that later agents and humans can find it, cite it, and know
how much to trust it. It is the "record and cite" side of the knowledge loop; reading the
bundle back is a plain `grep`/`read` of `docs/`, guided by `docs/index.md`.

The specification is [OKF v0.3 SPEC.md](https://github.com/open-knowledge-format/open-knowledge-format/blob/main/SPEC.md).
[references/okf-cheatsheet.md](references/okf-cheatsheet.md) lists the exact producer rules.
[references/trust.md](references/trust.md) gives the trust, freshness, and conflict rules for
reporting what you found.

## Rules

1. **Knowledge base first.** Before any web search, search the local bundle
   (`grep -ri "<term>" docs/ --include="*.md"`) and read the matching concepts. The bundle
   is the cache of what the project already knows. If a concept already answers the question
   and is not stale, use it and cite it; research only the remaining gaps. Never re-derive
   with the web what the bundle already holds.
2. **Every claim gets a source.** Each factual claim in a concept body is followed by a
   Markdown footnote whose label is the `id` of a `sources` entry. A claim with no source
   footnote is not recorded: either find a source or mark it as analysis (your own
   inference, labeled as such).
3. **Prefer primary sources.** Vendor docs, specs, RFCs, papers, and source code over
   blogs and forum posts. Record what each source is; do not let a secondary source stand in
   for a primary one silently.
4. **Never fabricate trust.** You are an agent. Record `generated: { by: <your actor>, at: <now> }`
   and nothing more. Do not add `verified` events, and never use a `human:` actor for content
   you generated. The trust tier of your output is `unverified` until a person confirms it;
   report it as such.
5. **No invented dates.** `stale_after` only if a review date is actually known, or the
   project convention in `docs/okf-conventions.md` defines a review window for this kind of
   source. Never invent a `last_modified` for a source you did not observe.
6. **Keep diffs small.** When updating an existing concept, change only what changed, update
   `generated.at` only if the content meaning changed, and keep existing keys and sources.
7. **The bundle stays conformant.** `scripts/check` (which runs the OKF validator) must pass
   after your change. Frontmatter must parse as a YAML mapping; timestamps are quoted RFC
   3339; the nearest `index.md` gets an entry; `docs/log.md` gets a dated entry.

## Workflow

1. **Scope.** Read the research ticket (`scripts/tk show <id>`) and the topic entry in
   `docs/research/plan.md`. Write the question down as one or more concrete sub-questions.
2. **Check the cache.** `grep -ri "<term>" docs/ --include="*.md"` plus a read of
   `docs/index.md`. List which sub-questions the bundle already answers, with the concept
   path, its `status`, its trust tier (see [references/trust.md](references/trust.md)), and
   whether it is stale (`stale_after` vs today).
3. **Research the gaps.** Web search for each unanswered sub-question. For every source you
   use, note: URL, title, author if shown, last-modified date if shown, and whether it is
   primary. Record what you actually saw; do not fill in fields you did not see.
4. **Record findings.** For each topic, create or update a concept in
   `docs/research/<slug>.md` using [templates/concept.md](templates/concept.md). Every
   factual claim ends with `[^<source-id>]`. Your own analysis is labeled as analysis and
   gets no source footnote. Set `status: stable` only when the finding is complete and
   cited; `draft` while it is partial.
5. **Index and log.** Add or update the entry in the nearest `index.md`
   (format in [templates/index-entry.md](templates/index-entry.md)) and append a dated
   entry to `docs/log.md`.
6. **Close the loop.** Update the topic in `docs/research/plan.md`: mark it done, link the
   concept, and record the verdict (adopt / adapt / inspire / ignore) that the design phase
   will consume. If the ticket covers the topic, add a note with the concept path
   (`scripts/tk add-note <id> "..."`).
7. **Report.** Answer the original question in your reply. For every concept you used or
   wrote, state: path, trust tier, staleness, and the source(s). Name the sub-questions that
   remain unanswered.
8. **Gate.** Run `scripts/check`. Report the output; say which steps could not run and why.

## When you are answering from the bundle (no research needed)

Apply the consumer rules in [references/trust.md](references/trust.md): answer from the
concepts, report the tier and freshness of each one, show `deprecated` concepts only when
they are the best match (and point at `superseded_by`), and never read a file outside the
bundle root to resolve a link.
