---
type: Research Finding
title: "Sync architectures: replicated metadata and block transfer"
description: "A comparison of Syncthing, Unison, and rsync that separates replication metadata, reconciliation, and delta transfer for later design work."
tags: [research, sync, replication, syncthing, unison, rsync]
status: stable
generated: { by: codex/gpt-5, at: "2026-12-14T00:00:00Z" }
stale_after: "2027-06-14T00:00:00Z"
sources:
  - id: syncthing-bep
    resource: https://docs.syncthing.net/specs/bep-v1.html
    title: "Block Exchange Protocol v1"
  - id: syncthing-syncing
    resource: https://docs.syncthing.net/users/syncing.html
    title: "Understanding Synchronization"
  - id: syncthing-local-discovery
    resource: https://docs.syncthing.net/specs/localdisco-v4.html
    title: "Local Discovery Protocol v4"
  - id: syncthing-global-discovery
    resource: https://docs.syncthing.net/specs/globaldisco-v3.html
    title: "Global Discovery v3"
  - id: unison-manual
    resource: https://github.com/bcpierce00/unison/blob/master/doc/unison-manual.tex
    title: "Unison user manual"
  - id: rsync-report
    resource: https://rsync.samba.org/tech_report/
    title: "The rsync algorithm"
---

# Summary

Syncthing exchanges each device's local model, whose file metadata includes block hashes,
then converges folders by requesting missing or outdated blocks from peers.[^syncthing-bep]
Unison instead compares each replica with the state recorded at its last successful
synchronization and asks the user to select actions for conflicting updates.[^unison-manual]
rsync computes a delta between one source and one destination so only unmatched file regions
are sent across a low-bandwidth, high-latency link.[^rsync-report]

# Details

Syncthing's BEP defines the global model as the union of local models with the highest change
version selected for each file, and devices attempt to synchronize to that model.[^syncthing-bep]
On connection, a full Index replaces prior remote index data and later Index Update messages
amend it; delta indexes retain prior data and send only items after a known sequence number.[^syncthing-bep]
Its DownloadProgress messages notify peers of partial-file availability every five seconds by
default when progress or state changed.[^syncthing-bep]
Its files have fixed-size blocks per file, except for a possible shorter final block, with a
per-block hash in the file description.[^syncthing-bep]
When a desired block differs, Syncthing can copy an identical local block or request it from a
cluster peer.[^syncthing-syncing]
For local discovery, devices periodically broadcast UDP announcements and retain a table of
announcements they have seen.[^syncthing-local-discovery]
For global discovery, a device announces its connection addresses to a discovery server by
HTTPS POST at startup.[^syncthing-global-discovery]

Unison records the content of every path when replicas were last successfully synchronized and
defines an update as a difference from that recorded state.[^unison-manual]
It identifies a conflict when both replicas changed a path or descendant and their current
contents differ.[^unison-manual]
Unison transfers selected updates to a temporary file, atomically moves the result into place,
and updates its archives only after the selected actions complete.[^unison-manual]

The rsync algorithm has the receiver split its basis file into fixed-size blocks and send weak
and strong checksums to the sender.[^rsync-report]
The sender searches its source at every offset for matching blocks and sends unmatched data,
allowing reconstruction without both complete files being colocated.[^rsync-report]
The report describes an approach optimized for similar files over a low-bandwidth,
high-latency bidirectional link.[^rsync-report]

# Implications for Plaza FS

Analysis: Adopt the separation of a replicated file metadata model from block acquisition,
inspired by Syncthing. Adapt the principle that conflict detection compares a current state to
a remembered common state, as demonstrated by Unison, but defer the particular conflict policy
to `pf-f0td`. Inspire, rather than adopt, rsync-style rolling deltas: it is a per-transfer
optimization and does not supply multi-peer replication or conflict semantics. The later
replication design should make the metadata model, conflict model, and transfer encoding
independently replaceable.

# Verdict

Verdict: **adapt** Syncthing's metadata-and-block architecture, **inspire** from Unison's
explicit common-state reconciliation, and **inspire** from rsync's delta transfer. This avoids
treating a transport optimization as the source of truth for a multi-peer filesystem.

# See also

* [Research plan](plan.md) - maps this finding to the replication-model decision.

[^syncthing-bep]: Block Exchange Protocol v1, <https://docs.syncthing.net/specs/bep-v1.html>
[^syncthing-syncing]: Understanding Synchronization, <https://docs.syncthing.net/users/syncing.html>
[^syncthing-local-discovery]: Local Discovery Protocol v4, <https://docs.syncthing.net/specs/localdisco-v4.html>
[^syncthing-global-discovery]: Global Discovery v3, <https://docs.syncthing.net/specs/globaldisco-v3.html>
[^unison-manual]: Unison user manual, <https://github.com/bcpierce00/unison/blob/master/doc/unison-manual.tex>
[^rsync-report]: The rsync algorithm, <https://rsync.samba.org/tech_report/>
