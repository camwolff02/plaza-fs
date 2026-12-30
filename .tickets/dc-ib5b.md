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

When work starts on messaging over Plaza, read the iroh chat example (https://docs.iroh.computer/examples/chat). It builds a terminal chat on iroh-gossip: a room is a random TopicId (32 bytes per the iroh-gossip README, https://github.com/n0-computer/iroh-gossip); a ticket (topic id plus endpoint addresses, JSON then base32) lets peers join with subscribe_and_join; each message carries a random nonce because gossip drops identical payloads. Gaps to close for Plaza: the example uses n0 address lookup, which ADR-0021 excludes; its messages are unsigned with a self-declared sender. Analysis: by extension of REQ-SEC-001 (sessions bound to the device key) and REQ-SHR-005 (access enforced on both sides), Plaza messages would need to be bound to a device certificate and persona, and rooms gated by the folder ACL; no requirement covers messages yet. Related: pf-glkg (capability-scoped stream extension), pf-amvs (realtime collaboration). No requirement yet.

## Acceptance Criteria

A spec or ADR decides the messaging transport (gossip topic, PXP stream or both), message signing and room membership

