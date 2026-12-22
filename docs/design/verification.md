<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Verification

This page says how Plaza's claims are checked, which tier checks what, and what is not
checked. Serves REQ-PRJ-002, REQ-PRJ-003 and REQ-PRJ-004.

## What is proved

`plaza-core` holds every decision that all peers must make identically, written so that
[Verus](https://github.com/verus-lang/verus) can prove it. The same source compiles
with plain `cargo`: the `vstd` crate erases specifications and proofs in normal builds.
`cargo verus verify -p plaza-core` proves the following. CI runs it on every change.

| Module | Proved | Requirement |
| --- | --- | --- |
| `role` | role ranks are totally ordered; `may_grant` allows only roles up to the author's and never owner | REQ-SHR-003 |
| `path` | `covers` is exactly subtree containment, and is reflexive and transitive; `is_normalized` matches its specification | REQ-SYN-011, REQ-SHR-002 |
| `vector` | `compare` returns the true causal relation; `merge` is the pointwise maximum and well formed; `update` strictly increases only the updating device's counter | REQ-SYN-005 |
| `conflict` | `wins` is a strict total order on conflict keys: for distinct keys exactly one wins, and winning is transitive | REQ-SYN-005 |
| `lease` | a transfer moves the lease to exactly the next epoch; two transfers accepted from one held state come from the same holder at the same epoch | REQ-SYN-009 |
| `acl` | `apply` keeps the owner, never creates an owner grant, rejects a grant above the author's role, and leaves the state unchanged on error | REQ-SHR-003 |
| `blocks` | chosen block sizes are valid; block counts cover the file exactly; offsets do not overflow | REQ-SYN-002 |

The verifier also proves that no arithmetic in the crate overflows and no index is out
of bounds. That is why `plaza-core` alone may use bare arithmetic and indexing.

Proofs are only as good as their specifications. Each `ensures` clause is reviewed
against the spec text it claims to capture, and every proof is checked once by
planting a bug and seeing verification fail ([write-proof](../../skills/write-proof/SKILL.md)).

## What is tested

| Tier | Command | Checks |
| --- | --- | --- |
| Unit and property | `cargo test --workspace` | Each crate. Property tests (proptest) cover the same `plaza-core` functions on random inputs, the ACL fold's order independence, and codec round trips. `plaza-proto` checks the shared test vectors in `spec/vectors/`. |
| Cluster | `cargo test -p plaza-testkit` | 2 to 5 real `plazad` processes on loopback, each with its own state directory and folders, driven through the Control API: sync, deletes, renames, conflicts, ignores, folder kinds, leases, sharing and revocation, invitations, linking, on-demand access through WebDAV, fleet status, telemetry, updates and rollback. Runs on Linux and macOS in CI. |
| Container | `scripts/e2e-compose` | The fleet and sync scenarios across separate containers on a Docker network, with an operator container that reaches nodes only over the Plaza network. Uses Colima locally and Docker in CI. |
| UI | `npm run check`, `npm test` in `apps/plaza-desktop` | Type checks, the Control API client, the plain-language text, and the share sheet. |

## What is not verified

- The I/O layers (scanner, puller, transport, store) are tested, not proved. Their
  safety rules (verify before rename, never write outside the root) have targeted
  tests.
- The ACL ordering (topological sort) is tested for order independence but not
  proved. Only each fold step is proved.
- NAT traversal across real networks (REQ-NET-002) is demonstrated by hand, not in CI,
  because CI runners share one network.
- Cryptographic primitives come from audited crates (`ed25519-dalek`, `blake3`, iroh's
  TLS stack) and are not re-verified here.
