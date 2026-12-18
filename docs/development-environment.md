---
type: Guide
title: "Reproducible development environment"
description: "How Plaza FS uses devenv to provide its Rust, TypeScript, and Tauri toolchain across supported developer machines."
tags: [development, devenv, nix, tauri]
status: draft
generated: { by: codex/gpt-5, at: "2026-12-17T00:00:00Z" }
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
---

# Reproducible development environment

devenv projects declare a `devenv.nix` and `devenv.yaml`, and `devenv shell` evaluates the
declared environment.[^devenv-start] Its Rust module provides Rust development tooling, and its
JavaScript module can provide Node.js and pnpm.[^devenv-rust][^devenv-javascript] Packages in a
devenv configuration expose development outputs, including headers and pkg-config files.[^devenv-packages]

## Bootstrap

Install Nix and devenv using the supported instructions for the operating system, then run:

```sh
devenv shell
plaza-setup
plaza-check
```

The project environment provides Rust, Node.js, pnpm, uv, cargo-tauri, and Linux Tauri build
dependencies. Linux uses Nix-provided GLib, GTK, WebKitGTK, librsvg, libsoup, OpenSSL, and
pkg-config instead of distribution package installation. macOS and Android still require their
vendor SDKs before native packages can be built.

## Commands

* `plaza-setup` installs locked UI dependencies.
* `plaza-check` runs the Rust gate plus Svelte type and production builds.
* `plaza-ui` starts the Tauri shell.
* `plaza-package` builds a native package for the host platform.

Analysis: the end-user installer is a distinct distribution concern and must not require a
developer shell once release artifacts exist.

## Demonstration installation

`scripts/install-demo.sh` is a source-build installer for the current demonstration. It clones a
public revision, runs `plaza-setup` and `plaza-package` inside devenv, then copies the generated
AppImage to the user's local bin directory. It is suitable for a test machine that already has
Nix, devenv, and Git. It is not a signed-release installer: users must review it before using
the documented `curl | sh` invocation.

[^devenv-start]: [Getting Started](https://devenv.sh/getting-started/)
[^devenv-rust]: [Rust](https://devenv.sh/languages/rust/)
[^devenv-javascript]: [javascript](https://devenv.sh/languages/javascript/)
[^devenv-packages]: [Packages](https://devenv.sh/packages/)
