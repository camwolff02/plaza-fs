---
id: rr-86uc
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
# Reject same-epoch hostile lease announcements

A lease announcement at the same epoch from a non-holder is accepted. Only a signed LeaseTransfer from the holder may change the holder at an epoch.

