---
id: pf-c9ww
status: in_progress
deps: []
links: []
created: 2026-12-18T00:15:28Z
type: feature
priority: 1
assignee: cam
tags: [install, distribution, release]
---
# Provide a one-command Plaza demo installation path

Package the backend and Tauri shell for an easy verified install on another computer, with an install script suitable for curl-pipe-sh use after review.

## Acceptance Criteria

A documented, versioned installer obtains a verified release artifact or provides a clear local-build fallback without requiring project-source knowledge.


## Notes

**2026-12-18T01:06:35Z**

Revised the source-build installer to build the native Tauri binary and install a local launcher that re-enters the checked-out devenv shell. Shell syntax validates. End-to-end install from a fresh public checkout remains to be smoke-tested.
