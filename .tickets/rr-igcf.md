---
id: rr-igcf
status: open
deps: []
links: []
created: 2026-12-23T04:57:24Z
type: bug
priority: 1
assignee: Cameron Wolff
parent: rr-mtaw
tags: [sync]
---
# Reserve names with trailing dots and spaces on Windows

Windows drops trailing dots and spaces, so .plaza./x maps to the state directory there. Treat such names as reserved or invalid. Source: fix round after the independent review, 2026-12-22.

