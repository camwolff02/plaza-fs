---
name: review-change
description: Review a change with a trace table and a correctness table, symmetric verdicts and a distribution line. Use when asked to review a pull request or branch; the reviewer must not be its author.
---
<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Review a change

Method: [docs/process/review.md](../../docs/process/review.md). You judge. A verdict that
costs you less will win too often, so every verdict here costs the same.

## Rules

- **You must not be the author, and you start fresh.** If you wrote or edited the change, or
  you hold the author's conversation, stop and ask for a fresh reviewer. Read the diff and the
  trace sources, not the author's explanation.
- **You are adversarial.** Look for defects. This is the only review round
  ([one round, then merge](../../docs/process/review.md#one-round-then-merge)), so report
  everything now.
- Table **every** item, not only failures.
- Every row has one verdict, one sentence of reason and one citation, whichever verdict.
- There is no middle verdict. Do not write "partially" or "mostly".
- End with a distribution line. If it is 0% or 100% over five or more rows, add one
  sentence on why that is plausible.

## Steps

1. **Get the diff.** `git diff origin/main...HEAD --stat`, then `git diff origin/main...HEAD`.
2. **Read the trace sources first, not the author's explanation:** the ticket
   (`scripts/tk show <id>`), the requirements in its `reqs:`, and the spec sections they cite.
3. **Trace table.** One row per changed hunk. Verdicts: `TRACED` or `UNTRACED`.
   ```
   | hunk | verdict | reason | cite |
   | crates/plaza-sync/src/pull.rs:120-188 | TRACED | verifies each block hash | REQ-SYN-002 |
   | crates/plaza-node/src/node.rs:40-52 | UNTRACED | retry limit 5 no requirement states | - |
   ```
4. **Correctness table.** One row per changed function. Verdicts: `HOLDS` or `DEFECT`.
   A `DEFECT` row gives a concrete input and the wrong outcome.
   ```
   | function | verdict | reason | cite |
   | pull::assemble | HOLDS | rejects a block whose hash differs, test covers it | pull.rs:150 |
   ```
5. **Rules table.** One row per rule in [engineering-rules.md](../../docs/process/engineering-rules.md)
   (`COMPLIES` or `VIOLATES`), and list every panic path (`unwrap`, `expect`, index, `unreachable`)
   in the diff as `file:line`.
6. **Run the gate yourself.** `scripts/check` (and `--full` if proofs or the UI changed).
   Quote the last lines. A check that did not run is stated, not skipped.
7. **Plant a bug** for any new proof or test of non-trivial logic: change one comparison in
   the code under test and confirm the check fails. Restore it (`git checkout -- <file>`).
8. **Distribution line:** `Distribution: 7 TRACED, 1 UNTRACED; 9 HOLDS, 0 DEFECT; 12 COMPLIES, 0 VIOLATES`.
9. **Write the result** in the pull request: the three tables, the gate output, the distribution line.
10. **Hand back.** End with the blocking findings (each `DEFECT`, `UNTRACED` or `VIOLATES`
    row) and the non-blocking notes. The author answers every row; there is no second round.

## Done looks like

- Every changed hunk and function has a row.
- A distribution line is present.
- The gate output is quoted.
- Your name is not the author's.
