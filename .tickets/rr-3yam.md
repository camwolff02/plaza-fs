---
id: rr-3yam
status: open
deps: []
links: []
created: 2026-12-24T02:29:00Z
type: chore
priority: 3
assignee: Cameron Wolff
tags: [ci, macos]
---
# macOS CI jobs miss GitHub-hosted runners

macos-15 jobs often get no hosted runner: GitHub cancels them after 15 minutes with 'The job was not acquired by Runner of type hosted even after multiple attempts'. Around PR 12 this happened on 3 of 5 macOS jobs, and pf-2svn recorded the same on macos-14. Options: another macOS runner label, fewer macOS jobs per run (for example macOS desktop only on main), or a self-hosted runner.

## Acceptance Criteria

macOS jobs get a runner on 5 consecutive CI runs, or the workflow records which macOS checks run where and why.

