---
id: dc-p1wi
status: in_progress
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

## Decisions
| Choice | Options | Reason | Req |
| Record the note as an OKF concept in docs/research | (a) OKF concept; (b) agent memory; (c) a section in docs/design | durable, citable and readable by every harness and person; the comparison is research, not design | none applies: analysis only |
| Cite the Syncthing docs from raw.githubusercontent.com/syncthing/docs | (a) raw GitHub source; (b) docs.syncthing.net; (c) no citation | docs.syncthing.net returned HTTP 403 to the fetcher; the GitHub files are the same source text | none applies |
| File the messaging and gossip ideas as new tickets dc-ib5b and dc-wqqo, with notes on pf-glkg, pf-amvs and pf-3zq6 | (a) new idea tickets; (b) notes on existing tickets only; (c) fold into the concept | no existing ticket covered either topic, and the concept is about Syncthing, not messaging | REQ-NET-004 for dc-wqqo; none for dc-ib5b |
| No SPDX line before the concept's frontmatter | (a) none; (b) an SPDX comment first | OKF requires the file to start with ---; scripts/lint-text skips docs/research and the other concepts do the same | REQ-PRJ-005 |

## Evidence
| none applies | devenv shell -- scripts/check --skip worktrees --skip fmt --skip clippy --skip test --skip desktop | text, tickets, docs (OKF strict) and trace passed | 90d7e0b | author (low) |
| none applies | adversarial review (fresh-context agent) | 10 TRACED; 38 HOLDS, 6 DEFECT; 16 COMPLIES, 4 VIOLATES; every finding answered in the fix commit | 90d7e0b | reviewer (moderate) |
Skipped steps: worktrees (mktemp outside the sandbox), fmt, clippy and test (no Rust changed), desktop (npm registry blocked).
