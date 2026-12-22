---
id: dfg-ganj
status: in_progress
deps: []
links: []
created: 2026-12-22T04:08:50Z
type: bug
priority: 2
assignee: cam
tags: [storage, errors, ui]
---
# Provide actionable disk-full errors across platforms

Translate filesystem no-space errors into clear, actionable guidance in the desktop sync workflow on Linux and macOS, while preserving the underlying I/O context for diagnostics.

## Acceptance Criteria

When a filesystem operation fails with ENOSPC on Linux or macOS, the user sees a clear disk-full message with practical recovery guidance, and other I/O errors retain their existing behavior. Add focused regression coverage and document the user-visible behavior.


## Notes

**2026-12-22T04:57:48Z**

Independent review requested a regression check for Linux/macOS ENOSPC OS codes. Added a guarded raw OS error fallback and test; rerunning the gate before another review.

**2026-12-22T04:58:41Z**

Added a Linux/macOS raw ENOSPC error code fallback and regression test after independent review. The repository gate passed: OKF conformant, formatting/clippy clean, 26 library tests and 1 CLI test passed.
