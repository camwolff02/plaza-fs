---
name: write-proof
description: Write or change a Verus proof in plaza-core and verify it with cargo verus. Use when adding a decision function, an ensures clause, a loop invariant or a lemma.
---
<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Write a proof

Why: [ADR-0014](../../docs/decisions/adr-0014-formal-verification-verus.md). Method:
[docs/design/verification.md](../../docs/design/verification.md).

## Where code lives

- Proofs live in `crates/plaza-core`, inside `verus! { ... }` blocks. The crate does no I/O.
- It uses `vstd` from crates.io, so plain `cargo build` and `cargo test` still work.
- In scope: roles, paths, version vectors, conflict order, leases, the ACL step, block math.
  Out of scope: disk, network, database. Tests cover those.

## Steps

1. **Setup once.** `scripts/setup`, then `. .tools/env.sh`. Check: `cargo verus --version`.
2. **State the requirement.** Name the `REQ-` id this function serves. Read its text.
3. **Write the spec first.** A `spec fn` says what is true. Then the `fn` with
   `requires` (what callers promise) and `ensures` (what you guarantee).
   ```rust
   // REQ-SHR-003
   pub fn can_write(role: Role) -> (r: bool)
       ensures r == (role == Role::Editor || role == Role::Manager || role == Role::Owner)
   { ... }
   ```
4. **Verify.** `cargo verus verify -p plaza-core`. Read the first error only, then fix it.
5. **Loops.** Add `invariant` lines that hold before and after each pass, and
   `decreases n - i` so the loop ends. State what is true of the part already processed.
6. **Recursion.** Add `decreases` on a value that gets smaller.
7. **Triggers.** A `forall` or `exists` needs a trigger. If Verus says it could not infer one,
   write `#[trigger]` on the term that appears in your facts, or `#![trigger f(x)]`. If a
   proof fails only on a quantifier, add a `proof fn` lemma that gives the instance.
8. **Lemmas.** Prove a general fact in a `proof fn`, then call it where needed. Use
   `assert(...)` as a stepping stone and remove it when the proof passes without it.
9. **Cite.** Put `// verifies REQ-XXX-NNN` on the proof or `ensures`.
10. **Plant a bug.** Change one operator in the code (`<` to `<=`). Run
    `cargo verus verify -p plaza-core`: it MUST fail. Restore the code. If it still passes,
    the `ensures` is too weak: strengthen it.
11. **Record time.** Note the verify time (`time cargo verus verify -p plaza-core`) in the
    ticket evidence row. If a proof takes over 30 seconds, split it or add `#[verifier::rlimit]` with a reason.
12. **Gate.** `scripts/check --full`. Quote the output.

## Never

- Never weaken an `ensures`, add `assume`, `admit`, or `#[verifier::external_body]` to pass.
  If a spec is wrong, change the requirement through a ticket.
- Never add I/O or a dependency to `plaza-core`.

## Done looks like

- `cargo verus verify -p plaza-core` prints `0 errors`, quoted.
- The planted bug failed the proof, and you restored it.
- Proof time recorded, and `// verifies REQ-...` present.
