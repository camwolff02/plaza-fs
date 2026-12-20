---
id: po-lk8k
status: in_progress
deps: []
links: []
created: 2026-12-20T09:58:51Z
type: bug
priority: 3
assignee: cam
tags: [observability, otel, telemetry]
---
# Correlate exported telemetry logs with active trace spans

OTLP trace spans and safe logs export successfully, but the OpenTelemetry Collector receives empty native trace and span IDs on Plaza sync completion log records. Preserve the active span context in exported log records and verify it with a live collector.

