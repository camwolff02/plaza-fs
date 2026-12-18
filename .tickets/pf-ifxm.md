---
id: pf-ifxm
status: closed
deps: [pf-yh5r, pf-enxw, pf-ay31, pf-d7nb, pf-nklr, pf-tvow, pf-2svn]
links: []
created: 2026-12-17T03:09:20Z
type: feature
priority: 1
assignee: cam
parent: pf-sfgv
tags: [ui, tauri, typescript, mvp]
---
# Implement an Apple-inspired Plaza Tauri demo shell

Build a thin local Tauri v2 shell over the shared Rust MVP facade: device identity, folder status, manual pairing, sync trigger, and activity/conflict presentation.

## Acceptance Criteria

A documented shell builds with reproducible TypeScript checks and does not own authorization, sync state, or transport logic.


## Notes

**2026-12-17T05:47:13Z**

Initial Tauri v2 plus Svelte shell scaffolded in apps/plaza-ui. Type-check and web build pass; native Linux package build is blocked by missing GLib/WebKitGTK development packages.

**2026-12-18T01:24:46Z**

2026-12-18: implementing normal-user two-machine Tauri workflow in isolated feature/ui-two-machine-smoke worktree.
