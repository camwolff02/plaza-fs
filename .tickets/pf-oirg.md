---
id: pf-oirg
status: open
deps: []
links: []
created: 2026-12-18T05:24:45Z
type: feature
priority: 2
assignee: cam
tags: [dev, build, otel, temporary]
---
# Add a plaza-dev build flavor enabling the development channel

A cargo feature or equivalent flavor (for example dev-channel) that enables the OTel exporter and development update endpoints in development builds only. Release builds compile without it and behave exactly as today. Dev builds are visibly marked as development so they are never mistaken for production.

## Acceptance Criteria

A gated feature enables dev-only behavior, release builds are unchanged and pass the gate, dev builds are visibly marked as development, and devenv gains plaza-dev commands to build and run the flavored desktop app on Linux and macOS.

