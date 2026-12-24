<!-- SPDX-License-Identifier: CC-BY-4.0 -->
---
type: Decision
title: "ADR-0001: Docs: an OKF v0.3 bundle"
description: "How the project records durable knowledge: a single OKF v0.3 bundle with per-claim citations and honest trust tiers."
tags: [decision, adr, docs, okf]
status: "superseded in part by ADR-0010: OKF now applies to docs/research only"
generated: { by: opencode/qwen3.8-27b, at: "2026-12-14T21:30:00Z" }
sources:
  - id: okf-spec
    resource: https://github.com/open-knowledge-format/open-knowledge-format/blob/main/SPEC.md
    title: "OKF v0.3 specification"
---

# ADR-0001: Docs: an OKF v0.3 bundle

Status: accepted. Date: 2026-12-14. Decision-makers: project owner (stated in the
founding request, not yet re-reviewed).

Superseded in part by: [ADR-0010](adr-0010-spec-first-repository-layout.md): OKF now applies to docs/research only.

## Context and problem

Plaza FS is built by multiple agent harnesses and humans over time. Durable knowledge
(what is known, what is decided, and why) has to be readable by any of them without a
shared service, and a reader has to be able to tell how far to trust any given claim.
The previous sketch project used OKF v0.2; the format has since advanced to v0.3.[^okf-spec]

## Decision drivers

* Machine-readable knowledge: concepts with frontmatter, not free-form prose.
* Per-claim traceability: every factual claim cites a source; the reader can check it.
* Honest trust: the format's trust tiers must reflect who actually reviewed what.
* One validator as the gate: conformance is checkable by `scripts/check`, not by eye.
* Continuity with the sketch: the team already works in this shape; v0.3 is the current
  version of the same idea.

## Considered options

* OKF v0.3 bundle, validated by a dedicated script, conventions in the bundle itself
* OKF v0.2 bundle (the version the sketch used)
* Plain markdown with no format, no validator

## Decision outcome

Chosen option: OKF v0.3. It is the current version of the format the team already uses,
it adds the trust and provenance machinery the project needs (trust tiers, `generated`,
`verified`, `stale_after`), and it is checkable: `scripts/okf_validate.py` implements the
conformance rules of section 11.[^okf-spec]

## Consequences

* `docs/` is the single knowledge bundle; conventions are stated in
  [okf-conventions](../okf-conventions.md), not repeated in each harness config.
* Every factual claim carries a footnote to a `sources` entry; unsourced claims stay
  `draft` or are labeled as analysis.
* Agent-generated content never carries a `verified` event; trust tiers are earned by
  human review.
* The gate grows a step (`scripts/check` runs the validator in strict mode); doc changes
  are claimed done only with it green.
* New and edited concepts need full frontmatter; the validator warns on gaps.

[^okf-spec]: OKF v0.3 specification, <https://github.com/open-knowledge-format/open-knowledge-format/blob/main/SPEC.md>
