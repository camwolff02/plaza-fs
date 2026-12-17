---
id: pf-13qc
status: closed
deps: []
links: []
created: 2026-12-17T00:18:22Z
type: bug
priority: 1
assignee: cam
tags: [persistence, serialization, scopes]
---
# Fix persistence of file-scoped key epochs

RepositoryStore JSON serialization fails when key epochs include a file scope because Scope is a map key rather than a JSON string key.

## Acceptance Criteria

Saving and reloading repositories with file-scoped grants succeeds, and a regression test covers the encoded epoch map.


## Notes

**2026-12-17T00:20:32Z**

Stored key epochs as a JSON array rather than a map, with a file-scope persistence regression test.
