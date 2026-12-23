---
id: rr-pyfq
status: open
deps: []
links: []
created: 2026-12-23T03:07:03Z
type: bug
priority: 2
assignee: Cameron Wolff
parent: rr-mtaw
tags: [node]
---
# Check large concurrent index exchange cannot stall

Two peers sending large indexes at the same time may each block on a full send buffer. Inferred from the code, no test shows it. Write a cluster test, then fix if it stalls. Source: plaza-node integration report, 2026-12-22.

