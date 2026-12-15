---
type: Research Finding
title: "Conflict resolution: preserve concurrent file versions"
description: "How Syncthing, Git, and CRDTs distinguish concurrent changes from the policies that reconcile them."
tags: [research, conflicts, version-vectors, merge, crdt]
status: stable
generated: { by: codex/gpt-5, at: "2026-12-14T00:00:00Z" }
stale_after: "2027-06-14T00:00:00Z"
sources:
  - id: syncthing-bep
    resource: https://docs.syncthing.net/specs/bep-v1.html
    title: "Block Exchange Protocol v1"
  - id: syncthing-syncing
    resource: https://docs.syncthing.net/users/syncing.html
    title: "Understanding Synchronization"
  - id: git-merge
    resource: https://git-scm.com/docs/git-merge
    title: "git-merge Documentation"
  - id: crdt-survey
    resource: https://perso.lip6.fr/Marc.Shapiro/papers/2018/CRDTs-Springer2018-authorversion.pdf
    title: "Conflict-free Replicated Data Types"
---

# Summary

Syncthing records a per-file version vector and, when simultaneous differing modifications
occur, retains a renamed conflict copy rather than silently choosing one file.[^syncthing-bep][^syncthing-syncing]
Git performs a three-way merge against a common ancestor and exposes overlapping textual
changes for human resolution.[^git-merge]
CRDTs make convergence deterministic only for data types with explicitly defined concurrency
semantics, not for arbitrary opaque files.[^crdt-survey]

# Details

Syncthing's file metadata contains a version vector whose counters describe updates by cluster
members, and the folder, name, and version together identify file contents at a point in
time.[^syncthing-bep]
When two devices modify a file simultaneously to different content, Syncthing renames one to a
`sync-conflict` copy, and continues to propagate that copy because it cannot know which version
is best for the user.[^syncthing-syncing]

Git stores a common ancestor and the two candidate versions for conflicting paths during a
merge.[^git-merge]
It incorporates non-overlapping edits automatically but leaves overlapping text as a conflict
for resolution instead of arbitrarily choosing one side.[^git-merge]

CRDT replicas can accept updates without coordination and deterministically converge once they
receive the same set of updates.[^crdt-survey]
The CRDT literature states that concurrency semantics are specific to the data type, and that
some data types admit multiple reasonable outcomes for concurrent operations.[^crdt-survey]

# Implications for Plaza FS

Analysis: Adapt causality-aware version metadata for conflict detection. Preserve every
concurrent opaque-file version and surface the conflict to users, rather than implementing
last-writer-wins as the default. Text-specific three-way merging can be an opt-in helper after a
future design establishes a durable common ancestor. CRDTs may later serve structured Plaza FS
metadata or collaborative document features, but they are not a universal merge mechanism for
arbitrary encrypted file bytes.

# Verdict

Verdict: **adapt** Syncthing's loss-avoiding conflict copies and causal metadata, **inspire**
from Git's common-ancestor merge for compatible text, and **inspire** from CRDTs only where a
future data type has explicit convergent semantics.

# See also

* [Sync architectures](sync-architectures.md) - the metadata exchange that carries file versions.

[^syncthing-bep]: Block Exchange Protocol v1, <https://docs.syncthing.net/specs/bep-v1.html>
[^syncthing-syncing]: Understanding Synchronization, <https://docs.syncthing.net/users/syncing.html>
[^git-merge]: git-merge Documentation, <https://git-scm.com/docs/git-merge>
[^crdt-survey]: Conflict-free Replicated Data Types, <https://perso.lip6.fr/Marc.Shapiro/papers/2018/CRDTs-Springer2018-authorversion.pdf>
