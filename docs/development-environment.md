---
type: Guide
title: "Reproducible development environment"
description: "How Plaza FS uses devenv to provide its Rust, TypeScript, and Tauri toolchain across supported developer machines."
tags: [development, devenv, nix, tauri]
status: draft
generated: { by: codex/gpt-5, at: "2026-12-18T02:00:00Z" }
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
libraries to the native Tauri bundler without relying on distribution-library paths. macOS and
Android still require their vendor SDKs before native packages can be built.

If a shell evaluation reports that the Nix store has no free space, measure disk capacity before
changing the project. Nix garbage collection deletes unreachable store paths, so it is a
machine-wide maintenance action rather than a normal project command.[^nix-store-gc]

## Commands

* `plaza-setup` installs locked UI dependencies.
* `plaza-check` runs the Rust gate plus Svelte type and production builds.
* `plaza-ui` starts the Tauri shell.
* `plaza-package` builds a native package for the host platform.

Analysis: the end-user installer is a distinct distribution concern and must not require a
developer shell once release artifacts exist.

## Demonstration installation

`scripts/install-demo.sh` is a source-build installer for the current demonstration. It clones a
public revision, runs `plaza-setup` and builds the native Tauri binary inside devenv, then
installs a local launcher that re-enters that pinned project shell. `plaza-package` builds the
host's Debian and RPM artifacts. The installer is suitable for a Linux smoke-test machine that
already has Nix, devenv, and Git. It is not a signed-release installer: users must review it
before using the documented `curl | sh` invocation.

The installed application does not require a system service, reverse proxy, domain, Docker, or
mesh VPN. A two-PC test still requires both desktop applications to remain open while using the
manual Sync now action; the bounded MVP has no background synchronization.

[^devenv-start]: [Getting Started](https://devenv.sh/getting-started/)
[^devenv-rust]: [Rust](https://devenv.sh/languages/rust/)
[^devenv-javascript]: [javascript](https://devenv.sh/languages/javascript/)
[^devenv-packages]: [Packages](https://devenv.sh/packages/)
[^nix-store-gc]: [nix store gc](https://nix.dev/manual/nix/stable/command-ref/new-cli/nix3-store-gc)
