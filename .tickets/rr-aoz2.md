---
id: rr-aoz2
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
# Tidy discovery responses and expiry

Discovery answers 204 for a dropped older announcement, and sweeps expired entries only when the store is full. Rate limits key on the TCP peer, so behind a reverse proxy all clients share one limit. Source: fix round after the independent review, 2026-12-22.

