# Plaza FS

Plaza FS is a decentralized, self-hosted file storage and sync system. It is inspired by
Syncthing (device-to-device sync, no central server) and by the everyday experience of
Google Drive (folders, versions, sharing), but the data stays on your machines.

Status: **two-peer folder-sync MVP**. Requirements, architecture, and protocol are in
[docs/](docs/index.md); the Rust library has scoped capability and persistence prototypes plus a
working Linux command-line path for manually paired Iroh peers to synchronize one folder. The
MVP has encrypted transport and plaintext working trees. It is not yet secure encrypted storage,
a complete sharing implementation, or a general replacement for Syncthing.

## Platform support

| Platform | Current MVP status | What is still required |
|---|---|---|
| Linux | Verified command-line two-peer sync. | Persistent daemon, larger transfers, and production sharing. |
| macOS | Rust library and `mvp` facade are intended for a native shell, but no macOS build ran in this Linux workspace. | Native build and network test, then an app or File Provider adapter. |
| Android | Rust library and `mvp` facade are intended for a native shell, but no Android build ran in this workspace. | Android NDK build, Kotlin/JNI binding, storage permissions, and WorkManager or foreground-service lifecycle adapter. |
| Windows, iOS | Not started. | Platform adapters and validation. |

The shared `plaza_fs::mvp` module owns configuration, pairing, identity, one-session service,
synchronization, and status operations. A native shell can call it without invoking the CLI.
The shell, not the Rust core, decides how to schedule it. Mobile shells must use a visible or
resumable job instead of assuming a continuously running daemon.

## Repository layout

```
AGENTS.md            Canonical guide for agents and humans (read this first)
CLAUDE.md            Thin shim pointing at AGENTS.md
skills/              Harness-neutral skills (plain markdown, followable by hand)
  grounded-research/ Research workflow: knowledge base first, web when uncached
  tickets/           Ticket creation and status workflow
  finish-ticket/     Close-out checklist for a finished ticket
  update-docs/       Keep the OKF bundle true after a change
.tickets/            Ticket markdown files (one per change), driven by scripts/tk
scripts/
  tk                 Ticket CLI (create, ls, show, start, close, add-note, deps, ...)
  board              Kanban board of all tickets
  check              Quality gate: OKF validation + cargo fmt + clippy + tests
  okf_validate.py    OKF v0.3 bundle validator
docs/                OKF v0.3 knowledge bundle (index.md, log.md, requirements, decisions,
                     research, glossary, conventions)
apps/plaza-ui/       Tauri v2 and Svelte local control-plane demonstration
src/                 Rust core prototype
```

## Building

```
cargo build       # build the in-memory core prototype
scripts/check     # the gate: validates docs/ (OKF v0.3), then fmt, clippy, tests
```

Use [devenv](docs/development-environment.md) for the supported development toolchain. It
provides Rust, Node.js, pnpm, and the Linux Tauri build dependencies. After installing Nix and
devenv on a machine, run `devenv shell`, `plaza-setup`, and `plaza-check`.

## Demo installation

The current distribution path builds the Tauri AppImage inside devenv and installs it to the
user's local bin directory, without a system package manager:

```sh
curl -fsSL https://raw.githubusercontent.com/camwolff02/plaza-fs/main/scripts/install-demo.sh | sh
```

Review the script before piping it to a shell. It requires Nix, devenv, and Git, clones the
public repository, and builds the currently selected `PLAZA_REF` (default `main`). Signed release
artifacts and checksum verification remain future release work.

## Prototype CLI

`plaza` synchronizes one configured local folder with one manually paired Iroh peer. It reads
and verifies regular-file bytes, preserves concurrent edits as conflict copies, and persists the
last synchronized base under the folder's `.plaza/` directory.

This is a bounded demonstration, not a production service:

* both devices must manually exchange their node addresses and add each other before syncing;
* `serve` accepts one session and then exits;
* each file is limited to 256 KiB and an entire request or response is limited to 1 MiB;
* deletion, rename, permissions, symlinks, sparse files, encrypted-at-rest objects, dynamic
  grants, storage-only backup, and restore are not implemented.

The receiver must be running `serve` in another terminal. The following uses shell variables
only to preserve each JSON node address as one command-line argument:

```sh
first_state=$(mktemp -d)
second_state=$(mktemp -d)
first_folder=$(mktemp -d)
second_folder=$(mktemp -d)
printf 'from first\n' > "$first_folder/first.txt"
printf 'from second\n' > "$second_folder/second.txt"

cargo run --bin plaza -- init "$first_state" demo "$first_folder"
cargo run --bin plaza -- init "$second_state" demo "$second_folder"
first_address=$(cargo run --quiet --bin plaza -- identity "$first_state")
second_address=$(cargo run --quiet --bin plaza -- identity "$second_state")
cargo run --bin plaza -- peer-add "$first_state" "$second_address"
cargo run --bin plaza -- peer-add "$second_state" "$first_address"

# Terminal two:
cargo run --bin plaza -- serve "$second_state"
# Terminal one, while terminal two is serving:
cargo run --bin plaza -- sync "$first_state" "$second_address"

cargo run --bin plaza -- status "$first_state"
```

After the sync, both folders contain `first.txt` and `second.txt`. A conflicting concurrent edit
is retained under a `.plaza-conflict-<peer>-<digest>` filename instead of silently overwriting a
file.

## Contributing (agents and humans)

One ticket per change (`scripts/tk create`), the gate before claiming done
(`scripts/check`), and docs kept in sync with the code. See [AGENTS.md](AGENTS.md) for the
full rules and [docs/tickets.md](docs/tickets.md) for ticket conventions.
