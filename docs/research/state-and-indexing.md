---
type: Research Finding
title: "State and indexing: transactional local cache with rebuild paths"
description: "Evidence for separating rebuildable local indexes from durable content and version records, with crash-safe transactional updates."
tags: [research, state, indexing, recovery, sqlite]
status: stable
generated: { by: codex/gpt-5, at: "2026-12-14T00:00:00Z" }
stale_after: "2027-06-14T00:00:00Z"
sources:
  - id: syncthing-syncing
    resource: https://docs.syncthing.net/users/syncing.html
    title: "Understanding Synchronization"
  - id: sqlite-wal
    resource: https://www.sqlite.org/wal.html
    title: "SQLite Write-Ahead Logging"
  - id: sqlite-atomic
    resource: https://sqlite.org/atomiccommit.html
    title: "Atomic Commit In SQLite"
---

# Summary

Syncthing stores index information in a local index database and recalculates the global and
local file versions when it receives new remote index data.[^syncthing-syncing]
SQLite's transactional commit model presents a transaction as all-or-nothing across crashes or
power failures.[^sqlite-atomic]
SQLite WAL mode appends committed changes to a separate log, allowing readers to continue while
writes commit and requiring all database users to be on the same host.[^sqlite-wal]

# Details

Syncthing detects local changes through filesystem watchers and regular full scans, and advises
retaining regular scans because watchers can miss changes.[^syncthing-syncing]
It recalculates the desired global file version from received index data and compares it with
the local version before requesting needed blocks.[^syncthing-syncing]

SQLite's default rollback-journal mode restores original database content after a crash or
rollback by playing the journal back into the database.[^sqlite-wal]
In WAL mode, committed changes are appended to a separate log before later checkpointing them
into the database file.[^sqlite-wal]
WAL mode allows concurrent readers and a writer but does not work across a network filesystem
because participating processes require shared memory.[^sqlite-wal]

# Implications for Plaza FS

Analysis: Adapt a local transactional index for paths, manifests, observed filesystem state,
peer knowledge, and transfer progress, but make it reconstructible from durable local manifests,
content blocks, and a full filesystem scan. Commit the index update that advances visible sync
state atomically. Treat watcher events as accelerators, not evidence of completeness. Keep the
index local to a device and never place it on a shared network filesystem. Database-engine and
schema selection remain design decisions; this finding establishes recovery requirements, not
SQLite adoption.

# Verdict

Verdict: **adapt** transactional, local-only indexes with explicit rebuild and rescan paths;
**inspire** from WAL-based crash recovery; **defer** database selection and index schema.

# See also

* [Sync architectures](sync-architectures.md) - remote index exchange and block acquisition.

[^syncthing-syncing]: Understanding Synchronization, <https://docs.syncthing.net/users/syncing.html>
[^sqlite-wal]: SQLite Write-Ahead Logging, <https://www.sqlite.org/wal.html>
[^sqlite-atomic]: Atomic Commit In SQLite, <https://sqlite.org/atomiccommit.html>
