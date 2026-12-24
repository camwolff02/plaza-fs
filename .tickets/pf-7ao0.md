---
id: pf-7ao0
status: closed
deps: []
links: []
created: 2026-12-22T01:45:06Z
type: backup
priority: 2
assignee: cam
---
# Research file-level data durability and restore status


## Notes

**2026-12-22T01:45:28Z**

Track per-file durability posture from configured policy and current replica evidence, including online/offline state, freshness, and restore validation. Assess 3-2-1-1-0 as a heuristic, not protocol truth.

**2026-12-22T01:47:59Z**

Draft concept added: docs/research/file-durability-and-recovery.md. Research gate passed OKF; full scripts/check has two Iroh socket-bind test failures in this environment.

**2026-12-22T23:44:39Z**

superseded by the MVP refactor (ADR-0010)
