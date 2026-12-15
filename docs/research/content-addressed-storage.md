---
type: Research Finding
title: "Content-addressed storage: immutable blocks and manifests"
description: "Evidence for immutable chunk storage and explicit manifests, while deferring the production hash choice to security research."
tags: [research, storage, content-addressing, chunking, integrity]
status: stable
generated: { by: codex/gpt-5, at: "2026-12-14T00:00:00Z" }
stale_after: "2027-06-14T00:00:00Z"
sources:
  - id: ipfs-content-addressing
    resource: https://docs.ipfs.tech/concepts/content-addressing/
    title: "Content Identifiers (CIDs)"
  - id: ipfs-merkle-dag
    resource: https://docs.ipfs.tech/concepts/merkle-dag/
    title: "Merkle Directed Acyclic Graphs (DAG)"
  - id: blake3-spec
    resource: https://raw.githubusercontent.com/BLAKE3-team/BLAKE3-specs/master/blake3.pdf
    title: "BLAKE3 specification and design rationale"
  - id: syncthing-syncing
    resource: https://docs.syncthing.net/users/syncing.html
    title: "Understanding Synchronization"
---

# Summary

Content addressing identifies an object by the hash of its content, so equal addressed DAG
nodes represent the same data structure.[^ipfs-merkle-dag]
IPFS illustrates a file model of chunked blocks plus a root that links the blocks, where
chunking, DAG layout, codec, and hash algorithm affect the resulting identifier.[^ipfs-content-addressing]
Syncthing illustrates direct block reuse: a desired block can be copied locally when another
file already has the same hash.[^syncthing-syncing]

# Details

IPFS CIDs combine a data hash with codec information, and a root block links the blocks that
make up a larger object.[^ipfs-content-addressing]
Its documentation notes that smaller chunks reduce data transferred for deltas, while larger
chunks reduce bulk-transfer block overhead.[^ipfs-content-addressing]
It also shows that identical file bytes can have different content identifiers when their
chunking, layout, codec, CID version, or hash algorithm differs.[^ipfs-content-addressing]

BLAKE3 specifies a 256-bit default hash output and a tree construction over 1024-byte input
chunks.[^blake3-spec]
The BLAKE3 design rationale describes verified streaming and incremental updates as uses of its
tree structure.[^blake3-spec]
Syncthing verifies each copied or received block against its expected SHA-256 hash before
writing it to a temporary file.[^syncthing-syncing]

# Implications for Plaza FS

Analysis: Adapt immutable, hash-addressed block storage and explicit immutable manifests that
name ordered blocks, byte lengths, file metadata, and the format version. Address bytes and
manifests separately so deduplication and verification do not depend on mutable paths. Treat
the chunking profile and hash algorithm as part of the manifest format identity; changing either
must create a new format version, not silently change identifiers. Defer choosing BLAKE3 or
SHA-256 and defining encrypted-content addressing until `pf-5j9u` assesses the cryptographic
and privacy consequences.

# Verdict

Verdict: **adapt** immutable block-plus-manifest content addressing, **inspire** from Merkle
DAG layouts, and **defer** a production hash selection to the crypto and key-management
research.

# See also

* [Sync architectures](sync-architectures.md) - block acquisition after metadata exchange.

[^ipfs-content-addressing]: Content Identifiers (CIDs), <https://docs.ipfs.tech/concepts/content-addressing/>
[^ipfs-merkle-dag]: Merkle Directed Acyclic Graphs (DAG), <https://docs.ipfs.tech/concepts/merkle-dag/>
[^blake3-spec]: BLAKE3 specification and design rationale, <https://raw.githubusercontent.com/BLAKE3-team/BLAKE3-specs/master/blake3.pdf>
[^syncthing-syncing]: Understanding Synchronization, <https://docs.syncthing.net/users/syncing.html>
