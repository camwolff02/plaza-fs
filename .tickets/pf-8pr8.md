---
id: pf-8pr8
status: in_progress
deps: []
links: []
created: 2026-12-29T01:20:15Z
type: task
priority: 2
assignee: cam
---
# Fix plaza-check toolchain and enforce its gate

Correct the development check toolchain mismatch and ensure the check gates changes before merge.

## Acceptance Criteria

plaza-check runs with the pinned toolchain; a required pre-merge or pre-push check prevents broken changes.


## Notes

**2026-12-29T01:21:30Z**

## Decisions
No product requirement applies: this ticket concerns the development environment and merge enforcement.

## Evidence
NOT VERIFIED: devenv shell -- plaza-check: filesystem full; devenv could not write nixpkgs config. The devenv-provided Rust 1.99.1 does not meet the workspace Rust 1.100 minimum. GitHub branch protection could not be inspected because api.github.com was unreachable. Remaining work: align the devenv toolchain with rust-toolchain.toml, run the gate in devenv on CI, and require its status for main.

**2026-12-29T01:25:53Z**

## Decisions
Use devenv rust-overlay pinned in devenv.lock to supply the exact rust-toolchain.toml compiler, formatter and Clippy. The existing nixpkgs toolchain is older than the workspace minimum; rust-overlay provides the pinned upstream components as Nix derivations and follows the existing nixpkgs input.

**2026-12-29T01:29:29Z**

## Evidence
- devenv shell -- plaza-check: fast gate passed after selecting Rust 1.100.1 from rust-toolchain.toml.
- devenv shell -- actionlint -color: passed for the updated CI workflow.
- GitHub main branch protection now requires all seven CI job contexts, including for administrators.
- CI and independent review remain pending on the pull request.

**2026-12-29T01:41:29Z**

CI follow-up: add curl and unzip from the pinned nixpkgs input so Verus setup does not execute host utilities with the devenv library path. CI reproduced a host curl and Nix glibc incompatibility; these tools are needed to fetch and unpack the existing pinned Verus release.
