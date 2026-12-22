---
id: pf-n0eb
status: closed
deps: [pf-oirg, pf-gz91, pf-x0ra]
links: []
created: 2026-12-18T05:24:45Z
type: epic
priority: 1
assignee: cam
tags: [dev, otel, updates, reload, temporary]
---
# Temporary multi-platform development build and iteration channel

A plaza-dev build flavor that speeds multi-platform iteration now: OpenTelemetry streaming from dev installs, remote flash of updates, and backend-swap/frontend-reload. Explicitly temporary scaffolding to be superseded by Plaza-native development workflows once realtime sync and streams exist. Never present in release builds.

## Acceptance Criteria

Development installs on Linux and macOS stream diagnostics to a collector, receive signed updates from a pinned endpoint, and reload the frontend or swap the backend without a full reinstall. Everything is gated out of release builds, documented as temporary, and superseded where the Plaza-native epic lands.


## Notes

**2026-12-18T05:25:03Z**

Direction from cam, 2026-12-18: the OTel streaming, remote flash, and reload mechanisms in this epic are temporary development scaffolding, not product features. Once realtime sync (pf-pppe) and possibly streams exist, this whole channel is rebuilt on Plaza's own architecture under epic pf-3und and the temporary pieces retire. Release builds must never contain any of it.

**2026-12-22T23:44:40Z**

superseded by the MVP refactor (ADR-0010)
