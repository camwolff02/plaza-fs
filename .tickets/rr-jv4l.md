---
id: rr-jv4l
status: open
deps: []
links: []
created: 2026-12-23T02:10:16Z
type: feature
priority: 2
assignee: Cameron Wolff
parent: rr-mtaw
tags: [remote, platform]
---
# Native placeholder adapters for on-demand folders

File Provider (macOS), Cloud Files API (Windows, cloud-filter crate), fuser with passthrough (Linux). Add pin and evict to the on_demand kind (pxp-v1 s11) and the Control API. Do not use the macFUSE kext or embed FUSE-T. Seafile code is GPLv2-only and cannot be used; ideas only. Source: FUSE and Seafile research survey, 2026-12-22.


## Notes

**2026-12-24T02:29:00Z**

2026-12-23: the user named virtual file support as next work after the MVP; priority raised to 2.
