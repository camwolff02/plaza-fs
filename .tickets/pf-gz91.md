---
id: pf-gz91
status: closed
deps: [pf-oirg]
links: []
created: 2026-12-18T05:24:45Z
type: feature
priority: 2
assignee: cam
tags: [dev, updates, reload, temporary]
---
# Flash and hot-reload updates on development installs

Dev installs receive remotely flashed updates: a signed manifest from a pinned explicit endpoint, signature verification before applying anything, then a backend swap and/or frontend asset reload, automatic or via a Reload button. A failed update leaves the previous version runnable. Temporary scaffolding until distribution runs over Plaza itself.

## Acceptance Criteria

A signed update manifest is fetched from a pinned endpoint, verified before apply, and applied as a backend swap or frontend reload with both an automatic mode and a manual button; a failed or corrupt update rolls back to the previous version; the mechanism exists only in the dev flavor and the gate stays green.


## Notes

**2026-12-22T23:44:40Z**

superseded by the MVP refactor (ADR-0010)
