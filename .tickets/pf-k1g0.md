---
id: pf-k1g0
status: open
deps: []
links: []
created: 2026-12-16T04:58:44Z
type: feature
priority: 1
assignee: cam
parent: pf-pnb0
tags: [core, sharing, backup, revocation]
---
# Replace core roles with scoped capability grants and replica targets

Replace the in-memory owner/viewer model with file-or-collection scoped read, write, manage, and store grants, key epochs, revocation transitions, and replica receipts.

## Acceptance Criteria

Core tests prove individual-file isolation, plural management policy, post-revocation future-write denial, storage-only peer isolation, and receipt freshness evaluation.

