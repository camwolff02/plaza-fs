---
id: fdo-hsqu
status: open
deps: []
links: []
created: 2026-12-30T00:11:15Z
type: feature
priority: 2
assignee: Cameron Wolff
parent: fdo-yx96
tags: [release, ci, install]
---
# Publish release binaries and desktop bundles

Project owner, 2026-12-29: end users install from release binaries. A tag-triggered GitHub Actions workflow builds plazad and plaza tarballs (Linux x86_64 and aarch64, macOS arm64) with checksums, and the desktop app (.dmg, .AppImage, .deb). Nothing publishes until the owner pushes a tag. The macOS app is unsigned for now.

## Acceptance Criteria

The workflow passes actionlint, builds on a dry-run dispatch, and the README user section points at the release page

