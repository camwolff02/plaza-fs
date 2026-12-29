---
id: di-vk8u
status: in_progress
deps: []
links: []
created: 2026-12-29T02:18:29Z
type: task
reqs: [REQ-PLT-001]
priority: 2
assignee: cam
---
# Generate desktop icons for development and check clean launches

A clean checkout cannot launch plaza-desktop because generated Tauri icons are absent, and the fast gate does not exercise the desktop compile path.

## Acceptance Criteria

plaza-desktop prepares icons on a clean checkout; CI and plaza-check verify icon preparation and native desktop compilation.


## Notes

**2026-12-29T02:20:09Z**

## Decisions
- REQ-PLT-001: generate icons through the npm pretauri lifecycle so the existing plaza-desktop command prepares the same assets as CI.
- REQ-PLT-001: include the native desktop check in the fast gate and exercise the Tauri npm lifecycle before compiling; clean CI checkouts expose missing generated assets.
- REQ-PLT-001: refresh the existing desktop Cargo.lock to include plaza-node dependencies already present in the repository; no new direct dependency was added.
## Evidence
- A clean checkout failed with the reported missing 32x32.png after the stale lockfile was refreshed.
- npm run tauri -- --version generated icons, and cargo check --locked for the desktop manifest passed.

**2026-12-29T02:26:13Z**

## Evidence
| REQ-PLT-001 | devenv shell -- plaza-check | all fast steps passed, including desktop compile | working tree | author (low) |
| REQ-PLT-001 | devenv shell -- plaza-check --full | all full steps passed after removing generated icons in the isolated checkout | working tree | author (low) |
| REQ-PLT-001 | devenv shell -- actionlint -color | passed | working tree | author (low) |
Independent review and GitHub CI remain pending.
