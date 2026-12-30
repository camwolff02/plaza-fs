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

## One round, then merge

Every pull request gets exactly one adversarial review before it merges, whoever wrote it
and in whatever harness.

- **Fresh context.** The reviewer is a new agent session or subagent that did not write or
  edit the change and has not seen the author's conversation. Its brief names the branch or
  pull request, this method, and the worktree boundary in [AGENTS.md](../../AGENTS.md): the
  reviewer works read-only, in its own nested worktree or an exported copy. It carries none
  of the author's summary, reasoning or expected verdicts. A person's review may be added; it
  does not replace the agent review. A run that does not return the three tables is not a
  round; run it again.
- **Adversarial.** The reviewer's job is to find defects, not to approve. It runs
  [review-change](../../skills/review-change/SKILL.md) in full, including the gate and a
  planted bug for new tests.
- **One round.** The author answers every `DEFECT`, `UNTRACED` and `VIOLATES` row and every
  other finding: fixed (with the commit), or not a defect (with the reason). The answers go in the pull request next to the tables. No second
  review round is run on the fixes; the author's own gate run and CI cover them.
- **Then merge.** When every row is answered and CI on the current head is green, the
  author agent merges the pull request itself (`gh pr merge <pr> --squash`), then closes the
  ticket in its next change. An agent that cannot reach GitHub records the tables and its
  answers in the ticket (`scripts/tk add-note`), hands the user the text to post with
  `gh pr comment <pr> --body-file <file>`, and hands over
  `gh pr checks <pr> --required && gh pr merge <pr> --squash`, saying that it did not see CI.
