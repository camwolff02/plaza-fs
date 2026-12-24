<!-- SPDX-License-Identifier: CC-BY-4.0 -->
<!-- Template: a research finding concept. Copy to docs/research/<slug>.md, fill the
     placeholders, delete this comment and any line that does not apply. Every factual
     claim in the body must end with a footnote [^<source-id>] whose id matches a sources
     entry. Your own analysis is labeled "Analysis:" and gets no footnote. -->
---
type: Research Finding
title: <One-line name of the finding>
description: <One sentence: what this tells you and when to read it.>
tags: [<topic>, <area>]
status: draft # draft while partial, stable when complete and cited
generated: { by: <agent>/<version>, at: "<YYYY-MM-DDTHH:MM:SSZ>" }
# stale_after: "<YYYY-MM-DDTHH:MM:SSZ>" # only per the review window in docs/okf-conventions.md
sources:
  - id: <stable-short-id>
    resource: https://<url>
    title: <Source title as shown on the page>
    # author: <actor>            # only if shown
    # last_modified: "<ts>"      # only if observed
# verified:                      # NEVER add this for agent-generated content
  # - { by: "human:<id>", at: "<ts>" }
---

# Summary

<What the finding says, in your own words. Claims end with [^<stable-short-id>].>

# Details

<The substance: how it works, numbers, trade-offs. One claim per sentence, each with its
footnote. Label your inferences: Analysis: <...>.>

# Implications for Plaza FS

<What this means for the design. This section is analysis, not sourced fact.>

# See also

* [<Related concept>](<relative-path>) - why it is related.

[^<stable-short-id>]: <Source title>
