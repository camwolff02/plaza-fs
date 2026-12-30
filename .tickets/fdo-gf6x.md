---
id: fdo-gf6x
status: in_progress
deps: []
links: []
created: 2026-12-30T00:11:14Z
type: bug
priority: 1
assignee: Cameron Wolff
parent: fdo-yx96
tags: [desktop, control-api]
reqs: [REQ-UI-001, REQ-API-002]
---
# Accept the tauri dev origin in debug builds

plaza-desktop runs tauri dev, which serves the UI from http://localhost:1420. The Control API answers CORS preflights only for tauri://localhost and http://tauri.localhost (crates/plaza-node/src/control.rs ALLOWED_ORIGINS), so every UI request fails and the app shows 'Plaza could not start / Plaza is not reachable'. Reported by the project owner, 2026-12-29.

## Acceptance Criteria

A debug build answers a preflight from http://localhost:1420; a release build does not; a test covers both the allowed and a refused near-miss origin


## Notes

**2026-12-30T00:20:50Z**

## Decisions
| Choice | Options | Reason | Req |
| Accept http://localhost:1420 only when plaza-node is built with debug_assertions | (a) debug-only dev origin; (b) config option for extra origins; (c) route the dev UI through the Vite proxy | (a) is three lines and release builds keep the strict list; (b) adds config surface; (c) cannot target the embedded node's random port, because the proxy target is fixed when Vite starts | REQ-UI-001, REQ-API-002 |
| Keep the bearer token as the guard | - | control-v1 section 4: the token keeps out web pages; CORS only lets the dev webview send the token it got over IPC | REQ-API-002 |
## Evidence
| REQ-API-002 | cargo test -p plaza-node --lib cors_preflight (devenv) | 1 passed; planted bug (dev check forced false) fails the test at control.rs:866 | this commit | author (low) |
| REQ-UI-001 | devenv shell -- plaza-check (TMPDIR=/private/tmp/claude-502) | text, worktrees, tickets, docs, trace, fmt, clippy, desktop ok; test ok except plaza-net discovery | this commit | author (low) |
NOT VERIFIED: REQ-UI-001: plaza-desktop was not launched; the sandbox cannot open a GUI. The owner reruns plaza-desktop after merge.
Skipped: plaza-net --test discovery fails in the agent sandbox because Net::bind cannot open UDP sockets; this change does not touch plaza-net, CI runs it.

**2026-12-30T00:40:06Z**

Review answers (fresh-context adversarial review, 1 round).
## Decisions
| Choice | Options | Reason | Req |
| Split the check into origin_allowed(origin, dev) and test both dev values in one debug run | (a) pure function; (b) a CI step that runs the test with --release | (a) the gate catches a removed debug gate and a wrong port without a second build | REQ-API-002 |
| Land the fdo-yx96 epic plan (fdo-5mq8, fdo-bb26, fdo-f3iu, fdo-hsqu, fdo-sw6l, rr-q1ke note) with its first child | (a) here; (b) a separate ticket PR | the plan is ticket text only, and each child names this epic | - |
## Evidence
Correction: the earlier plaza-check row stopped at plaza-net discovery (set -e), so plaza-node tests and the desktop step did not run in it. Replaced by:
| REQ-API-002 | cargo test --locked -p plaza-node --lib -- origin cors (devenv) | 2 passed; planted bugs (debug gate removed; DEV_ORIGIN port 1430) each fail dev_origin_is_allowed_only_in_dev_builds | this commit | author (low) |
| REQ-API-002 | cargo test --locked --release -p plaza-node --lib -- origin cors | 2 passed: a release build refuses http://localhost:1420 | this commit | author (low) |
| REQ-UI-001 | cargo test --locked --workspace --exclude plaza-testkit --exclude plaza-net | every binary ok, exit 0 | this commit | author (low) |
| REQ-UI-001 | scripts/check --skip test (devenv) | text, worktrees, tickets, docs, trace, fmt, clippy, desktop ok | this commit | author (low) |
