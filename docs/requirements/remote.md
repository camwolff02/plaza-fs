<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Remote file access (RMT)

## REQ-RMT-001: Open files without a full copy
- Statement: A device with an on-demand folder can list the folder and read any file in it, fetching only the blocks of the files it opens.
- Source: Project owner, initial MVP brief, 2026-12-22 ("remote file access like NFS or Samba/SMB").
- Durability: accepted
- Verify: test
- Status: implemented

## REQ-RMT-002: Mount with standard clients
- Statement: The node serves each folder over WebDAV on the loopback interface, so a standard WebDAV client can list, read and write files.
- Source: design choice for cross-platform mounting without kernel drivers, 2026-12-22.
- Durability: fluid
- Verify: test
- Status: implemented

## REQ-RMT-003: Remote writes sync
- Statement: A file written through the gateway or the API is announced and synced like a local change.
- Source: Project owner, initial MVP brief, 2026-12-22 (remote access).
- Durability: fluid
- Verify: test
- Status: implemented
