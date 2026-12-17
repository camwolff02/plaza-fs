# Plaza FS

Plaza FS is a decentralized, self-hosted file storage and sync system. It is inspired by
Syncthing (device-to-device sync, no central server) and by the everyday experience of
Google Drive (folders, versions, sharing), but the data stays on your machines.

Status: **implementation phase**. Requirements, architecture, and protocol are in
[docs/](docs/index.md); the Rust library is a Linux-core prototype with scoped capability
grants, key epochs, encrypted replica-target records, crash-safe local repository state, and a
presentation-free local daemon API boundary. Unix-socket RPC and the CLI remain in progress.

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

`plaza` is a local CLI over the persisted daemon boundary. It currently records opaque content
identifiers rather than reading filesystem bytes, and does not yet perform peer transport or
restore bytes from a snapshot.

```sh
store_dir=$(mktemp -d)
cargo run --bin plaza -- init "$store_dir" demo founder
cargo run --bin plaza -- commit "$store_dir" founder note.txt a1
cargo run --bin plaza -- grant-read "$store_dir" founder viewer note.txt
cargo run --bin plaza -- heads "$store_dir" viewer note.txt
cargo run --bin plaza -- backup "$store_dir" founder daily
```

Each mutating command atomically saves the repository state. `grant-read` is file-scoped; the
recipient can inspect only that file through this prototype interface.

## Contributing (agents and humans)

One ticket per change (`scripts/tk create`), the gate before claiming done
(`scripts/check`), and docs kept in sync with the code. See [AGENTS.md](AGENTS.md) for the
full rules and [docs/tickets.md](docs/tickets.md) for ticket conventions.
