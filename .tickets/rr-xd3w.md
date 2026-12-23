---
id: rr-xd3w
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
# Move blocking I/O off async tasks in pull, read_range and materialize

FolderEngine::pull, read_range and materialize do file I/O directly on the async task. Use spawn_blocking.

