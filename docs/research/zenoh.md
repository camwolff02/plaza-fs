---
type: Research Finding
title: "Zenoh abstractions for distributed data"
description: "How Zenoh unifies key-addressed pub/sub, queries, storage, and peer/router graphs, and what Plaza can learn from it."
tags: [research, zenoh, transport, data-layer]
status: draft
generated: { by: codex/gpt-6, at: "2026-12-22T01:45:34Z" }
stale_after: "2027-06-22T01:45:34Z"
sources:
  - id: zenoh-abstractions
    resource: https://zenoh.io/docs/manual/abstractions/
    title: "Abstractions"
  - id: zenoh-architecture
    resource: https://spec.zenoh.io/spec/1.0.0/architecture/index.html
    title: "Zenoh Protocol Specification v1.0.0: Architecture"
  - id: zenoh-deployment
    resource: https://zenoh.io/docs/getting-started/deployment/
    title: "Deployment"
  - id: plaza-data-layer
    resource: decentralized-programmable-data-layer.md
    title: "A decentralized programmable data layer"
---

# Summary

Zenoh defines hierarchical keys and key expressions, then combines publishers, subscribers, queryables, and storage into a distributed data service.[^zenoh-abstractions]
Its specification models a network graph with peer, router, and client roles and separates data and query planes from sessions and transports.[^zenoh-architecture]

# Details

Zenoh storage subscribes to matching publications and answers queries with stored latest values, while the actual storage backend can be supplied through volume implementations.[^zenoh-abstractions]
Zenoh peer mode can use multicast and gossip scouting, while routed deployments can use router mesh or hierarchical topologies.[^zenoh-deployment][^zenoh-architecture]
Analysis: This is similar to Plaza's interest in a graph of devices and a consistent abstraction for durable and transient data, but Zenoh's key/value/query model does not by itself specify Plaza's encrypted file manifests, scoped capabilities, version history, or conflict policy.

# Implications for Plaza FS

Analysis: Study Zenoh as an adapter and vocabulary reference. Its key expressions could inform subscription filters for file paths, object classes, or event streams; its queryable/storage distinction could clarify local projections versus durable authority. Keep authorization bound to Plaza capabilities and avoid equating key visibility with permission.

Analysis: A useful next step is a mapping table from Plaza concepts (immutable object, manifest, replica receipt, watch/event, query projection) to Zenoh key/value, pub/sub, query, and storage operations, followed by a small interoperability spike only if the transport direction needs it. Existing Iroh transport remains a separate decision.

# See also

* [A decentralized programmable data layer](decentralized-programmable-data-layer.md) - Plaza's core versus projection boundary.
* [Decentralized transport comparison](decentralized-transport-comparison.md) - current transport comparison.

[^zenoh-abstractions]: "Abstractions", <https://zenoh.io/docs/manual/abstractions/>
[^zenoh-architecture]: "Zenoh Protocol Specification v1.0.0: Architecture", <https://spec.zenoh.io/spec/1.0.0/architecture/index.html>
[^zenoh-deployment]: "Deployment", <https://zenoh.io/docs/getting-started/deployment/>
[^plaza-data-layer]: "A decentralized programmable data layer", <decentralized-programmable-data-layer.md>
