---
id: pf-pppe
status: open
deps: []
links: []
created: 2026-12-18T05:24:45Z
type: feature
priority: 2
assignee: cam
tags: [sync, realtime, core]
---
# Implement realtime folder synchronization for paired repositories

Paired repositories propagate changes as they happen, replacing today's manual-only sync trigger. Conflicts keep the existing conflict-copy semantics. This is the gateway capability for Plaza-native development workflows: log streaming, app distribution, and multi-agent collaboration all assume it.

## Acceptance Criteria

Changes to a paired folder propagate to the other peer within a bounded latency without a manual trigger, conflicts are preserved as conflict copies as today, manual sync remains available, resource use is bounded, and the gate stays green with tests.

