---
id: rr-m6v7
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
# Answer FORBIDDEN in handle_lease_request

handle_lease_request never returns FORBIDDEN; the caller must check the role. Move the role check into the engine so every caller is covered.

