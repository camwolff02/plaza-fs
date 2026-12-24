<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Requirements

The living requirements list for Plaza. Each requirement has a stable ID that is never
changed or reused. Each one states one thing a check can fail, where it came from, how
durable it is, and how it is verified. `scripts/trace` reads these files and writes
[trace.md](trace.md), the matrix from each requirement to the spec, design, code and tests that
cite it. The gate fails when an implemented requirement has no code or no test citing it,
or when anything cites an ID that does not exist.

## Format

```
## REQ-<AREA>-<NNN>: <title>
- Statement: <one sentence a check can fail>
- Source: <who or what, and when>
- Durability: fluid | accepted | baselined
- Verify: test | proof | inspection | demonstration
- Status: implemented | planned | deprecated
```

Durability, from cheapest to costliest to change:

- `fluid`: proposed by an agent from research or design. Change, add or remove it when
  the work shows a better shape, and add a line to [the decision log](../decisions/index.md).
- `accepted`: the project owner asked for it. It may still change, but the change must
  say why, and the owner is asked again about that row.
- `baselined`: released behavior. A change alters shipped behavior and needs owner
  approval first.

A requirement whose only source is existing code stays `fluid` until someone confirms
it is intended, because code holds defects too.

## Citing a requirement

- Spec: write the ID in the section that specifies it.
- Code: a line comment `// REQ-SYN-001` at the item that implements it.
- Tests: a line comment `// verifies REQ-SYN-001` in the test, or a test name containing
  `req_syn_001`.
- Proofs: a Verus `proof fn` or `ensures` clause with a `// verifies REQ-...` comment.

## Areas

| File | Area |
|---|---|
| [sync.md](sync.md) | Folder synchronization (SYN) |
| [sharing.md](sharing.md) | Identity, sharing and permissions (SHR, SEC) |
| [remote.md](remote.md) | Remote file access (RMT) |
| [network.md](network.md) | Connectivity and discovery (NET) |
| [platform.md](platform.md) | API, UI, platforms, performance (API, UI, PLT, PRF) |
| [fleet.md](fleet.md) | Remote development operations (FLT) |
| [project.md](project.md) | Specification, verification and process (PRJ) |
