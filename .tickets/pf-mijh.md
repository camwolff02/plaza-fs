---
id: pf-mijh
status: open
deps: [pf-pppe]
links: []
created: 2026-12-18T05:24:45Z
type: feature
priority: 3
assignee: cam
tags: [apps, distribution, future]
---
# Distribute and install Plaza applications over the Plaza network

Package a Plaza application as a signed, content-addressed artifact set and distribute it between peers through Plaza itself, so apps install from the Plaza network the way apps install from HTTPS today. Trust and capability model follow the scoped-capability decisions (ADR-0006 lineage).

## Acceptance Criteria

An application artifact set is published to the Plaza network, discovered by a peer, verified on receipt, and installed with an explicit capability grant; refusal and removal work; a decision record documents the trust model; the gate stays green.

