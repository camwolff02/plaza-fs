---
id: cpp-rn1n
status: in_progress
deps: []
links: []
created: 2026-12-22T05:04:11Z
type: bug
priority: 1
assignee: cam
tags: [ci, toolchain, pnpm]
---
# Use the pinned pnpm version in platform CI

The platform workflow runs pnpm from the repository root, where Corepack selects 12.30.1, while apps/plaza-ui/package.json pins 12.29.0. Run the UI install, check, and build from the UI package directory or explicitly select its pinned version so CI and devenv use the same package manager.

## Acceptance Criteria

GitHub platform CI installs and builds the UI with pnpm 12.29.0 as pinned by apps/plaza-ui/package.json, with no ERR_PNPM_BAD_PM_VERSION failure; scripts/check and UI checks pass.


## Notes

**2026-12-22T05:04:49Z**

PR #5 exposed the root cause in GitHub Actions: Corepack selected pnpm 12.30.1 from the repository root while the UI package requires 12.29.0. The workflow now runs pnpm commands from apps/plaza-ui so Corepack resolves the packageManager pin.

**2026-12-22T05:07:11Z**

Local validation passed: package-directory Corepack resolved pnpm 12.29.0, frozen install succeeded, Svelte check found zero errors/warnings, production UI build succeeded, and scripts/check passed. Platform CI is still needed to verify the workflow change on its runner.

**2026-12-22T05:14:30Z**

origin/main advanced with a Linux desktop CI job after the initial ticket branch was made. Updated both current Linux and macOS jobs to run pnpm from apps/plaza-ui, so Corepack resolves the package's 12.29.0 pin in each job.

**2026-12-22T05:15:39Z**

Both workflow jobs now run package commands from the UI package directory. Local pinned-version install, Svelte check, production build, Linux native Tauri build, and scripts/check all passed. CI and independent review remain pending.
