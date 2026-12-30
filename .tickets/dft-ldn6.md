---
id: dft-ldn6
status: open
deps: []
links: []
created: 2026-12-30T00:29:19Z
type: task
priority: 3
assignee: Cameron Wolff
tags: [decisions, sharing, backup]
---
# Decide ADR-0006's status: storage grants need a requirement or the ADR is superseded

ADR-0006 (accepted for the prototype) defines read, write, manage and store authority with key epochs and storage-only replica targets. ADR-0012 replaced the roles with viewer, editor, manager and owner, and no current requirement covers the store grant or replica targets (docs/research/syncthing-alignment.md). Either add requirement rows for the storage grant and encrypted replicas, or mark ADR-0006 superseded by ADR-0012 and move the backup design to a research or future ticket. Found by the adversarial review of PR #18, 2026-12-29.

## Acceptance Criteria

ADR-0006 is marked superseded or its storage design has requirement rows, and docs/decisions/index.md agrees


## Notes

**2026-12-30T00:29:19Z**

No requirement applies yet: the ticket decides whether one is needed.
