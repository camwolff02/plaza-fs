---
id: fdo-sw6l
status: open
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

