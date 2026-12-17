---
id: pf-n76x
status: in_progress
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

