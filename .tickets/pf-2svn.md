---
id: pf-2svn
status: closed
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

**2026-12-18T02:21:04Z**

2026-12-18: GitHub Actions run 50208537669 on macos-14 was cancelled before any step started. A rerun was also cancelled at scheduling. This is an Actions runner or repository policy blocker, not a native build result.

**2026-12-24T02:29:00Z**

2026-12-23: replaced by rr-q1ke, which scopes Android against the spec-first redesign.
