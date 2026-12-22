---
id: pf-oirg
status: closed
deps: [pf-x0ra]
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


## Notes

**2026-12-18T07:22:21Z**

Development channel and visible marking landed in 467df44. Linux packaging selection is implemented in this branch. Remaining: integrate the exporter from pf-x0ra once it is complete, verify desktop builds on Linux and macOS, and run the gate before closing.

**2026-12-22T23:44:40Z**

superseded by the MVP refactor (ADR-0010)
