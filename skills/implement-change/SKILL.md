---
name: implement-change
description: Implement one ticket end to end, from claim to merged pull request, with trace citations, the gate and evidence rows. Use for any code, spec or docs change in this repository.
---
<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Implement a change

Do one ticket at a time. Keep the change under about 400 changed lines. Run every command
from the root of your nested agent worktree. Rules are in [AGENTS.md](../../AGENTS.md); the lifecycle is in
[docs/process/lifecycle.md](../../docs/process/lifecycle.md).

## Steps

1. **Inspect and isolate.** Find a ticket read-only with `scripts/tk ls` and `scripts/board`.
   Before any repository mutation, create a nested worktree with
   `scripts/agent-worktree create <unique-name>`, enter its printed path, and run
   `scripts/agent-worktree check`. Do not switch or edit the user's primary checkout.
   Inside the worktree, if no ticket covers the work, create one: `scripts/tk create "title" -t task -d "..." --acceptance "..."`.
   A ticket spanning several changes becomes an epic with child tickets.
2. **Claim it.** `scripts/tk start <id>` in the isolated worktree. The helper creates the
   `worktree-<name>` topic branch; use an existing nested worktree only after checking it.
   Never commit on `main` or reuse another agent's worktree without authorization.
3. **Read what it serves.** `scripts/tk show <id>` lists `reqs:`. Read each requirement in
   `docs/requirements/` and the spec sections that cite it (`grep -rn REQ-XXX-NNN spec docs`).
   If `reqs:` is empty, add the requirement, or write in the ticket why none applies.
4. **Look for what exists.** Before a new helper: `grep -rn "fn <name>" crates/`. Put a bug
   fix where every caller routes through it.
5. **Change in this order:** spec (and `spec/proto/plaza.proto`, vectors), then code, then tests.
   Pure logic goes in `plaza-core` (see [write-proof](../write-proof/SKILL.md)).
6. **Cite.** Mark the implementing item `// REQ-SYN-002`. Mark each test or proof
   `// verifies REQ-SYN-002`. Add the ID to the spec section.
7. **Run the gate.** `scripts/check`. Fix until it prints `check: all steps passed`. For
   work that touches proofs, cluster tests or the UI, run `scripts/check --full`. Quote the
   command and its last lines. Name any step you skipped and why.
8. **Rebuild the trace.** `scripts/trace`, then `scripts/trace --check`. Commit the updated
   `docs/requirements/trace.md`.
9. **Write the ticket record.** Fill these sections with `scripts/tk add-note <id> "..."`:
   - `## Decisions`: one row per choice nobody asked for (choice, options, reason, req id),
     or `NO AGENT DECISIONS: <why>`.
   - `## Evidence`: one row per requirement in `reqs:`:
     `| REQ-SYN-002 | scripts/check | all steps passed | <commit> | author (low) |`.
     A check you could not run is `NOT VERIFIED: REQ-SYN-002: <reason>`.
   An author's own claim is the weakest evidence. A reviewer's row or an executed check
   raises it.
10. **Update docs.** If the change touched a command, a layout or a decision, follow
    [update-docs](../update-docs/SKILL.md). A new decision is an ADR in `docs/decisions/`.
11. **Commit.** One focused commit message that names the ticket id and requirement ids.
    Do not stage files you did not change.
12. **Open the pull request** against `main`. Put the evidence rows in its description.
    After every push, follow [Monitor pull request CI](#monitor-pull-request-ci) until
    the current head has passed its CI and required checks. Do not hand off merely because CI
    has started or a temporary runner failure occurred.
13. **Review, once.** Start a fresh-context agent that has not seen your conversation (a new
    session or a subagent) and give it only the branch or pull request,
    [review-change](../review-change/SKILL.md) and the worktree boundary (it works read-only,
    in its own worktree or an exported copy). Answer every `DEFECT`, `UNTRACED` and
    `VIOLATES` row and every other finding in the pull request: fixed (with the commit) or not
    a defect (with the reason). Do not run a second review round.
14. **Merge and close.** When every row is answered and CI on the current head is green,
    merge it yourself (`gh pr merge <pr> --squash`), then `scripts/tk close <id>` in the next
    change. Without GitHub access, follow the fallback in the rule. An unfinished ticket stays
    open with a note that says what is left. The rule is
    [one round, then merge](../../docs/process/review.md#one-round-then-merge).

## Monitor pull request CI

Use the authenticated `gh` CLI from an environment with network access. This is an active
part of the author's task, including harness and documentation changes. If a script or an
allowed sub-agent watches for you, the author still owns the result and reports it in the
current user session. A detached process that cannot notify the session is not completion.

1. After opening a PR and after every subsequent push, record the PR number, URL, and
   `gh pr view <pr> --json headRefOid,baseRefName,state,mergeStateStatus,reviewDecision`.
   Watch the current head, not an earlier passing commit. Poll at intervals of about 30 seconds:
   `gh pr checks <pr> --json name,bucket,state,startedAt,completedAt,link`, and use
   `gh pr checks <pr> --required --json name,bucket,state,startedAt,completedAt,link`
   to identify required checks. Inspect all CI jobs, including non-required jobs. JSON mode can succeed even when a check failed; inspect each bucket and the head explicitly.
   An empty or missing required check is pending, not a pass. Re-read the head before reporting
   success, and restart observation if it changed. Check all required contexts against branch
   protection or GitHub's merge status; do not infer success from a partial list.
2. Keep the user informed in the session while checks run. As soon as all CI and required checks
   on the current head pass, say so in the session, cite the PR or run, and continue independent
   review and merge steps. If review, branch protection, or a later push changes the result,
   report that state accurately. A pending, cancelled, skipped, missing, or stale check is not
   evidence that the requested checks passed.
3. Inspect any CI failure immediately, including failures in non-required jobs. `gh run view <run-id> --job <job-id> --log-failed` shows
   completed failures; if the run is still active, use `gh api` for that job's logs and check-run
   annotations. Fix defects within the ticket, rerun appropriate local checks in `devenv`, push,
   and resume monitoring the new head. Do not weaken tests, proofs, required checks, or branch
   protection to obtain a green result.
4. Investigate a queued job or a job without observable step progress after 10 minutes, then
   inspect again at least every 10 minutes while it remains pending. Use the job details and
   annotations to distinguish slow work, a blocked dependency, and unavailable runners; elapsed
   time alone is not proof of a hang. A running compilation or proof may legitimately take
   longer. Report the evidence and what is being done in the session.
5. For a confirmed transient infrastructure failure, retry the affected job or failed jobs,
   preserving the same commit and checks, and watch the retry. If it recurs, investigate available
   runner capacity, configuration, and permissions; implement and push an authorized fix when
   possible. Do not repeatedly rerun without new evidence or silently wait forever. If an external
   service, unavailable access, or an independent review genuinely blocks progress, report the
   exact job, observed error, attempted remedies, and next action; leave the ticket open. Do not
   claim the PR or task complete while required checks remain unresolved.

## Done looks like

- `scripts/check` output quoted, and `--full` quoted where it applies.
- `scripts/trace --check` passes.
- The current PR head passed CI and all required checks, and the result was reported in the session.
- Every requirement in `reqs:` has an evidence row or a `NOT VERIFIED` line.
- No em dash, no new dependency without a decision line, no defect fixed outside the ticket.
- The ticket has notes, and is closed only after merge.

## When to stop and ask

Stop and write the question in the ticket (`scripts/tk add-note`) when the work needs a
design choice, a security judgment, or a change to an `accepted` or `baselined` requirement.
Never weaken a proof, test or lint to pass the gate.
