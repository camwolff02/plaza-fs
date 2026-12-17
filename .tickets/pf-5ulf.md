---
id: pf-5ulf
status: closed
deps: [pf-vu6q]
links: []
created: 2026-12-15T07:35:43Z
type: feature
priority: 1
assignee: cam
tags: [daemon, api, linux]
---
# Expose the Linux core through a local daemon API

Add a Linux daemon boundary and local authenticated API for repository, version, invitation, copy, and backup operations.

## Acceptance Criteria

A daemon integration test exercises local API operations against persisted state.


## Notes

**2026-12-17T00:20:32Z**

Added RepositoryStore-backed daemon open/save operations and persisted authorization integration coverage.
