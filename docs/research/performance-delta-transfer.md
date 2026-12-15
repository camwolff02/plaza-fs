---
type: Research Finding
title: "Performance and delta transfer: layer optimizations over correct blocks"
description: "Evidence for block reuse as the baseline, rolling deltas for similar files, bounded compression, and explicit sparse-file support."
tags: [research, performance, delta, compression, sparse-files]
status: stable
generated: { by: codex/gpt-5, at: "2026-12-14T00:00:00Z" }
stale_after: "2027-06-14T00:00:00Z"
sources:
  - id: rsync-report
    resource: https://rsync.samba.org/tech_report/
    title: "The rsync algorithm"
  - id: rsync-manpage
    resource: https://rsync.samba.org/ftp/rsync/rsync.1
    title: "rsync(1) manpage"
  - id: syncthing-syncing
    resource: https://docs.syncthing.net/users/syncing.html
    title: "Understanding Synchronization"
  - id: zstd
    resource: https://www.rfc-editor.org/rfc/rfc8878.html
    title: "RFC 8878: Zstandard Compression"
---

# Summary

Syncthing can reuse matching blocks locally or request only differing blocks from peers.[^syncthing-syncing]
Rsync's rolling-checksum algorithm finds regions of a source file matching a receiver's basis
file and transfers only unmatched regions.[^rsync-report]
Zstandard is a lossless streaming compression format whose larger windows can improve ratio at
the cost of greater decoder memory.[^zstd]

# Details

Rsync has the receiver split its basis file into blocks and send weak and strong checksums to
the sender, which searches for matching blocks at any source offset.[^rsync-report]
This makes it effective for similar files over a low-bandwidth, high-latency link, while still
working when files are substantially different.[^rsync-report]
Syncthing compares desired and current block lists and can source a differing block from another
local file before requesting it from a peer.[^syncthing-syncing]

Rsync's sparse option turns null sequences into sparse blocks only when the operating system and
filesystem support creating holes.[^rsync-manpage]
The Zstandard format is suitable for streaming compression with bounded intermediate storage,
but its window size sets a lower bound on decoder memory and larger windows tend to improve
compression ratio while increasing memory usage.[^zstd]

# Implications for Plaza FS

Analysis: Adapt verified fixed-size block reuse as the baseline transfer path because it aligns
with the content-addressed storage model. Treat rolling-delta calculation as an optional
per-transfer optimization, activated only when its CPU, disk reads, and protocol complexity are
worth the expected bandwidth savings. Negotiate compression per transfer and enforce platform-
appropriate decoder-memory limits. Preserve sparse-file extent information in manifests and
test restoration on each supported filesystem rather than representing holes as ordinary zero
bytes by default. Benchmarking must define representative file types, link conditions, and CPU
budgets before a delta or compression policy is selected.

# Verdict

Verdict: **adapt** block reuse and explicit sparse extents; **inspire** from rsync rolling
deltas and bounded streaming compression; **defer** adaptive thresholds and codec selection to
measured design prototypes.

# See also

* [Content-addressed storage](content-addressed-storage.md) - block and manifest identities.
* [Platform tiers](platform-tiers.md) - platform-dependent filesystem and memory limits.

[^rsync-report]: The rsync algorithm, <https://rsync.samba.org/tech_report/>
[^rsync-manpage]: rsync(1) manpage, <https://rsync.samba.org/ftp/rsync/rsync.1>
[^syncthing-syncing]: Understanding Synchronization, <https://docs.syncthing.net/users/syncing.html>
[^zstd]: RFC 8878: Zstandard Compression, <https://www.rfc-editor.org/rfc/rfc8878.html>
