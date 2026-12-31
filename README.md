<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Plaza

Plaza is a decentralized file system. Your devices sync folders directly with each other, with
no central server. You share a folder with people the way you share a document: as a viewer,
an editor, or a manager. You can open a shared folder as a network drive without syncing all of it.

Plaza has two parts:

- **The specs** in [spec/](spec/README.md). They define the wire protocol, identity and
  sharing, discovery, the local Control API, and fleet operations. Anyone can implement them.
- **The reference implementation** in Rust, in [crates/](crates/), with a desktop app in
  [apps/plaza-desktop/](apps/plaza-desktop/).

Status: **MVP under active development.** It is not yet audited. Do not use it for data you
cannot lose.

## Install as a user

Download a build from the [releases page](https://github.com/camwolff02/plaza-fs/releases).
Each file has a `.sha256` checksum beside it.

- **Desktop app:** `.dmg` for macOS (Apple silicon), `.deb` or `.AppImage` for Linux. The macOS
  app is not signed yet: after you drag it to Applications, run
  `xattr -dr com.apple.quarantine /Applications/Plaza.app` once, then open it. Make an
  AppImage executable before you run it: `chmod +x Plaza_*.AppImage`.
- **Command line and daemon:** `plaza-<version>-<target>.tar.gz` holds `plaza` and `plazad`.

```
tar -xzf plaza-<version>-<target>.tar.gz
cd plaza-<version>-<target>
export PLAZA_STATE=~/.local/share/plaza   # where the node keeps its keys and database
./plazad init --name "My laptop"          # once: creates this device's keys
./plazad run                              # start the node
```

In another terminal, set the same `PLAZA_STATE`, then run `./plaza status`.

## What it does

| Feature | Where it is specified |
| --- | --- |
| Device-to-device folder sync over QUIC (TLS 1.3, raw public keys) | [spec/pxp-v1.md](spec/pxp-v1.md) |
| Block-level transfer, version vectors, conflict copies, file versions | [spec/pxp-v1.md](spec/pxp-v1.md) |
| Write leases: only the lease holder edits a file, others make conflict copies | [spec/pxp-v1.md](spec/pxp-v1.md) |
| People (personas) with many devices, device linking | [spec/identity-v1.md](spec/identity-v1.md) |
| Signed, append-only sharing log: viewer, editor, manager, owner, per path | [spec/identity-v1.md](spec/identity-v1.md) |
| Invitation links | [spec/identity-v1.md](spec/identity-v1.md) |
| LAN discovery and optional global discovery servers | [spec/discovery-v1.md](spec/discovery-v1.md) |
| Remote access through WebDAV, on-demand folders | [spec/control-v1.md](spec/control-v1.md) |
| Local Control API for apps, the CLI and agents | [spec/control-v1.md](spec/control-v1.md) |
| Operator fleet: status, telemetry, signed updates with rollback, remote Control API calls (full control), opt-in only | [spec/fleet-v1.md](spec/fleet-v1.md) |

Plaza has no telemetry and no central server. It talks only to your peers and to the servers
your config file names. The default config sets `relay = "default"`, which uses the public iroh
relays when two devices cannot connect directly; set it to `"disabled"` or to your own relay
URLs to avoid them. Relays forward encrypted traffic and cannot read it. Fleet access is off
until you list an operator in your config.

## Quick start

```
scripts/setup                          # toolchain, Verus, UI dependencies
cargo build --release
export PLAZA_STATE=~/.local/share/plaza  # where the node keeps its keys and database
target/release/plazad init --name "My laptop"
target/release/plazad run              # start the node under its supervisor
target/release/plaza status
target/release/plaza folders add Shared ~/Shared
target/release/plaza share <folder-id> --role editor   # prints a plaza-invite: link
```

On the other device: `plaza join <plaza-invite:...> ~/Shared`. Without a path, `plaza join`
only shows what the invitation offers.

## Repository layout

```
spec/              Protocol and API specs (CC-BY-4.0), protobuf schema, test vectors
crates/
  plaza-core       Pure logic: roles, paths, ACL fold, leases, conflicts (Verus-verified)
  plaza-proto      Generated wire types, framing, ids, signatures
  plaza-store      Local database (redb)
  plaza-sync       Scanner, puller, versioner, ACL log, leases, filters
  plaza-net        QUIC transport, PXP sessions, discovery clients
  plaza-node       The node: sessions, Control API, WebDAV, fleet, updates
  plaza-cli        plazad and plaza binaries
  plaza-discovery  Global discovery server
  plaza-testkit    Multi-process cluster tests on loopback
apps/plaza-desktop Tauri 2 and Svelte desktop app
docs/              Requirements, design, decisions, process (an OKF bundle)
skills/            Harness-neutral workflows for agents and people
scripts/           check, setup, trace, lint-text, tickets
```

## Checks

```
scripts/check          # text, docs, trace, fmt, clippy, unit tests
scripts/check --full   # adds Verus proofs, cluster tests, UI checks, desktop build
```

Every requirement in [docs/requirements/](docs/requirements/index.md) traces to code and to a
test. `scripts/trace` writes the matrix and fails on a gap.

## Contributing

Start with [AGENTS.md](AGENTS.md), which is the guide for people and coding agents alike, then
[CONTRIBUTING.md](CONTRIBUTING.md). Report security issues as [SECURITY.md](SECURITY.md) says.

## License

Code: [AGPL-3.0-only](LICENSE). Specs and docs: [CC-BY-4.0](LICENSES/CC-BY-4.0.txt).
