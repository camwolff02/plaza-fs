---
type: Guide
title: "Reproducible development environment"
description: "How Plaza FS uses devenv to provide its Rust, TypeScript, and Tauri toolchain across supported developer machines."
tags: [development, devenv, nix, tauri]
status: draft
generated: { by: codex/gpt-6.1-terra, at: "2026-12-18T08:00:00Z" }
sources:
  - id: devenv-start
    resource: https://devenv.sh/getting-started/
    title: "Getting Started"
  - id: devenv-rust
    resource: https://devenv.sh/languages/rust/
    title: "Rust"
  - id: devenv-javascript
    resource: https://devenv.sh/languages/javascript/
    title: "javascript"
  - id: devenv-packages
    resource: https://devenv.sh/packages/
    title: "Packages"
  - id: nix-store-gc
    resource: https://nix.dev/manual/nix/stable/command-ref/new-cli/nix3-store-gc
    title: "nix store gc"
  - id: apple-clt
    resource: https://developer.apple.com/documentation/xcode/installing-the-command-line-tools/
    title: "Installing the command-line tools"
  - id: platform-ci
    resource: https://github.com/camwolff02/plaza-fs/blob/main/.github/workflows/platform.yml
    title: "Platform checks workflow"
---

# Reproducible development environment

devenv projects declare a `devenv.nix` and `devenv.yaml`, and `devenv shell` evaluates the
declared environment.[^devenv-start] Its Rust module provides Rust development tooling, and its
JavaScript module can provide Node.js and pnpm.[^devenv-rust][^devenv-javascript] Packages in a
devenv configuration expose development outputs, including headers and pkg-config files.[^devenv-packages]
The committed `devenv.lock` pins the environment inputs; `.devenv/` is local evaluation state
and is not committed.

## Bootstrap

Install Nix and devenv using the supported instructions for the operating system. The current Nix
profile command is `nix profile add nixpkgs#devenv`. Then run:

```sh
devenv shell
plaza-setup
plaza-check
```

The project environment provides Rust, Node.js, pnpm, uv, cargo-tauri, and Linux Tauri build
dependencies. Linux uses Nix-provided GLib, GTK, WebKitGTK, librsvg, libsoup, OpenSSL, XZ, and
pkg-config instead of distribution package installation. The shell exposes those runtime
libraries to the native Tauri bundler without relying on distribution-library paths. On macOS,
install Apple's Command Line Tools with `xcode-select --install` before building; the package
contains the macOS SDK and toolchain binaries.[^apple-clt] Android still requires its vendor SDK.

If a shell evaluation reports that the Nix store has no free space, measure disk capacity before
changing the project. Nix garbage collection deletes unreachable store paths, so it is a
machine-wide maintenance action rather than a normal project command.[^nix-store-gc]

## Commands

* `plaza-setup` installs locked UI dependencies.
* `plaza-check` runs the Rust gate plus Svelte type and production builds.
* `plaza-ui` starts the Tauri shell.
* `plaza-package` builds Debian and RPM artifacts on Linux, or `.app` and `.dmg` artifacts on
  macOS.

Analysis: the end-user installer is a distinct distribution concern and must not require a
developer shell once release artifacts exist.

## Temporary development channel

A development-only build flavor and update channel exist for multi-platform iteration. They
are temporary scaffolding (tickets pf-oirg and pf-gz91) and are retired when distribution and
telemetry move onto Plaza's own architecture; release builds compile without any of it.

* `plaza-dev` builds the UI and the `plaza-dev` publishing tool with the `dev-channel` cargo
  feature.
* `plaza-dev-build` builds a development application bundle on macOS or Debian and RPM packages
  on Linux, passing the `dev-channel` feature to the Tauri build.
* `plaza-dev-run` runs the Tauri shell in development mode with the channel enabled.
* `scripts/dev-keygen.sh` creates an ed25519 signing key at `~/.config/plaza/dev-channel.key`
  (0600, never committed) and prints the public key.
* `scripts/dev-publish.sh --version <v>` builds the frontend, bundles it, signs a manifest, and
  writes `dist/dev-channel/` (`manifest.json`, `bundle.json`, optional `backend.bin`). Serve that
  directory over HTTP and point a dev install at it.

A dev install exposes a **Development channel (temporary)** panel: pinned endpoint, pinned
public key, auto-flash toggle, Check for update, Flash update, Reload frontend, and Roll back.
The manifest signature is verified with the pinned key before anything is applied, every
artifact digest and size is checked against the manifest, and a failed or corrupt update leaves
the previous frontend and backend runnable. A flashed frontend is served from the `plazadev://`
custom protocol; the window title gains a `(dev)` suffix. In the Svelte UI the panel requests
`dev_status`, which exists only in the dev-flavored Rust build, so a production build of the
same UI simply hides the panel.

## Demonstration installation

`scripts/install-demo.sh` is a source-build installer for the current demonstration. It clones a
public revision, runs `plaza-setup`, and builds the native application inside devenv. On Linux it
installs a launcher for the native binary; on macOS it builds `Plaza.app` and installs a launcher
that opens that local app bundle. The installer is suitable for Linux or Apple Silicon macOS
smoke-test machines that already have Nix, devenv, and Git; macOS additionally needs Apple
Command Line Tools.[^apple-clt] It is not a signed-release installer: users must review it before
using the documented `curl | sh` invocation.

The installed application does not require a system service, reverse proxy, domain, Docker, or
mesh VPN. A two-PC test still requires both desktop applications to remain open while using the
manual Sync now action; the bounded MVP has no background synchronization.

## Platform verification

The standard GitHub Actions checks run the repository gate, UI checks, and a native macOS app
bundle build on the `macos-14` runner for pull requests and `main` updates.[^platform-ci] This is
a native build verification, not a two-device network smoke test.

[^devenv-start]: [Getting Started](https://devenv.sh/getting-started/)
[^devenv-rust]: [Rust](https://devenv.sh/languages/rust/)
[^devenv-javascript]: [javascript](https://devenv.sh/languages/javascript/)
[^devenv-packages]: [Packages](https://devenv.sh/packages/)
[^nix-store-gc]: [nix store gc](https://nix.dev/manual/nix/stable/command-ref/new-cli/nix3-store-gc)
[^apple-clt]: [Installing the command-line tools](https://developer.apple.com/documentation/xcode/installing-the-command-line-tools/)
[^platform-ci]: [Platform checks workflow](https://github.com/camwolff02/plaza-fs/blob/main/.github/workflows/platform.yml)
