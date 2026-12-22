---
id: sp-k3fu
status: in_progress
deps: []
links: []
created: 2026-12-22T04:25:00Z
type: feature
priority: 1
assignee: cam
tags: [ui, sync, ux]
---
# Show sync activity and outcomes in the desktop UI

Show a clear running state and progress for manual sync operations, then report useful completion counts or actionable failure details instead of relying on a disabled button.

## Acceptance Criteria

While sync is active, the desktop UI visibly indicates that work is underway and reports progress when available from the backend; on completion it reports transferred/result counts, and on failure it shows actionable error context. The UI remains responsive and recovers its controls after success or failure.

