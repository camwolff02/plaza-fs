---
id: rr-iqlb
status: open
deps: []
links: []
created: 2026-12-23T02:10:17Z
type: task
priority: 2
assignee: Cameron Wolff
parent: rr-mtaw
tags: [perf, test]
---
# Sync benchmark suite in plaza-testkit

100k x 4 KB, 10k x 100 KB, 4 GB file with a 1 MB insert, a mixed tree. Compare Plaza per-file fsync, Plaza batched fsync, Syncthing defaults and tuned, Seafile client with a local server (containers). Measure convergence time, files/s, fsync count, CPU, bytes on wire, on loopback and 50 ms RTT; time to first listing and first byte for on-demand folders. Content-defined chunking only if this shows a gain, with a new format version. Source: FUSE and Seafile research survey, 2026-12-22.

