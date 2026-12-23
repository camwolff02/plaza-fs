---
id: rr-ezhf
status: open
deps: []
links: []
created: 2026-12-23T02:10:16Z
type: feature
priority: 2
assignee: Cameron Wolff
parent: rr-mtaw
tags: [sync, perf]
---
# Batch fsync in the puller

Per-file fsync on the receiver dominates many-small-file sync time (Syncthing maintainer 500k-file test, forum.syncthing.net/t/26950). Fsync files in groups or call syncfs, commit the index once per batch, and rescan files newer than the last durable point after a restart. Keep per-file fsync as an option. Measure first. Source: FUSE and Seafile research survey, 2026-12-22.

