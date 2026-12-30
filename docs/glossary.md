<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Glossary

One entry per term, with the meaning used in this repository. Specs: [spec/](../spec/README.md).

## Plaza

A peer-to-peer file system: folder sync, remote file access and sharing at a chosen role,
with no server. Code is AGPL-3.0-only, specs and docs are CC-BY-4.0.

## Device

One installation of Plaza on one machine. It has a device key, which is also its transport
key. Its id is the public key in a 56-character text form.

## Persona

A person, identified by a persona key. A persona certifies its devices, so a new laptop
gets the person's access without a new grant. Sharing names personas.

## Folder

A directory tree that devices keep in sync. Its id is the hash of its folder genesis.

## Folder genesis

The first op of a folder's ACL log. Its hash is the folder id, so no one can reuse an id.

## ACL op

One append-only, signed change to a folder's access state: grant, revoke, claim and so on.
Peers fold all ops with one deterministic function: revokes first, ties by op id, no clock.

## Role

What a persona may do: viewer, editor, manager or owner. A grant may be limited to a path
prefix.

## Invitation

A way to add a persona: an invite key plus a Claim op signed by the invitee.

## Lease

A single-writer permission for a path in a leased folder. One device holds it and may write.
Others read. Open folders have no leases and keep conflict copies.

## Epoch

A counter that changes when a folder key or lease generation changes. A message with an old
epoch is rejected.

## Global entry

The merged view of one path across all devices: the winning version, chosen by version
vectors and the conflict order.

## On-demand folder

A folder whose files are fetched when opened, not copied up front. It is mountable over
WebDAV.

## Conflict copy

The loser of a concurrent edit in an open folder, kept next to the winner. Nothing is lost.

## PXP

Plaza Exchange Protocol: sessions, indexes, blocks, conflicts and leases between peers
([pxp-v1](../spec/pxp-v1.md)).

## Control API

The loopback HTTP JSON API with a bearer token through which the CLI, the desktop app and
agents operate a node ([control-v1](../spec/control-v1.md)).

## Operator

A persona that a node's owner lists in its opt-in operator list. It may query, restart and
update that node, and run any Control API call on it, which gives it full control ([fleet-v1](../spec/fleet-v1.md)). The list is empty by default.

## Release key

An Ed25519 key that signs release manifests. It is separate from operator keys.

## Release number

An integer in a signed manifest. A node refuses a release with a number not above its own.

## Gate

`scripts/check`: the one definition of done. `--full` is what CI runs.

## Trace matrix

`docs/requirements/trace.md`: each requirement with the spec, code and tests that cite it.
Built by `scripts/trace`.

## Ticket

One unit of work in `.tickets/`, driven by `scripts/tk`. See [tickets.md](tickets.md).

## ADR

Architecture decision record. See the [decision log](decisions/index.md).
