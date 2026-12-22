---
id: pf-o5lu
status: closed
deps: []
links: []
created: 2026-12-22T02:32:38Z
type: task
priority: 2
assignee: cam
---
# Run ticket dependency-cycle detection in the project gate

## Summary

Make `scripts/check` reject cycles in ticket dependencies and document this gate behavior.

## Definition of Done

- `scripts/check` runs `scripts/tk dep cycle` and fails with the cycle details when a cycle
  exists.
- `docs/tickets.md` and `docs/log.md` describe the updated gate.
- The normal gate passes with the current ticket graph, and a temporary cyclic fixture makes
  the gate's cycle check fail.


## Notes

**2026-12-22T02:39:49Z**

Added ticket dependency-cycle detection to scripts/check; verified cycle fixture rejection and full gate success.
