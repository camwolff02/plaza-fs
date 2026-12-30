# Research

Findings from the research phase (epic `pf-vru5`), one cited concept per topic.

* [Research plan](plan.md) - the method, the topics, and the question each concept must
  answer.
* [Sync architectures](sync-architectures.md) - replicated metadata, common-state
  reconciliation, and delta transfer compared across Syncthing, Unison, and rsync.
* [Syncthing alignment and divergence](syncthing-alignment.md) - which Syncthing features
  Plaza adopts, which it rules out, and which it lacks without a decision.
* [Conflict resolution](conflict-resolution.md) - causal detection and loss-avoiding
  reconciliation compared across Syncthing, Git, and CRDTs.
* [Content-addressed storage](content-addressed-storage.md) - immutable blocks, manifests,
  and chunking trade-offs for deduplication and integrity.
* [Crypto and key management](crypto-key-management.md) - stable device identity, scoped
  encryption keys, rotation, and multi-recipient wrapping.
* [Networking and NAT traversal](networking-nat-traversal.md) - discovery, direct paths,
  candidate checks, relays, and transport selection.
* [Platform tiers](platform-tiers.md) - portable core boundaries and platform lifecycle
  constraints for desktop and mobile sync.
* [State and indexing](state-and-indexing.md) - transactional local indexes, crash recovery,
  and rebuildable scan state.
* [Performance and delta transfer](performance-delta-transfer.md) - block reuse, rolling
  deltas, bounded compression, and sparse-file restoration.
* [Iroh Internet connectivity](iroh-internet-connectivity.md) - key-addressed QUIC, direct
  NAT traversal, relay fallback, and its infrastructure trust boundary.
* [Capability governance and future-access revocation](capability-governance-and-revocation.md)
  - scoped least-authority sharing, membership epochs, and the boundary of revocation.
* [Composable encrypted remote backup targets](composable-encrypted-remote-backup.md) -
  storage-only peers, encrypted object replicas, receipts, and retention signaling.
* [File durability posture and recovery evidence](file-durability-and-recovery.md) -
  per-file policy status, replica observations, and restore evidence.
* [Signal protocol and libsignal lessons](signal-protocol-and-libsignal.md) -
  cryptographic lifecycle and repository practices that may transfer to Plaza.
* [Verification methods for agent-maintained Rust](agent-software-verification.md) -
  Loom, Kani, Verus, Lean, TLA+, and staged adoption options.
* [Zenoh abstractions for distributed data](zenoh.md) -
  key spaces, pub/sub, queries, storage, and peer/router topologies.
* [OpenPGP Web of Trust and local trust policy](web-of-trust.md) -
  certification, delegated trust, and client-local evaluation.
* [Decentralized transport comparison](decentralized-transport-comparison.md) - Iroh and
  libp2p against Plaza's direct-first, relay-fallback transport contract.
* [A decentralized programmable data layer](decentralized-programmable-data-layer.md) -
  agent workspaces, typed realtime documents, and rebuildable application projections.
* [File-first data, local trust, agent context, and streams](file-first-trust-agent-search-and-streams.md)
  - boundaries between Plaza's durable core and optional publishing, trust, agent, discovery,
  and stream extensions.
* [Plaza shells, native files, observability, and file-first apps](ui-platform-observability-and-file-first-apps.md)
  - Tauri shell selection, native-filesystem limits, private diagnostics, and app projections.
