---
id: pf-cotw
status: closed
deps: []
links: []
created: 2026-12-18T00:15:23Z
type: feature
priority: 1
assignee: cam
tags: [devenv, nix, tooling, tauri]
---
# Bootstrap a reproducible devenv development environment

Install and configure Nix/devenv on this machine, then define the project development environment with Rust, Node/pnpm, Tauri Linux prerequisites, and reproducible checks.

## Acceptance Criteria

Entering devenv supplies documented development dependencies and lets the Tauri Linux build proceed without host package installation.


## Notes

**2026-12-18T00:32:26Z**

Host evaluation reached devenv's pinned nixpkgs patch build but stopped on disk exhaustion: root filesystem has 414 MiB free.  reports 28 unreachable paths; no deletion has been performed.

**2026-12-18T00:45:44Z**

Configured the public devenv cache at the Nix daemon level and verified it is active. The exact locked devenv-nixpkgs patch is not available as a substitute, so local construction still needs more than the current 411 MiB free on /.

**2026-12-18T01:06:35Z**

Validated on Linux after configuring the public devenv cache: devenv shell exposes Rust, pnpm, pkg-config, GTK, WebKitGTK, and XZ; plaza-setup and plaza-check pass; plaza-package produces Plaza_0.1.0_amd64.deb and Plaza-0.1.0-1.x86_64.rpm. AppImage remains intentionally outside this source-install path because linuxdeploy requires a conventional full GUI runtime closure.
