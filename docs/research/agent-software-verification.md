---
type: Research Finding
title: "Verification methods for agent-maintained Rust software"
description: "A practical comparison of concurrency testing, bounded model checking, Rust specification tools, theorem proving, and system-level modeling for Plaza."
tags: [research, verification, rust, agents]
status: draft
generated: { by: codex/gpt-6, at: "2026-12-22T01:45:34Z" }
stale_after: "2027-06-22T01:45:34Z"
sources:
  - id: alphaproof-code
    resource: https://deepmind.google/blog/introducing-alphaproof-code/
    title: "AlphaProof Code: Verifying Signal's Security at the Machine-Code Level"
  - id: loom
    resource: https://docs.rs/loom/latest/loom/
    title: "loom - Rust"
  - id: kani
    resource: https://github.com/model-checking/kani
    title: "model-checking/kani"
  - id: kani-soundness
    resource: https://github.com/model-checking/kani/blob/main/docs/src/soundness.md
    title: "Kani soundness and limitations"
  - id: verus
    resource: https://github.com/verus-lang/verus
    title: "verus-lang/verus"
  - id: lean
    resource: https://lean-lang.org/theorem_proving_in_lean4/Introduction/
    title: "Theorem Proving in Lean 4: Introduction"
  - id: tla
    resource: https://lamport.azurewebsites.net/pubs/spec-and-verifying.pdf
    title: "Specifying and Verifying Systems With TLA+"
  - id: tla-rust
    resource: https://github.com/spacejam/tla-rust
    title: "spacejam/tla-rust"
---

# Summary

AlphaProof Code describes a research system that verifies Signal security properties through formalization down to machine code, with substantial translation and proof infrastructure.[^alphaproof-code]
Loom systematically explores concurrent interleavings in tests, Kani performs bit-precise bounded model checking for Rust, Verus checks specifications on a supported Rust subset, Lean supports interactive theorem proving, and TLA+ models concurrent and distributed system behavior above implementation details.[^loom][^kani][^kani-soundness][^verus][^lean][^tla]

# Details

Loom permutes valid concurrent executions under the C11 memory model and reduces the explored state space to make concurrency tests practical.[^loom]
Kani uses bounded model checking, so loop unwind bounds and documented limitations matter when interpreting a passing proof run.[^kani-soundness]
Verus supports specification-driven static verification for a subset of Rust and is under active development.[^verus]
Lean frames formal verification as expressing system claims mathematically and proving them with automated and interactive tools.[^lean]
TLA+ is intended to specify and check concurrent algorithms and protocols at a high level, separate from a particular implementation.[^tla]
The `tla-rust` project is a Rust-oriented adaptation, but its current maintenance and suitability need further review before relying on it.[^tla-rust]

# Implications for Plaza FS

Analysis: Do not install every tool as a repository-wide gate. Start with risk-based tiers: Loom around small synchronization primitives; Kani harnesses for parsers, bounds, state transitions, and capability checks; TLA+ models for replication, membership epochs, restore/retention, and crash behavior. Consider Verus for isolated invariants only after a small toolchain and maintenance trial. Lean/AlphaProof-scale proof translation is a research path for security-critical components, not an assumed default for routine agent changes.

Analysis: Agent workflow should require each change to state its invariant and evidence level, keep executable tests distinct from proofs, run specialized checks only for affected components, and preserve model/proof artifacts beside the behavior they specify. CI budgets and toolchain reproducibility are part of the evaluation.

Analysis: A concrete next action is a time-boxed spike comparing Loom and Kani on a small Plaza state machine, plus a TLA+ model of one replication or restore invariant. Record setup cost, coverage limits, counterexample quality, CI runtime, and agent usability before changing the standard gate.

# See also

* [Conflict resolution](conflict-resolution.md) - replication invariants suitable for modeling.
* [State and indexing](state-and-indexing.md) - transactional state and crash recovery.

[^alphaproof-code]: "AlphaProof Code: Verifying Signal's Security at the Machine-Code Level", <https://deepmind.google/blog/introducing-alphaproof-code/>
[^loom]: "loom - Rust", <https://docs.rs/loom/latest/loom/>
[^kani]: "model-checking/kani", <https://github.com/model-checking/kani>
[^kani-soundness]: "Kani soundness and limitations", <https://github.com/model-checking/kani/blob/main/docs/src/soundness.md>
[^verus]: "verus-lang/verus", <https://github.com/verus-lang/verus>
[^lean]: "Theorem Proving in Lean 4: Introduction", <https://lean-lang.org/theorem_proving_in_lean4/Introduction/>
[^tla]: "Specifying and Verifying Systems With TLA+", <https://lamport.azurewebsites.net/pubs/spec-and-verifying.pdf>
[^tla-rust]: "spacejam/tla-rust", <https://github.com/spacejam/tla-rust>
