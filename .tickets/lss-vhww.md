---
id: lss-vhww
status: closed
deps: []
links: []
created: 2026-12-22T04:25:15Z
type: bug
priority: 1
assignee: cam
tags: [sync, transport, desktop]
---
# Diagnose and fix failed desktop LAN sync

Reproduce and investigate the reported case where both Plaza desktop apps are paired and Sync now appears to finish on the same LAN but files do not arrive. Use local diagnostics from both endpoints to identify the failure, fix the root cause, and record a reproducible two-device smoke test.

## Acceptance Criteria

A reproducible two-device LAN smoke test transfers regular files in both directions and exposes useful diagnostics for connection or reconciliation failures. The reported no-file outcome is explained and corrected or recorded with a concrete external blocker.


## Notes

**2026-12-22T04:50:06Z**

Diagnostic change records the receiver error and clears stale receiving status, with an Arc identity guard so an old receiver cannot clear its replacement. scripts/check passed after allowing Iroh socket binds; devenv cargo check for the Tauri crate passed. The reported two-device LAN outcome has not been reproduced here because neither physical endpoint is available to this session, so root cause and end-to-end transfer remain unverified.

**2026-12-22T23:44:40Z**

superseded by the MVP refactor (ADR-0010)
