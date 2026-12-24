---
id: rr-qg49
status: open
deps: []
links: []
created: 2026-12-23T05:07:56Z
type: chore
priority: 2
assignee: Cameron Wolff
parent: rr-mtaw
tags: [node]
---
# Reuse plaza-sync safe_target in the DAV gateway

dav.rs has a local copy of the symlink-parent check; make plaza_sync safe_target public and use it. Source: fix round after the independent review, 2026-12-22.

