---
id: sp-k3fu
status: closed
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

While sync is active, the desktop UI visibly indicates that work is underway and reports progress when available from the backend; on completion it reports transferred/result counts. Iroh timeouts and common connection-loss errors get a clear offline/retry message that confirms pairing is retained. Other failures include actionable context. The UI remains responsive and recovers its controls after success or failure.


## Notes

**2026-12-22T05:00:52Z**

User observed an Iroh timeout on the Mac. Updated UI handling to translate common timeout, reset, closed, refused, and unreachable errors into a clear retry message while noting the saved peer pairing is retained; raw details remain available for other errors.

**2026-12-22T05:01:52Z**

User reported a timed-out Iroh request on macOS. Common timeout and connection-loss errors now receive a specific offline/retry message; the UI also confirms the saved pairing remains intact. UI validation passed after the update.

The current UI refreshes the total folder file count after sync. It does not report how many files were transferred; that acceptance criterion remains open.

**2026-12-22T23:44:40Z**

superseded by the MVP refactor (ADR-0010)
