---
id: pf-n76x
status: closed
deps: []
links: []
created: 2026-12-17T05:37:40Z
type: feature
priority: 1
assignee: cam
parent: pf-sfgv
tags: [observability, tracing, privacy]
---
# Instrument the Plaza MVP with private local tracing

Add structured local tracing and test capture to the Rust MVP transport and sync operations, with redaction by construction and no default telemetry export.

## Acceptance Criteria

Sync integration tests emit inspectable spans with aggregate outcomes and no sensitive fields; runtime logging is configurable locally; OTLP remains absent or explicit opt-in.


## Notes

**2026-12-17T05:47:13Z**

Initial local tracing landed: private aggregate spans for sync, snapshot, and transport requests, local RUST_LOG subscriber, and test writer coverage. OTLP remains absent.

**2026-12-18T01:24:46Z**

2026-12-18: wiring existing local tracing into the desktop app and surfacing a local diagnostic location.
