---
id: dc-wqqo
status: open
deps: []
links: []
created: 2026-12-29T23:27:12Z
type: research
priority: 4
assignee: Cameron Wolff
tags: [idea, discovery, gossip]
reqs: [REQ-NET-004]
---
# Evaluate iroh-gossip for global discovery

When considering gossip for global discovery, evaluate iroh-gossip (https://github.com/n0-computer/iroh-gossip): HyParView membership and PlumTree epidemic broadcast trees over iroh connections, swarms keyed by a 32-byte topic id, joined through bootstrap peers; MIT or Apache-2.0, so compatible with AGPL-3.0-only code. Questions for Plaza: could folder members gossip signed Announcements (spec/discovery-v1.md) in place of, or next to, configured discovery servers (REQ-NET-004) and DeviceHints (pxp-v1 4.2); where bootstrap peers come from without a default server (REQ-FLT-004, ADR-0021); what a topic id leaks about folder membership (pf-3zq6); whether the net (Router) API Plaza would use is stable enough; the README marks only the proto state machine, behind experimental-proto-internals, as liable to change in any release. Serves REQ-NET-004.

## Acceptance Criteria

A cited finding in docs/research gives a verdict (adopt, adapt, inspire or ignore) on gossip-based discovery

