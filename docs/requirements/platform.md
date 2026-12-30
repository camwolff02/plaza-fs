<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# API, UI, platforms and performance (API, UI, PLT, PRF)

## REQ-API-001: Frontend-agnostic Rust API
- Statement: Every user-visible operation is available from the plaza-node Rust API, and no backend crate depends on a UI crate.
- Source: Project owner, initial MVP brief, 2026-12-22 ("The backend should have a rust API, and should be agnostic to which frontend wraps it").
- Durability: accepted
- Verify: inspection, test
- Status: implemented

## REQ-API-002: Local Control API
- Statement: The daemon exposes the Node operations as an HTTP JSON API on the loopback interface that requires the per-installation bearer token.
- Source: design choice so CLI, scripts and agents share one interface, 2026-12-22.
- Durability: fluid
- Verify: test
- Status: implemented

## REQ-UI-001: Plain-language desktop app
- Statement: A non-technical user can, from the desktop app alone, create a shared folder, invite a person at a role, join from an invitation, and see sync status, without seeing device ids or paths unless they ask.
- Source: Project owner, initial MVP brief, 2026-12-22 ("easy to use apple-like UI for seamless use by non-technical users").
- Durability: accepted
- Verify: demonstration, test
- Status: implemented

## REQ-PLT-001: Linux and macOS
- Statement: The daemon, CLI and desktop app build and pass the test suite on Linux x86_64 and macOS arm64.
- Source: Project owner, initial MVP brief, 2026-12-22; platform tiers in docs/research/platform-tiers.md.
- Durability: accepted
- Verify: test
- Status: implemented

## REQ-PLT-002: Release binaries
- Statement: A pushed version tag produces a draft release with the plaza and plazad binaries for Linux x86_64, Linux aarch64 and macOS arm64, the desktop app as .deb, .AppImage and .dmg, and a SHA-256 checksum for each file; the binaries report the tag's version.
- Source: Project owner, 2026-12-29 (end users install from release binaries; CLI binaries plus desktop bundles). The targets, the formats, the checksums and the version check are design choices (ticket fdo-hsqu).
- Durability: accepted
- Verify: test
- Status: implemented

## REQ-PRF-001: Reuse local blocks
- Statement: A renamed or copied file is assembled from local blocks with matching hashes instead of being downloaded.
- Source: Syncthing copier; docs/research/performance-delta-transfer.md.
- Durability: fluid
- Verify: test
- Status: implemented
