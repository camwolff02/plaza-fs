---
id: pf-orop
status: closed
deps: [pf-gr3g]
links: []
created: 2026-12-15T07:35:43Z
type: feature
priority: 1
assignee: cam
tags: [iroh, quic, networking]
---
# Integrate Iroh QUIC peer sessions for Plaza Protocol v1

Implement Iroh-backed Plaza Protocol v1 handshakes and authorized manifest/block exchange, including relay-capable configuration.

## Acceptance Criteria

Two endpoints complete authorized sync over a test transport and reject unauthorized peers.


## Notes

**2026-12-17T01:53:58Z**

Completed in commit 15e39da: persistent Iroh identity, repository-bound allowlist handshake, bounded request/response transport, and paired/unpaired integration tests. The CLI consumes it for real two-peer folder synchronization.
