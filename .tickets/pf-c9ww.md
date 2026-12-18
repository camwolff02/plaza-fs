---
id: pf-c9ww
status: closed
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

**2026-12-18T01:24:46Z**

2026-12-18: validating fresh-checkout installer and native package workflow for the desktop smoke test.

**2026-12-18T01:38:28Z**

2026-12-18: devenv plaza-package produced verified local Debian and RPM bundles. Fresh remote curl-pipe-sh installation remains unverified in this worktree.

**2026-12-18T01:45:33Z**

2026-12-18: source installer smoke-tested from a fresh local clone into /tmp; it built the frontend and native binary and installed a launcher. No GUI was launched.

**2026-12-18T03:03:25Z**

2026-12-18: adding terminal-clickable devenv setup link with a plain URL fallback for terminals without OSC 8 support.

**2026-12-18T03:06:12Z**

2026-12-18: user-reported curl | sh failed after successful build because POSIX sh printf does not support Bash %q. Fix launcher generation and retest with sh.

**2026-12-18T03:06:24Z**

2026-12-18: replaced Bash-only %q launcher output with POSIX sh-safe single-quoted assignments; script validates under sh and bash.

**2026-12-18T03:07:15Z**

2026-12-18: user requested rerun durability after launcher fix. Adding safe validation for install directory and atomic launcher replacement.

**2026-12-18T03:08:07Z**

2026-12-18: installer now rejects unrelated/non-checkout paths and dirty checkouts before updating; launcher is written to a temporary file then atomically renamed. Shell syntax and full gate pass.

**2026-12-18T03:12:17Z**

2026-12-18: installer-produced Linux app opened to localhost connection refused. Investigating production asset embedding; switching Linux from cargo build to Tauri CLI production build if validated.

**2026-12-18T03:17:05Z**

2026-12-18: changed Linux installer from cargo build to ; Tauri CLI production build completed successfully and runs beforeBuildCommand/frontendDist packaging.

**2026-12-18T03:22:55Z**

2026-12-18: completed the interrupted correction. Commit 545e227 switches the Linux installer from plain cargo build to tauri build --no-bundle so the release binary embeds the production frontend assets instead of expecting the vite dev server at localhost:1420. Gate passes: OKF validation, fmt, clippy, 22 tests; installer validates under bash -n and sh -n; git diff --check clean. Verified the release binary embeds HTML assets and the only localhost:1420 string is an icon path constant, not a runtime URL. User's broken installed launcher was built from the pre-fix origin/main, so reinstalling after push resolves the connection-refused window.
