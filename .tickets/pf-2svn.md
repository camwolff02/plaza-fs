---
id: pf-2svn
status: in_progress
deps: []
links: []
created: 2026-12-17T03:00:19Z
type: feature
priority: 2
assignee: cam
tags: [platform, macos, android, mvp]
---
# Validate macOS and Android portability for the folder-sync MVP

Make the Rust core and transport demonstrably buildable for macOS and Android where tooling permits, separate desktop CLI from a reusable mobile facade, and document or test the actual platform boundary.

## Acceptance Criteria

macOS and Android build checks or explicitly reproducible toolchain blockers are recorded; the shared core has a platform-neutral API suitable for a native Android or macOS shell.


## Notes

**2026-12-17T05:37:40Z**

Completed in commit fd95511: public platform-neutral mvp facade, documented Linux verification, and explicit macOS/Android toolchain and lifecycle blockers.

**2026-12-18T02:09:22Z**

2026-12-18: implementing a documented macOS source-build and app bundle path for an M2 MacBook paired with Linux; physical Mac validation remains to be performed.

**2026-12-18T02:19:30Z**

2026-12-18: Linux validation passed for conditional packaging, installer shell syntax, docs, gate, and UI checks. Native Apple Silicon app build is delegated to the new hosted macOS workflow and remains pending.
