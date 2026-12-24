<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Folder synchronization (SYN)

## REQ-SYN-001: Folders converge between devices
- Statement: When every device sharing a send-receive folder is connected and idle, each device's folder holds the same set of names with the same content, kind and mode.
- Source: Project owner, initial MVP brief, 2026-12-22 ("a reasonable set of the useful features from Syncthing").
- Durability: accepted
- Verify: test
- Status: implemented

## REQ-SYN-002: Content is verified block by block
- Statement: A device writes received content into a folder only after every block matches the BLAKE3 hash in the sender's index entry.
- Source: Syncthing BEP v1 block model; design choice of hash, 2026-12-22.
- Durability: fluid
- Verify: test
- Status: implemented

## REQ-SYN-003: Index exchange is incremental
- Statement: After a reconnect, a device sends only index entries with a sequence number greater than the last one the peer acknowledged for the same index id.
- Source: Syncthing delta index exchange (index_id, max_sequence).
- Durability: fluid
- Verify: test
- Status: implemented

## REQ-SYN-004: Deletions propagate
- Statement: Deleting a file on one device deletes it on the other devices, recorded as a tombstone entry that is kept and replicated.
- Source: Project owner, initial MVP brief, 2026-12-22 (Syncthing feature parity); prototype gap noted in ADR-0007.
- Durability: accepted
- Verify: test
- Status: implemented

## REQ-SYN-005: Concurrent edits never lose data
- Statement: When two devices change the same file concurrently in an open folder, every device keeps the winning version at the path and the other as a conflict copy, chosen by the same rule on every device.
- Source: docs/research/conflict-resolution.md; Syncthing conflict handling.
- Durability: fluid
- Verify: proof, test
- Status: implemented

## REQ-SYN-006: Ignore patterns
- Statement: Paths matching a pattern in the folder's .plazaignore file are neither announced nor changed by sync.
- Source: Syncthing .stignore.
- Durability: fluid
- Verify: test
- Status: implemented

## REQ-SYN-007: Folder kinds
- Statement: A send-only folder never applies remote changes, a receive-only folder never announces local changes as newer, and an on-demand folder syncs metadata without file content.
- Source: Syncthing folder types; on-demand added for remote access (REQ-RMT-001).
- Durability: fluid
- Verify: test
- Status: implemented

## REQ-SYN-008: Replaced files are versioned
- Statement: When a remote change replaces or deletes a local file, the previous content is kept under .plaza/versions/ up to the configured number of versions per path.
- Source: Syncthing file versioning (simple strategy).
- Durability: fluid
- Verify: test
- Status: implemented

## REQ-SYN-009: Single-writer leases
- Statement: In a leased folder, a file has at most one holder device at each lease epoch, only the holder's changes are accepted as new versions, and a non-holder's local edit is kept as a conflict copy.
- Source: Project owner, initial MVP brief, 2026-12-22, follow-up message 2026-12-22 ("rust-style ownership semantics to control which device can modify a file vs who can read it").
- Durability: accepted
- Verify: proof, test
- Status: implemented

## REQ-SYN-010: Changes are picked up promptly
- Statement: A local change is announced to connected peers within 10 seconds without a manual rescan.
- Source: Syncthing filesystem watcher; prototype was manual-only.
- Durability: fluid
- Verify: test
- Status: implemented

## REQ-SYN-011: Paths are safe
- Statement: A device rejects index entries whose name is not a normalized folder path and never writes outside the folder root or through a symlinked parent.
- Source: prototype folder_sync.rs safety checks; Syncthing name validation.
- Durability: fluid
- Verify: proof, test
- Status: implemented
