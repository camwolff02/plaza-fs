---
id: rr-7roh
status: open
deps: []
links: []
created: 2026-12-23T04:57:24Z
type: bug
priority: 2
assignee: Cameron Wolff
parent: rr-mtaw
tags: [sync]
---
# Make conflict copy naming atomic

The check that a conflict name is free and the rename are separate steps; use a no-replace rename (renameat2 RENAME_NOREPLACE, or link then unlink). Source: fix round after the independent review, 2026-12-22.

