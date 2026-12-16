---
id: pf-k1g0
status: closed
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


## Notes

**2026-12-16T05:01:47Z**

Replaced repository-wide owner/viewer roles with scoped grants, epochs, storage receipts, and four acceptance tests in src/lib.rs.
