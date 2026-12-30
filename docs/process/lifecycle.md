<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Development lifecycle

Plaza is meant to be built and maintained by agents with little human supervision.
That only works if every change leaves a trail that the next agent can check without
asking anyone. The trail is four kinds of artifact, linked by IDs.

```mermaid
flowchart LR
  T[ticket<br/>.tickets/] -->|reqs:| R[requirement<br/>docs/requirements/]
  R -->|cited by| S[spec section<br/>spec/]
  R -->|cited by| D[design<br/>docs/design/, docs/decisions/]
  R -->|// REQ-...| C[code<br/>crates/, apps/]
  R -->|// verifies REQ-...| V[test or proof]
  V -->|evidence row| T
```

## The artifacts

**Ticket** (`.tickets/<id>.md`, `scripts/tk`). One per change. Its front matter lists the
requirements it serves in `reqs:`. Its body has these sections:

- `## Summary`
- `## Acceptance`: checkable lines.
- `## Decisions`: one row per choice among options that nobody asked for. Each row
  gives the choice, the options, the reason, and the requirement it serves.
- `## Evidence`: one row per requirement. Each row gives the check that settles it (a
  command or a reviewer), the result, the commit, and who produced it.

**Requirement** (`docs/requirements/<area>.md`). It states one thing a check can fail,
its source, its durability (`fluid`, `accepted`, `baselined`) and how it is verified.
IDs never change and are never reused; a dropped requirement stays, marked
`deprecated`, with the reason.

**Spec and design.** The spec says what any implementation must do on the wire. The
design says how this implementation does it. Both name the requirement IDs they serve.
A design choice that no requirement asks for is either a new `fluid` requirement or a
line in [the decision log](../decisions/index.md).

**Code and tests.** A `// REQ-XXX-NNN` comment marks the item that implements a
requirement. A `// verifies REQ-XXX-NNN` comment marks a test or proof that checks it.
`scripts/trace` builds [the matrix](../requirements/trace.md) and fails on gaps.

## Changing things that already exist

New facts can reach back to any earlier artifact. Change the artifact where it lives,
not around it:

- A design that shows a requirement is wrong changes the requirement. A `fluid` one
  changes with a decision line. An `accepted` one changes only if the change says why
  and the owner is asked again. A `baselined` one changes only with owner approval.
- A changed requirement sends you to every spec section, design paragraph, code site
  and test that cites its ID: `grep -rn REQ-XXX-NNN`.
- A wire change bumps the spec, the proto and the test vectors together.

## Evidence and trust

A claim starts at the trust of whoever made it. An author's own claim that something
works is the weakest evidence. It rises only when an executed check (a test, the
compiler, a proof) or a second, independent reviewer confirms it. Record which one in
the ticket's evidence row.

| Grade | Example |
|---|---|
| high | a Verus proof, or the spec text itself |
| moderate | a passing test, the type checker, a review by someone other than the author |
| low | a third-party web page |
| very low | the author's own statement, model memory |

Grade a chain by its weakest link. Several independent checks that agree raise the
grade by one step at most.

## Branches and merging

- Agent changes begin in a registered worktree nested in the primary checkout. The user
  retains the primary checkout; see [development environment](../development-environment.md).
- One topic branch and one pull request per ticket. Never commit to `main`.
- The author runs `scripts/check --full` or explains which tier could not run.
- A fresh-context agent that is not the author runs one adversarial round of
  [review-change](../../skills/review-change/SKILL.md). The author answers every finding in
  the pull request ([one round, then merge](review.md#one-round-then-merge)).
- The author monitors CI for the current PR head after each push, reports results in the
  session, and handles failures and stalled jobs as described in
  [implement-change](../../skills/implement-change/SKILL.md#monitor-pull-request-ci).
- When every finding is answered and CI is green on the current head, the author agent merges.

## The goal: Plaza built on Plaza

Every tool the lifecycle needs is a file in this repository: the tickets, the
requirements, the trace, the gate and the skills. None needs a hosted service. So the
repository can live in a Plaza folder and be developed by agents on several machines,
with the fleet tools ([fleet-v1](../../spec/fleet-v1.md)) used to deploy and debug
development builds on those machines.
