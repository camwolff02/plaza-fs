---
name: finish-ticket
description: Close out a ticket after the work is done. Use when the user says a ticket is finished, to close it, or after implementing one.
---

1. Run `scripts/check`. Report the command and its output; name any step that could not run.
2. Re-read the ticket (`scripts/tk show <id>`) and confirm each acceptance criterion is met.
   If one is not, say so and leave the ticket open with `scripts/tk add-note <id> "..."`.
3. Run the `update-docs` skill if the change touched commands, prerequisites, architecture,
   or behaviour.
4. `scripts/tk close <id>`. Follow-ups you did not do get their own ticket and a `TODO(pf-xxxx)` comment.
5. Tell the user which `.tickets/` and doc files changed. Commit on the topic branch, push it, and open a PR. Have another agent review it, resolve
   findings, merge after checks pass, and verify the merge landed on `origin/main`.
