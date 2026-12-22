---
name: run-cluster-tests
description: Run and read Plaza cluster tests (real plazad processes on loopback) and container scenarios with Colima. Use when testing sync, sharing, leases or networking across several nodes.
---
<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Run cluster tests

Tiers: [ADR-0018](../../docs/decisions/adr-0018-test-tiers-and-colima.md). The test harness
is the `plaza-testkit` crate, which starts real `plazad` processes with temporary state
directories.

## Loopback cluster tests

1. Build once: `cargo build --locked -p plaza-cli`.
2. Run all: `cargo test --locked -p plaza-testkit -- --test-threads 2`.
3. Run one: `cargo test --locked -p plaza-testkit <test_name> -- --nocapture`.
4. Cite the requirement the test serves: `// verifies REQ-SYN-009`.

## Container scenarios

1. Start the runtime once per boot: `colima start` (macOS). On CI Docker is already running.
2. Check: `docker ps` must not error.
3. Run: `scripts/e2e-compose`. It builds the image and runs each scenario with
   `docker compose` (NAT, relay, partition, restart).
4. Stop: `scripts/e2e-compose --down` if it supports it (see its `--help`), else
   `docker compose down -v` in the scenario folder. Do not leave containers running.

## Read a failure

1. Find the first failing assertion. Ignore the later ones; they follow from it.
2. The testkit prints each node's name, state directory and log path. Open the log of the
   node that disagreed: `tail -n 100 <state>/plazad.log`.
3. Ask a node what it thinks: `plaza --state <state> status`.
4. Decide which side is wrong: the spec (`spec/pxp-v1.md`), the node, or the test.
   The spec wins. A flaky test is a defect: do not add a sleep, wait on an event.
5. Reproduce with `--test-threads 1` and the same seed if the test prints one.
6. If a port bind fails, another `plazad` is running; stop only the ones you started.
7. File a defect you will not fix now with `scripts/tk create`.

## Done looks like

- The command and its last lines are quoted.
- A failure names the first failing assertion and the node log line that explains it.
- No container or `plazad` process that you started is left running.
