<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Development environment

Use the pinned devenv environment for development and CI. Commands are also listed in [AGENTS.md](../AGENTS.md).

## What you need

| Tool | Version | How you get it |
|---|---|---|
| Rust | pinned in `rust-toolchain.toml` | `rustup` reads the file; `scripts/setup` installs it |
| Verus | pinned in `scripts/setup` | `scripts/setup` fetches it into `.tools/` |
| Node and npm | Node 22 or newer | your package manager, for the desktop app |
| Python | 3.11 or newer, with PyYAML | or run the validator with `uv run --script` |
| Colima and Docker CLI | current | for container scenarios (macOS and Linux) |

## First setup

```sh
devenv shell -- plaza-setup  # Verus into .tools/ and UI dependencies
devenv shell -- plaza-check  # fast gate; must pass on a clean checkout
```

`scripts/setup` writes `.tools/env.sh`; `scripts/check` loads it. `.tools/` is not committed.
If a step cannot run on your machine, say which one when you report.

## devenv and CI

`devenv shell` provides the Rust toolchain pinned in `rust-toolchain.toml`, Node 22,
and the Tauri libraries on Linux. GitHub Actions runs the same `plaza-check` command
inside devenv. Require the `Lint, docs and trace` status in the main branch protection
settings to prevent merging pull requests when the check fails.

## Desktop app

The app is in `apps/plaza-desktop` (Tauri 2, Svelte 5, TypeScript). `plaza-desktop`
generates the required icons before starting Tauri. The fast `plaza-check` gate prepares the
icons through the same command and checks the native desktop build.

```sh
cd apps/plaza-desktop && npm ci --no-audit --no-fund && npm run check && npm test
```

## Containers with Colima

Container scenarios need a Docker-compatible runtime. On macOS use Colima (ADR-0018):

```sh
brew install colima docker docker-compose   # once
colima start                                # once per boot
scripts/e2e-compose                         # run the scenarios
```

CI uses Docker directly.

## Commands

```sh
scripts/check                 # fast gate: text, tickets, docs, trace, fmt, clippy, tests, desktop build
scripts/check --full          # CI gate: adds Verus proofs, cluster tests, UI checks
scripts/trace                 # rebuild docs/requirements/trace.md
cargo verus verify -p plaza-core
cargo test -p plaza-testkit   # cluster tests with real plazad processes
cargo run -p plaza-cli --bin plazad -- run --state /tmp/plaza-a
cargo run -p plaza-cli --bin plaza -- --state /tmp/plaza-a status
python3 scripts/okf_validate.py docs/research --strict
```

## Troubleshooting

- `cargo verus` not found: run `scripts/setup`, then `. .tools/env.sh`.
- `ModuleNotFoundError: yaml`: use `uv run --script scripts/okf_validate.py docs/research --strict`.
- Cluster tests fail to bind: they use loopback ports; stop other `plazad` processes.
