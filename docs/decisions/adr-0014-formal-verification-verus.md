<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# ADR-0014: Formal verification with Verus

Status: accepted. Date: 2026-12-22. Decided by: project owner.

## Context

Sync and access control are easy to get wrong in rare cases that tests miss. The owner asked for proof. Quote: "if possible, I think it would be great to formally verify this for the MVP, likely using verus-lang/verus".

## Decision

- Decisions are written in `verus!` blocks in `plaza-core`. They compile with plain `cargo`, using `vstd` from crates.io.
- CI proves them with `cargo verus verify -p plaza-core`.
- Scope: roles, paths, version vectors, conflict order, leases, the ACL step, and block math.
- Out of scope: the I/O layers (disk, network, database). Tests cover them.
- Rejected: Kani only, because it bounds the proof. Rejected: TLA+ only for the MVP, because it checks a model and not the Rust.

## Consequences

- A proof is never weakened to make the gate pass. See `skills/write-proof`.
- CI needs the pinned Verus release, which `scripts/setup` fetches into `.tools/`.
- `plaza-core` has no I/O and few dependencies, so that it can be proved.

Serves: REQ-PRJ-002
