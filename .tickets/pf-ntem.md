---
id: pf-ntem
status: closed
deps: [pf-vu6q, pf-5ulf]
links: []
created: 2026-12-16T07:59:47Z
type: feature
priority: 1
assignee: cam
tags: [cli, frontend, linux, prototype]
---
# Provide a usable Plaza command-line interface

Provide a local CLI over the daemon or persisted core for repository initialization, file import or commit, share grant, sync status, backup, and restore workflows.

## Acceptance Criteria

A documented CLI walkthrough creates two repositories or peers, synchronizes a file, performs a scoped share, creates a backup, and restores it through integration tests.


## Notes

**2026-12-17T00:20:32Z**

Added a local persisted prototype CLI. Peer synchronization, file-byte import, and restore remain required for ticket completion.

**2026-12-17T01:53:58Z**

Partial MVP delivered in commit 15e39da: documented init/identity/peer-add/serve/sync/status CLI transfers folder bytes over Iroh and preserves conflicts. Ticket remains open for scoped sharing, backup, and restore acceptance workflows.

**2026-12-22T23:44:40Z**

superseded by the MVP refactor (ADR-0010)
