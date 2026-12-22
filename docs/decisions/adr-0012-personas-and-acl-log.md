<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# ADR-0012: Personas and the ACL log

Status: accepted. Date: 2026-12-22. Decided by: agent (design).

## Context

Sharing needs identities that outlive one device, revocation that all peers agree on, and roles people already know. Peers share no server, so agreement must come from the data.

## Decision

- A device key is also the transport key. A persona key certifies the devices of one person.
- A folder id is the hash of its genesis op.
- Access changes are append-only signed ops. Each peer folds them with one deterministic function: revokes first, ties broken by op id. The fold uses no clock.
- An invitation is an invite key plus a Claim op that the invitee signs.
- Roles are viewer, editor, manager and owner, as in Google Docs. A grant may carry a path prefix.

## Consequences

- Every peer reaches the same access state from the same set of ops, in any order.
- A revoked key cannot be restored by replaying old ops.
- The fold is pure and lives in `plaza-core`, where it is proved (ADR-0014).
- The spec is `spec/identity-v1.md`.

Serves: REQ-SHR-001..008, REQ-SEC-001
