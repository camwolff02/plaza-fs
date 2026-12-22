---
id: pfgg-pjhr
status: closed
deps: []
links: []
created: 2026-12-22T02:57:14Z
type: chore
priority: 2
assignee: cam
---
# Prefer usable tools for repository workflows

## Acceptance Criteria

The harness skill tells agents to verify available tool routes and use an authenticated CLI when an app connector is unavailable; the instruction avoids repeated attempts through disabled connectors and is validated by the project gate.


## Notes

**2026-12-22T02:59:04Z**

Updated improve-harness guidance to verify live tool access and use authenticated gh when connector unavailable; scripts/check passed.
