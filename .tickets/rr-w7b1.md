---
id: rr-w7b1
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
# Split session.rs

crates/plaza-node/src/session.rs is over 1000 lines; split it into dial/accept, index exchange, ACL exchange and request serving. Source: fix round after the independent review, 2026-12-22.

