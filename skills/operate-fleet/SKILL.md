---
name: operate-fleet
description: Run a development cluster of Plaza nodes across machines as an agent: set up operators and release keys, read status, restart, and ship a signed patch. Use for multi-machine dev builds.
---
<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Operate a fleet

Spec: [spec/fleet-v1.md](../../spec/fleet-v1.md). Why: [ADR-0016](../../docs/decisions/adr-0016-fleet-administration-and-signed-updates.md).
The command names below are the planned surface. Exact flags are in `plaza --help` and
`plaza <command> --help`; trust the help over this page. The connection options
`--operator` (or `PLAZA_OPERATOR`), `--addr`, `--relay` and `--lan` go before the
subcommand, for `plaza fleet` and for `--remote`.

Fleet control is off by default. A node answers an operator only if the node's owner put
that operator in its own operator list (REQ-FLT-004). Never add yourself to a node you do
not own, and never turn on telemetry that the owner did not ask for.

## Steps

1. **Make the operator persona** on the machine that will run commands:
   `plaza operator init --state ~/.plaza-op`. Note the persona id it prints.
2. **Make a release key** on a trusted machine: `plaza release keygen --out release.key`.
   Keep the secret half off the nodes. Note the public key.
3. **Initialize each node** to trust them. For each machine:
   `plazad init --state <dir> --fleet-operator <persona-id> --release-key <public-key>`.
   An empty operator list means the node refuses every fleet request.
4. **Run the supervisor, not the bare daemon:** `plazad run --state <dir>`. It restarts the
   daemon and rolls back a bad update.
5. **Check the fleet.** `plaza fleet status`. For each node read: `device_name`, `version`,
   `release_number`, `uptime_s`, folder states, and `last_update.result`.
6. **Read telemetry.** `plaza fleet telemetry <node>`. It returns the node's local event
   ring. Read it, do not copy it off the fleet.
7. **Build and sign a patch.**
   `cargo build --release -p plaza-cli`, then
   `plaza release sign --key release.key --number <N> --target <triple> --binary <path> --out release.manifest`.
   `<N>` must be higher than every installed `release_number`.
8. **Ship it.** `plaza fleet update <node> release.manifest`. The node verifies the
   signature, the target and the number, stages the binary and the supervisor swaps it in.
9. **Verify the patch.** Wait for the restart, then `plaza fleet status`. Done means, for
   every updated node: `release_number` equals `<N>`, `last_update.result` is `installed`,
   and the folders report healthy.
10. **If it fails.** `rolled_back` means the health check failed and the old build runs.
    `rejected` carries a reason (bad signature, old number, wrong target). Fix it and
    sign a new number. Never reuse a number.
11. **Restart if needed:** `plaza fleet restart <node>`.
12. **Run any command on a node.** `plaza --remote <node> <command>` runs a normal `plaza`
    subcommand on that node instead of a local one: `status`, `folders list`,
    `folders add`, `share`, `join`, `ls`, `cat`, `put` and the rest (REQ-FLT-005). Put the
    connection options before the subcommand:
    `plaza --remote <node> --operator <dir> --addr <ip:port> folders list`. Paths in
    `folders add` and `join` are paths on the remote node, so give them absolute. A body
    or an answer larger than 31 MiB does not fit one call. `release`, `operator` and
    `fleet` run on this machine and refuse `--remote`. An operator has the same control
    as the node's own user, so list one only on nodes you own.

## Done looks like

- `plaza fleet status` output quoted, one row per node, showing the new `release_number`
  and `installed`.
- A failed node is named with its `last_update.reason`.
- Secret keys were never printed or committed.
