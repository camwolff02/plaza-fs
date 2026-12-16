---
type: Research Finding
title: "A decentralized programmable data layer"
description: "Trade study for agent-scale workspaces, realtime document types, and rebuildable application projections above Plaza's core."
tags: [research, agents, realtime, crdt, database, projections]
status: stable
generated: { by: codex/gpt-5, at: "2026-12-15T00:00:00Z" }
stale_after: "2027-06-15T00:00:00Z"
sources:
  - id: scion
    resource: https://www.anthropic.com/research/redesigning-source-control
    title: "Redesigning source control at Anthropic"
  - id: harness
    resource: https://www.anthropic.com/research/effective-harnesses-for-long-running-agents
    title: "Effective harnesses for long-running agents"
  - id: syncthing
    resource: https://docs.syncthing.net/users/syncing
    title: "Syncthing: Understanding Synchronization"
  - id: sharedb
    resource: https://share.github.io/sharedb/api/backend
    title: "ShareDB Backend API"
  - id: automerge
    resource: https://automerge.org/docs/reference/concepts/
    title: "Automerge concepts"
  - id: couchdb
    resource: https://docs.couchdb.org/en/stable/replication/conflicts.html
    title: "Apache CouchDB replication conflicts"
  - id: materialize
    resource: https://materialize.com/docs/fundamentals/concepts/views/
    title: "Materialize views"
  - id: kafka
    resource: https://kafka.apache.org/42/design/design/
    title: "Apache Kafka design"
  - id: qdrant
    resource: https://qdrant.tech/documentation/indexing/
    title: "Qdrant indexing"
---

# Summary

Anthropic's Scion is an internal server-centric system that uses content-addressed blobs,
changesets, derived data, bounded caches, and sparse materialization for an always-online
agent workload.[^scion]
Its harness guidance recommends structured state, small verified increments, and explicit
handoffs across agent sessions.[^harness]
Syncthing preserves conflicting opaque-file edits as conflict copies, ShareDB connects OT
clients through a server backend, and Automerge separates per-document CRDT sync from storage
and network adapters.[^syncthing][^sharedb][^automerge]
CouchDB retains revision conflicts for applications, while Materialize, Kafka, and Qdrant each
illustrate derived views, append logs, or collection-specific indexes.[^couchdb][^materialize][^kafka][^qdrant]

# Implications for Plaza FS

Analysis: Core primitives remain encrypted immutable objects and manifests, signed scoped
capabilities and epoch history, conflict heads, replica receipts, and change notifications.
Scion's centralized authority is explicitly not adopted.

Analysis: Add a typed-object envelope above files: `opaque_file` retains current conflict
behavior; `leader_document` lets an application elected leader sequence OT operations; and
`crdt_document` stores and transports opaque signed CRDT operations and snapshots. Plaza
authorizes and replicates these objects without owning application merge semantics.

Analysis: An application-data adapter declares its operation and snapshot codec, deterministic
materializer, query or index schema, migration and compaction policy, and capability mapping.
Search, social feeds, agent task records, streams, full-text, and vector indexes are optional,
local, rebuildable projections, never authoritative Plaza metadata. Automerge is the first
Rust CRDT adapter candidate. Agent workspaces are ordinary signed task, proposal, verification,
and handoff documents rather than privileged core objects.

# Verdict

Verdict: **adapt** immutable changesets, derived projections, sparse materialization, and
structured handoffs; **adapt** a typed-object envelope; **evaluate** an Automerge adapter;
**ignore** embedding a centralized database, vector engine, or Scion-like central authority in
the core.

[^scion]: Redesigning source control at Anthropic, <https://www.anthropic.com/research/redesigning-source-control>
[^harness]: Effective harnesses for long-running agents, <https://www.anthropic.com/research/effective-harnesses-for-long-running-agents>
[^syncthing]: Syncthing: Understanding Synchronization, <https://docs.syncthing.net/users/syncing>
[^sharedb]: ShareDB Backend API, <https://share.github.io/sharedb/api/backend>
[^automerge]: Automerge concepts, <https://automerge.org/docs/reference/concepts/>
[^couchdb]: Apache CouchDB replication conflicts, <https://docs.couchdb.org/en/stable/replication/conflicts.html>
[^materialize]: Materialize views, <https://materialize.com/docs/fundamentals/concepts/views/>
[^kafka]: Apache Kafka design, <https://kafka.apache.org/42/design/design/>
[^qdrant]: Qdrant indexing, <https://qdrant.tech/documentation/indexing/>
