<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Reviews

A review is a pass that judges. Any judging pass offers two or more verdicts, and the
verdict that costs the reviewer less effort wins far more often than it should. A
review that writes "looks good" for most items and a paragraph for the few it rejects
has made "looks good" free. Nothing downstream can tell a careful pass from a rubber
stamp.

## The rule: every verdict costs the same

- **Table every item judged**, not only the failures.
- **Both verdicts write the same artifact**: one sentence of reasoning and one citation
  (a file and line, a spec section, a test name).
- **State the distribution** as a line at the end: `Distribution: 7 TRACED, 1 UNTRACED`.
  A rate of 0% or 100% over five or more rows needs one more sentence saying why that is
  plausible.
- **There is no middle verdict.** "Partially" takes most rows when it is offered.

## Trace review

The reviewer reads the diff and the trace sources only: the ticket, the requirements it
lists, and the spec sections they cite. It does not read the author's explanation
first. For each changed hunk the reviewer writes exactly one row:

```
| hunk | verdict | reason | cite |
| crates/plaza-sync/src/pull.rs:120-188 | TRACED | assembles blocks and verifies each hash | REQ-SYN-002 |
| crates/plaza-node/src/node.rs:40-52 | UNTRACED | adds a retry limit of 5 that no requirement or decision states | - |
```

An UNTRACED hunk is resolved either by adding the requirement or decision it needs, or
by removing the hunk.

## Correctness review

For each changed function the reviewer writes one row: `HOLDS` or `DEFECT`, a sentence,
and a citation. A `DEFECT` row gives a concrete input and the wrong outcome. It also
checks the engineering rules ([engineering-rules.md](engineering-rules.md)) and lists
every panic path it finds, new or old, as `file:line`.

## After the review

The author answers every row: fixed (with the commit), or not a defect (with the
reason). The reviewer, or a second reviewer, confirms the answers. Both tables go in
the pull request.
