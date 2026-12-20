---
id: pf-x0ra
status: closed
deps: []
links: []
created: 2026-12-18T03:35:32Z
type: task
priority: 2
assignee: cam
tags: [observability, telemetry, debugging, otel, transport]
---

# Add opt-in OpenTelemetry instrumentation and streaming for debugging

Add a cargo optional feature (default-off) that enables full OpenTelemetry-compatible
instrumentation - spans, traces, metrics, and logs - streamed from debug builds to a remote
collector so failures across many geographically distributed clients can be diagnosed.
The feature must stay disabled in release builds. Remote (off-LAN) collection is strongly
preferred; LAN-only is acceptable only if remote is genuinely infeasible. Format and method
are flexible: OpenTelemetry OTLP is the default choice, but another format is acceptable if
better for automated reasoning, justified in the decision record.

## Acceptance Criteria

- A cargo feature (e.g. otel-export) gates an OTLP gRPC/HTTP exporter behind an explicit env var.
- Release/prod builds compile without the feature and behave identically to today (local diagnostics only).
- Existing tracing spans (sync, connect, handshake, snapshot, transfer, apply, conflict) are upgraded to
  OTel-compatible spans with trace context; a sync session forms one coherent trace.
- Metrics (bounded counts: files synced, bytes transferred, durations, conflict copies) are exported.
- No sensitive data in telemetry: no paths, names, content, peer identifiers, addresses, or user
  identifiers by default, per docs/research/ui-platform-observability-and-file-first-apps.md analysis.
- Documentation updated (OKF bundle: development environment or a new concept, plus a decision record)
  describing the feature, its privacy/redaction boundary, and how to run a collector locally and remotely.
- scripts/check passes, and tests pass both with and without the feature compiled.

## Notes

**2026-12-18T07:29:58Z**

Exporter implementation remains incomplete: connect application startup, enforce release behavior, implement privacy-safe log export and coherent async tracing, validate metrics and collector delivery, update docs and rebase onto main. Feature tests exposed an environment-variable race; exporter filtering now excludes arbitrary tracing events.

**2026-12-20T09:55:00Z**

2026-12-20 final verification: default and release-feature builds compile; opt-in two-peer sync exported plaza.sync/plaza.receive traces, bounded metrics, and safe logs to a live local OTLP collector. Synthetic file path/content, repository name, and local address were absent from collector output. SSH forwarding instructions document remote collector access. OTLP log records currently have empty native trace/span IDs; the coherent sync trace itself is verified across sender and receiver spans.
