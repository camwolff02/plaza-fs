---
id: pf-31wf
status: closed
deps: []
links: []
created: 2026-12-15T05:17:11Z
type: research
priority: 2
assignee: cam
parent: pf-vru5
tags: [research]
---
# Storage and content addressing

Content-addressed storage for files: chunking, dedup, hashing (BLAKE3 vs SHA-256), on-disk layout, versioning models (immutable blobs + manifest vs per-file versions).


## Notes

**2026-12-15T05:47:01Z**

Added docs/research/content-addressed-storage.md: cited IPFS, BLAKE3, and Syncthing. Verdict: adapt immutable blocks/manifests; defer production hash choice to pf-5j9u.
