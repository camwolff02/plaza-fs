<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# ADR-0013: Single-writer write leases

Status: accepted. Date: 2026-12-22. Decided by: project owner.

## Context

Two computers may change the same file before they sync. Syncthing keeps both as a conflict copy. The owner asked for a stronger tool. Quote: "injecting rust-style ownership semantics to control which device can modify a file vs who can read it (to solve the multiple computers modify the same file before sync problem)".

## Decision

- A folder may be in leased mode. A device must hold the write lease for a path before it changes it, as Rust code must own a value before it mutates it.
- Many devices may read. One device writes. A lease is granted, renewed, released or revoked through PXP.
- Open folders keep Syncthing-style conflict copies. Nothing is overwritten silently in either mode.
- The lease rules are pure functions in `plaza-core` and are proved (ADR-0014).

## Consequences

- Leased mode needs a reachable lease holder. An offline device cannot take a lease and may not write the path.
- The conflict-copy path stays and must stay tested.
- The spec is `spec/pxp-v1.md`.

Serves: REQ-SYN-009, REQ-SYN-005
