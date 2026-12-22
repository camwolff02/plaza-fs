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
| Linux | Native Tauri package builds in devenv; UI pairing and bounded two-peer sync are locally tested. | A real two-PC smoke test remains required. |
| macOS on Apple Silicon | The source installer now builds a native `.app` bundle on Darwin. | An M2 build and Linux-to-Mac network smoke test must be performed on the MacBook. |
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

The current distribution path builds the Tauri application inside devenv and installs a local
launcher, without a system package manager:

```sh
curl -fsSL https://raw.githubusercontent.com/camwolff02/plaza-fs/main/scripts/install-demo.sh | sh
```

Review the script before piping it to a shell. It requires Nix, devenv, and Git, clones the
public repository, and builds the currently selected `PLAZA_REF` (default `main`). Signed release
artifacts and checksum verification remain future release work.

### M2 MacBook preparation

On the MacBook, install Apple's Command Line Tools first, then install Nix and devenv using their
supported instructions. The same source installer builds `Plaza.app` locally and installs the
`plaza` launcher. The app's pairing and synchronization workflow is entirely in the UI after
launching it. The M2 build and the Linux-to-Mac transfer are the remaining physical smoke-test
steps and have not been run in this Linux workspace.

```sh
xcode-select --install
curl -fsSL https://raw.githubusercontent.com/camwolff02/plaza-fs/main/scripts/install-demo.sh | sh
plaza
```

## Two-PC UI smoke test

After installing on the Linux PC and M2 MacBook, use the Plaza app only:

1. Launch Plaza on each PC. The first launch creates and displays `Documents/Plaza`; use
   **Choose folder** to select an existing folder instead.
2. On each PC choose **Ready to receive**, then copy its pairing address.
3. On PC A paste PC B's address under **Pair a device** and choose **Add device**. Repeat in
   the other direction on PC B. Mutual pairing is required by this MVP.
4. Put a small regular file, at most 256 KiB, in either selected folder. Leave Plaza open on
   the receiving PC.
5. On the other PC choose the paired device under **Sync now**, then choose **Sync now**.
   Refreshing the app shows the resulting file count. Concurrent edits are retained as
   `.plaza-conflict-...` copies instead of being overwritten.
   If the sync folder runs out of disk space, Plaza explains that space must be freed before
   retrying and includes the underlying filesystem error.

While a sync is running, the app shows an activity indicator. If the connection times out,
check that both devices are online and ready to receive, then try again. The pairing stays saved.

The app has no system service, proxy, domain, Docker, Tailscale, or mesh-VPN prerequisite.
It uses Iroh connectivity while both apps are open. Local diagnostics, with no default remote
export, are shown in the app.

Current MVP limits: one selected root; manual sync only; mutual allowlisting; regular files
only; 256 KiB per file and 1 MiB per request or response. Delete propagation, rename handling,
permissions, symlinks, sparse files, encrypted-at-rest storage, sharing, backup, and realtime
sync are not implemented.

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
