---
id: mus-y1zt
status: in_progress
deps: []
links: []
created: 2026-12-18T02:16:53Z
type: feature
priority: 1
assignee: cam
tags: [ci, macos, tauri, platform]
---
# Run native macOS desktop build checks

Add a standard native macOS CI job for the Tauri desktop shell, including Rust tests, UI checks, and macOS app packaging.

## Acceptance Criteria

A GitHub Actions macOS job runs the repository gate, UI checks, and builds a macOS Plaza app bundle on pull requests and main.


## Notes

**2026-12-18T02:19:30Z**

2026-12-18: workflow added for native Apple Silicon macOS gate, UI checks, and Plaza.app bundle build. It must run successfully after push before closure.

**2026-12-18T02:21:04Z**

2026-12-18: GitHub Actions run 50208537669 was cancelled before any step started; rerun also cancelled. Inspect repository Actions settings, hosted macOS runner access, or billing/queue policy before treating this workflow as validated.

**2026-12-22T05:38:53Z**

Testing macos-15 Apple Silicon hosted runner after macos-14 was rejected as unsupported before job startup.
