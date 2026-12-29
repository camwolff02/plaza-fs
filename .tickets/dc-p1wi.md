---
id: dc-p1wi
status: closed
deps: []
links: []
created: 2026-12-29T23:27:11Z
type: research
priority: 3
assignee: Cameron Wolff
tags: [research, syncthing]
---
# Record where Plaza aligns with and diverges from Syncthing

Save the Syncthing feature comparison as a cited concept in docs/research, including the Syncthing features Plaza does not plan to adopt. No requirement applies: this records analysis, it changes no behavior.

## Acceptance Criteria

docs/research/syncthing-alignment.md exists, is indexed and logged, and scripts/check passes


## Notes

**2026-12-29T23:30:53Z**

Evidence: no requirement applies (analysis only). | docs/research/syncthing-alignment.md | scripts/check --skip worktrees --skip fmt --skip clippy --skip test --skip desktop | all run steps passed (text, tickets, docs, trace) | this commit | claude-code/opus-5.5, very low |
Skipped steps: worktrees (mktemp outside the sandbox), fmt/clippy/test (rustup cannot write ~/.rustup in the sandbox), desktop (npm registry blocked); none covers files this change touches.
Decisions:
| Choice | Why |
| Record the note as an OKF concept in docs/research, not an agent memory | durable, citable, readable by every harness and person |
| Cite Syncthing docs from raw.githubusercontent.com/syncthing/docs | docs.syncthing.net returned HTTP 403 to the fetcher; same source text |
| New idea tickets dc-ib5b (messaging) and dc-wqqo (gossip discovery) plus notes on pf-glkg, pf-amvs, pf-3zq6 | no existing ticket covered either topic; the notes link the related ones |
| Concept has no SPDX line before its frontmatter | OKF requires the file to start with ---; existing concepts do the same and lint-text passes |
