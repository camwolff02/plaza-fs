<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Identity, sharing and permissions (SHR, SEC)

## REQ-SEC-001: Peers are authenticated by device key
- Statement: Every session is bound to the remote device's Ed25519 key through the transport handshake, and every authorization decision uses that key or the persona that certified it.
- Source: docs/research/crypto-key-management.md; ADR-0005.
- Durability: fluid
- Verify: test
- Status: implemented

## REQ-SEC-002: Signed documents use domain separation
- Statement: Every signature covers a context string that names the document type and version, followed by the exact signed bytes.
- Source: design choice, 2026-12-22 (fixes re-serialization signing in the prototype update channel).
- Durability: fluid
- Verify: test
- Status: implemented

## REQ-SHR-001: Share with a person at a role
- Statement: A manager can grant a persona viewer, editor or manager access to a folder, and every device that persona certifies gets that access.
- Source: Project owner, initial MVP brief, 2026-12-22 ("permission-based sharing like Google Drive").
- Durability: accepted
- Verify: test
- Status: implemented

## REQ-SHR-002: Share a subtree or one file
- Statement: A grant may be limited to a path prefix, and the grantee is sent, and may change, only entries under that prefix.
- Source: Project owner, initial MVP brief, 2026-12-22 (document sharing); ADR-0006 file-or-collection scope.
- Durability: accepted
- Verify: test
- Status: implemented

## REQ-SHR-003: No privilege escalation
- Statement: An access-list operation takes effect only if its author holds at least manager over the scope and the granted role is no higher than the author's, and no operation grants owner.
- Source: ADR-0006; design choice.
- Durability: fluid
- Verify: proof, test
- Status: implemented

## REQ-SHR-004: Members agree on access
- Statement: Two members holding the same set of access-list operations compute the same role for every persona and path.
- Source: design choice (deterministic fold), 2026-12-22.
- Durability: fluid
- Verify: test
- Status: implemented

## REQ-SHR-005: Access is enforced on both sides
- Statement: A device sends index entries and blocks only under paths the peer's persona can read, and accepts index entries only under paths the peer's persona can write.
- Source: ADR-0006; docs/research/capability-governance-and-revocation.md.
- Durability: fluid
- Verify: test
- Status: implemented

## REQ-SHR-006: Revocation stops future access
- Statement: After a revoke is applied, the revoked persona's devices receive no further index entries or blocks for the revoked scope, and the documentation states that copies already received remain with them.
- Source: docs/research/capability-governance-and-revocation.md.
- Durability: fluid
- Verify: test, inspection
- Status: implemented

## REQ-SHR-007: Invitations work offline and without accounts
- Statement: An invitation is one copyable string that lets a new persona join with the granted role by contacting the inviter's device, with no account, server or domain.
- Source: ADR-0009 zero-admin onboarding.
- Durability: accepted
- Verify: test
- Status: implemented

## REQ-SHR-008: Link a new device to a persona
- Statement: A user can link a new device to an existing persona with a link code, after which the new device has the persona's access.
- Source: ADR-0009; Signal linked devices.
- Durability: fluid
- Verify: test
- Status: implemented
