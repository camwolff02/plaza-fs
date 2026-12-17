# Plaza FS

Plaza FS is a decentralized, self-hosted file storage and sync system. It is inspired by
Syncthing (device-to-device sync, no central server) and by the everyday experience of
Google Drive (folders, versions, sharing), but the data stays on your machines.

Status: **two-peer folder-sync MVP**. Requirements, architecture, and protocol are in
[docs/](docs/index.md); the Rust library has scoped capability and persistence prototypes plus a
working Linux command-line path for manually paired Iroh peers to synchronize one folder. The
MVP has encrypted transport and plaintext working trees. It is not yet secure encrypted storage,
a complete sharing implementation, or a general replacement for Syncthing.

## Platform tiers

| Tier | Platform | Notes |
|---|---|---|
| 1 (first-class) | Linux | Primary development target |
| 2 | macOS, Android | Full support, tested |
| 3 | Windows, iOS | Best effort, documented gaps allowed |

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
src/                 Rust core prototype
```

## Building

```
cargo build       # build the in-memory core prototype
scripts/check     # the gate: validates docs/ (OKF v0.3), then fmt, clippy, tests
```

Rust 1.90+ (edition 2024), `uv` for the docs validator, no system dependencies yet.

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
