---
id: rr-2ab7
status: open
deps: []
links: []
created: 2026-12-23T00:39:34Z
type: bug
priority: 2
assignee: Cameron Wolff
parent: rr-mtaw
tags: [sync]
---
# Persist pending ACL ops

AclLog holds ops whose parents are missing in memory only; a restart loses them until the peer resends.

