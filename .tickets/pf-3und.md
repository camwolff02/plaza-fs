---
id: pf-3und
status: open
deps: [pf-pppe, pf-mijh, pf-g0xz, pf-amvs]
links: []
created: 2026-12-18T05:24:45Z
type: epic
priority: 2
assignee: cam
tags: [dev, architecture, future, dogfooding]
---
# Dogfood Plaza: development workflows on Plaza's own architecture

Rebuild and extend the temporary development channel on Plaza itself: distribute and install applications over the Plaza network the way HTTPS distribution works today, carry development logs and telemetry through realtime sync or streams, and enable realtime multi-agent collaboration among chosen collaborators. Dogfooding these workflows drives Plaza's improvement.

## Acceptance Criteria

Apps can be distributed and installed peer to peer through Plaza, development telemetry flows through Plaza instead of temporary exporters, invited collaborators with agent swarms iterate together in realtime, and the superseded parts of the temporary channel are retired.


## Notes

**2026-12-18T05:25:03Z**

Direction from cam, 2026-12-18: end state is that third-party apps built on Plaza are distributed and installed over the Plaza network the way HTTPS distribution works today, and development logs and telemetry flow through Plaza via realtime sync or streams. This epic supersedes the temporary channel in pf-n0eb.

**2026-12-22T01:45:28Z**

Dogfood horizon from owner: Plaza should eventually replace the owner's home server and related home infrastructure, while also hosting Plaza's own development; use this as a readiness outcome alongside the existing development workflow work.
