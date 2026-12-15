# Plaza FS

Plaza FS is a decentralized, self-hosted file storage and sync system. It is inspired by
Syncthing (device-to-device sync, no central server) and by the everyday experience of
Google Drive (folders, versions, sharing), but the data stays on your machines.

Status: **research phase**. The design is not started yet; see [AGENTS.md](AGENTS.md) and
the research plan at [docs/research/plan.md](docs/research/plan.md).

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
src/                 Rust core (placeholder until the design phase)
```

## Building

```
cargo build       # build the core (placeholder library until the design phase)
scripts/check     # the gate: validates docs/ (OKF v0.3), then fmt, clippy, tests
```

Rust 1.90+ (edition 2024), `uv` for the docs validator, no system dependencies yet.

## Contributing (agents and humans)

One ticket per change (`scripts/tk create`), the gate before claiming done
(`scripts/check`), and docs kept in sync with the code. See [AGENTS.md](AGENTS.md) for the
full rules and [docs/tickets.md](docs/tickets.md) for ticket conventions.
