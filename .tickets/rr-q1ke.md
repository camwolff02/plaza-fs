---
id: rr-q1ke
status: open
deps: []
links: []
created: 2026-12-24T02:29:00Z
type: feature
priority: 2
assignee: Cameron Wolff
tags: [platform, android]
---
# Android support for the node and app

Run a Plaza node on Android and give it the Plaza UI. Options to weigh first: Tauri 2 mobile over the existing Svelte app with plaza-node embedded, or a native Kotlin shell over a plaza-node FFI facade. Android storage access (SAF, scoped storage) and background limits (foreground service, Doze) decide how folders sync. Replaces pf-2svn, whose notes describe the code before the spec-first redesign.

## Acceptance Criteria

A Plaza node builds for aarch64-linux-android in CI, joins a folder with a desktop node in a test, and the app can add a folder and share it.


## Notes

**2026-12-30T00:11:15Z**

Side-loadable mobile builds with the full desktop experience are tracked in fdo-bb26.
