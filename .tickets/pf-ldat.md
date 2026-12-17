---
id: pf-ldat
status: closed
deps: []
links: []
created: 2026-12-17T01:43:21Z
type: bug
priority: 1
assignee: cam
tags: [security, filesystem, transport]
---
# Reject unnormalized relative paths received from peers

Peer JSON can deserialize RelativePath without constructor validation; enforce normalized safe paths at every filesystem boundary before MVP sync integration.

## Acceptance Criteria

Network-supplied paths cannot escape the configured root; regression tests cover traversal and absolute-path payloads.


## Notes

**2026-12-17T01:53:58Z**

Fixed in commit 15e39da: received paths are revalidated at the filesystem boundary and regression coverage rejects serialized traversal and absolute paths.
