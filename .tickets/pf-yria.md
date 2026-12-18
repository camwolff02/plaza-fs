---
id: pf-yria
status: closed
deps: []
links: []
created: 2026-12-18T04:56:24Z
type: bug
priority: 2
assignee: cam
tags: [desktop, macos, observability]
---
# Create app data directory before writing desktop diagnostics

On macOS the Plaza desktop app aborts during the Tauri setup hook because the diagnostics log parent directory (~/Library/Application Support/com.plaza.fs) does not exist yet. append_desktop_diagnostic fails with ENOENT, the setup hook returns Err, and Tauri panics.

## Acceptance Criteria

append_desktop_diagnostic (or its callers) creates the parent directory before opening the diagnostics file, and the desktop app launches on a fresh macOS profile with no pre-existing app data directory.


## Notes

**2026-12-18T04:58:30Z**

append_desktop_diagnostic now creates the parent directory on demand; added regression test diagnostic_parent_directory_is_created_on_demand.
