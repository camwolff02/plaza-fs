<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Engineering rules

Plaza is infrastructure: people trust it with their only copy of a file. These rules
apply to code you write or change. The lints in `Cargo.toml` enforce most of them, so
`scripts/check` tells you when you break one.

## Errors and panics

- No `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!` or slice indexing outside
  tests (lints deny them). Return a `Result` with a named error. Use `get(i)`,
  `split_at_checked`, `chunks_exact` and `try_into`.
- Untrusted input never panics. Anything from the network or the disk is untrusted.
- Integer arithmetic says what happens on overflow: `checked_*` by default,
  `saturating_*` for counters shown to users, `wrapping_*` only for hashes. Bare `+ - *`
  are denied outside tests and `plaza-core` (where Verus proves them safe).
- No `as` casts: use `From`, `TryFrom` or `u64::from`.
- An error carries enough context to diagnose from one log line. A bare `String` error,
  `Result<_, ()>`, or a variant named `Error` is not an error type. Use `thiserror` per
  crate. Prefer a new variant to a new enum.
- A dropped `Result` is a defect. Propagate it, log it, or count it. `let _ =` is allowed
  only where failure is harmless, with the reason stated once.

## Types

- Encode invariants in types: newtypes for ids, private fields with validating
  constructors, enums instead of flags. A `match` on a project enum has no wildcard arm,
  so a new variant is a compile error everywhere it matters.
- Validate config when it is loaded and reject it with a named error, so a bad config
  fails at start, not at the first sync.

## Concurrency and I/O

- Async code uses `tokio`. Never block an async task with file hashing or heavy work:
  use `spawn_blocking`.
- Every loop that waits on the network has a timeout or a bound.
- Treat the network as unreliable. Messages may be missing, repeated, late or hostile.
  None of these may leave a folder in a state it cannot leave.
- File writes that replace content go to a temporary file, are fsynced, and are then
  renamed. Never write a partly received file to its final path.

## Logging and telemetry

- Use `tracing`. Message text is a constant; values are fields:
  `info!(folder = %id, files = n, "scan finished")`.
- Never log or export file names, file content, personal names or keys at `info` or
  above, and never send telemetry anywhere the user did not configure (REQ-FLT-004).

## Dependencies

- Prefer the standard library and the dependencies already in `[workspace.dependencies]`.
- A new dependency needs a decision line in the ticket: what it does, why existing code
  cannot, and what it pulls in. Add it to the root `Cargo.toml` only.

## Tests

- Non-trivial logic leaves at least one test that fails if the logic breaks.
- Expected values come from an independent source: a hand-derived value, the spec, or a
  test vector. Never compute the expected value with the code under test.
- Name constants in tests, not their values (`MIN_BLOCK_SIZE + 1`, not `131073`).
- No shared mutable state between tests. Use a fresh temp directory per test.
- No sleep-and-hope. Wait on an event or poll a condition with a deadline, and fail
  with a message saying what did not happen.
- Multi-node behavior is tested with `plaza-testkit` (real processes), not with mocks.

## Comments and docs

- Every public item has a short doc comment saying what it is. A public fallible
  function says when it fails.
- Comment only what the code cannot say: an invariant, an ordering constraint, a hazard
  where the obvious edit is wrong, or an outside authority (a spec section). Keep a
  sentence only if you can name the wrong edit someone would make without it.
- History goes in commit messages, not comments.
- Requirement citations (`// REQ-...`, `// verifies REQ-...`) are the one kind of
  comment that is always allowed.

## Files

- Item order in a file: imports, constants, types with their impls, free functions,
  then `#[cfg(test)] mod tests` last.
- Keep a file under about 800 lines; split by responsibility, not by size alone.
