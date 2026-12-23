---
id: rr-ysg8
status: closed
deps: []
links: []
created: 2026-12-23T00:39:33Z
type: bug
priority: 2
assignee: Cameron Wolff
parent: rr-mtaw
tags: [sync]
---
# Reject non-NFC file names

plaza-sync accepts names that are not NFC normalized; two devices can then hold the same visible name twice. Normalize or reject per spec/pxp-v1.md.

