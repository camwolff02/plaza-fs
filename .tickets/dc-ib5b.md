---
id: dc-ib5b
status: open
deps: []
links: []
created: 2026-12-29T23:27:11Z
type: feature
priority: 4
assignee: Cameron Wolff
tags: [idea, messaging, streams]
---
# Design a first messaging system on Plaza

When work starts on messaging over Plaza, read the iroh chat example (https://docs.iroh.computer/examples/chat). It builds a terminal chat on iroh-gossip: a room is a random 32-byte TopicId; a ticket (topic id plus endpoint addresses, JSON then base32) lets peers join with subscribe_and_join; each message carries a random nonce because gossip drops identical payloads. Gaps to close for Plaza: the example uses n0 address lookup, which ADR-0021 excludes; its messages are unsigned with a self-declared sender, while Plaza must bind each message to a device certificate and persona (REQ-SEC-001) and gate rooms by the folder ACL (REQ-SHR-005). Related: pf-glkg (capability-scoped stream extension), pf-amvs (realtime collaboration). No requirement yet.

## Acceptance Criteria

A spec or ADR decides the messaging transport (gossip topic, PXP stream or both), message signing and room membership

