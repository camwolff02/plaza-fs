---
id: fdo-sw6l
status: in_progress
deps: []
links: []
created: 2026-12-30T00:11:14Z
type: chore
priority: 1
assignee: Cameron Wolff
parent: fdo-yx96
tags: [process, harness]
---
# One fresh-context adversarial review round, then agents merge

Project owner, 2026-12-29: agents may merge PRs in this repo. Before any merge, by any agent in any harness, a fresh-context adversarial agent reviews the PR once; the author addresses every finding; then the agent merges. Only one review round. Make AGENTS.md, skills/review-change, skills/implement-change and every harness entry point say so.

## Acceptance Criteria

AGENTS.md and the review and implement skills state the rule; every harness entry file (CLAUDE.md, .agents, .opencode, .codex if present) routes to it; scripts/check passes


## Notes

**2026-12-30T01:00:56Z**

No requirement applies: this is a process rule, recorded in docs/process/review.md (one round, then merge), not product behaviour.
## Decisions
| Choice | Options | Reason | Req |
| Merge with gh pr merge --squash | squash, merge commit, rebase | one commit per ticket on main, matching earlier PRs | - |
| Close the ticket in the author's next change | close in the PR; after merge on main; next change | a commit on main is forbidden and the PR cannot know it merged | - |
| A person's review is extra, never a replacement | allow a person instead; extra only | the owner asked for an adversarial agent review | - |
| No-GitHub agents record the review in the ticket and hand over a checked merge command | hand over a bare merge; ticket plus checked command | keeps the tables and answers on record and CI checked | - |
| The reviewer brief names the worktree boundary | method only; method plus boundary | a reviewer that plants a bug must not touch another tree | - |
## Evidence
| - | scripts/check --skip fmt --skip clippy --skip test --skip desktop (devenv) | see the commit's gate run | 2nd commit | author (low) |
NOT VERIFIED: .claude/skills links: the agent sandbox cannot write .claude/skills; the owner applies the link fix.
