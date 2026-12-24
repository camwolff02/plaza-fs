---
id: rr-ww4e
status: open
deps: []
links: []
created: 2026-12-23T05:07:56Z
type: bug
priority: 2
assignee: Cameron Wolff
parent: rr-mtaw
tags: [node]
---
# Remember sent grants across restarts and resend on the receive side

The resend of a full Index after a grant widens uses an in-memory map, so a widening during a restart is missed; the receiving side does not ask again. Source: fix round after the independent review, 2026-12-22.

