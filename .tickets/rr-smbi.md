---
id: rr-smbi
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
# Stream API and DAV writes to disk

Control API and WebDAV writes buffer the whole body in memory, up to 256 MiB. Stream to a temp file in the folder instead. Source: plaza-node integration report, 2026-12-22.

