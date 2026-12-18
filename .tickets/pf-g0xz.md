---
id: pf-g0xz
status: open
deps: [pf-pppe]
links: []
created: 2026-12-18T05:24:45Z
type: feature
priority: 3
assignee: cam
tags: [observability, streams, future]
---
# Carry development telemetry and logs over Plaza sync or streams

Replace the temporary OTLP remote export from pf-x0ra with Plaza-native transport: development diagnostics flow to the developer through realtime file sync or a scoped stream extension. The privacy and redaction boundary carries over unchanged.

## Acceptance Criteria

Dev-install diagnostics reach the developer over Plaza without an external collector, the redaction boundary matches pf-x0ra, the temporary OTLP remote export is retired for dev builds, and the gate stays green.

