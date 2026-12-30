---
id: pf-amvs
status: open
deps: [pf-mijh, pf-g0xz]
links: []
created: 2026-12-18T05:24:45Z
type: feature
priority: 3
assignee: cam
tags: [agents, collaboration, realtime, future]
---
# Enable realtime multi-agent collaboration over Plaza with chosen collaborators

A capability-scoped development group of chosen collaborators (never the public network), each with multiple machines and a swarm of agents per machine. Agents share a Plaza repository workspace with realtime sync, see each other's changes and conflict copies, and continuously flash new dev-build versions (frontend and backend) to group dev installs, with telemetry flowing back on the same infrastructure.

## Acceptance Criteria

Invited collaborators form a development group with scoped grants, participant machines run agent swarms against a shared realtime-synced workspace, group dev installs receive flashed updates through the Plaza-native distribution path, diagnostics flow back through the Plaza-native telemetry path, and the design cites the existing capability and stream research.


## Notes

**2026-12-18T05:25:03Z**

Direction from cam, 2026-12-18: collaboration groups are invite-only among friends chosen for Plaza development - never open to the Plaza network at large. Vision: each collaborator runs multiple machines with one agent swarm per machine; agents collaborate in realtime over Plaza, flash dev-build updates (frontend and backend) to group installs as they iterate, and receive telemetry back over the same path. Dogfooding should rapidly improve Plaza.

**2026-12-29T23:27:27Z**

A first messaging system is tracked in dc-ib5b (iroh chat example, https://docs.iroh.computer/examples/chat).
