---
id: fdo-hsqu
status: in_progress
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


## Notes

**2026-12-30T00:45:33Z**

## Decisions
| Choice | Options | Reason | Req |
| Build releases with rustup and Node 22 outside devenv | (a) runner toolchain at the devenv pins; (b) devenv shell | a Nix-built Linux binary links against /nix/store and fails on a normal distro; the workflow checks ldd for /nix/store | REQ-PLT-002 |
| Linux builds on ubuntu-22.04 | 22.04 or 24.04 | the older glibc runs on more distros | REQ-PLT-002 |
| Publish a draft release | draft or published | the owner reviews the assets before anyone downloads them | REQ-PLT-002 |
| Dry-run on any PR that changes release.yml | PR trigger or dispatch only | dispatch works only once the file is on main, so the PR is the first test | REQ-PLT-002 |
| macOS builds arm64 only, unsigned | arm64, universal, x86_64 | the owner named macOS arm64; signing waits for a certificate | REQ-PLT-002 |
## Evidence
| REQ-PLT-002 | devenv shell -- actionlint | ok (an SC2251 finding fixed first: the /nix/store check could not fail) | this commit | author (low) |
| REQ-PLT-002 | scripts/check --skip fmt --skip clippy --skip test --skip desktop (devenv) | all steps passed; trace 44 requirements, 0 problems | this commit | author (low) |
NOT VERIFIED: REQ-PLT-002: the builds run only on GitHub runners; the PR's Release jobs are the first run.

**2026-12-30T00:58:57Z**

Review answers (fresh-context adversarial review, 1 round).
## Decisions
| Choice | Options | Reason | Req |
| Check tauri.conf.json's version against the tag, not derive it | (a) check; (b) drop the version from tauri.conf.json and rely on tauri's Cargo.toml fallback | (a) is three lines and fails loudly; (b) depends on an unverified fallback | REQ-PLT-002 |
| Leave tauri build without --locked | add -- --locked; leave | how tauri forwards cargo flags is not verified here; the CLI job keeps --locked | REQ-PLT-002 |
## Evidence
| REQ-PLT-002 | devenv -O packages:pkgs 'shellcheck actionlint' shell -- actionlint | ok, with shellcheck on the run blocks | 2nd review commit | author (low) |
| REQ-PLT-002 | stubbed ldd and tauri.conf.json, run through the workflow's shell | ldd failure exit 1, /nix/store path exit 1, clean exit 0; tag v0.1.0 exit 0, v0.2.0 exit 1 | 2nd review commit | author (low) |
