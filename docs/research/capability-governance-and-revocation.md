---
type: Research Finding
title: "Capability governance and future-access revocation"
description: "How cryptographic group epochs and least-authority capabilities inform plural membership, scoped sharing, and limits of revocation."
tags: [research, governance, capabilities, revocation, sharing, cryptography]
status: stable
generated: { by: codex/gpt-5, at: "2026-12-15T00:00:00Z" }
stale_after: "2027-06-15T00:00:00Z"
sources:
  - id: mls
    resource: https://www.rfc-editor.org/rfc/rfc9420.html
    title: "RFC 9420: The Messaging Layer Security (MLS) Protocol"
  - id: tahoe-architecture
    resource: https://tahoe-lafs.readthedocs.io/en/stable/architecture.html
    title: "Tahoe-LAFS Architecture"
---

# Summary

MLS models a group as a sequence of epochs whose Commit messages apply membership changes and distribute fresh entropy only to members of the new epoch.[^mls]
Its removal flow therefore prevents the removed member from deriving later group secrets, while application policy separately decides who may propose or commit a removal.[^mls]
Tahoe-LAFS distinguishes read-only and read-write capabilities, and treats possession of a capability as the authority to retrieve or modify the referenced object.[^tahoe-architecture]

# Details

MLS defines Add, Update, and Remove proposals, and a Commit transitions the group into a new epoch.[^mls]
A removal Commit supplies new entropy to the remaining members and not to the removed member.[^mls]
MLS permits a policy layer to restrict who may remove members even though its cryptographic mechanism can process a removal proposed by any member.[^mls]
MLS also specifies reinitialization and branching as ways to form a new group, including one with a subset of the original members.[^mls]
The Tahoe-LAFS architecture describes separate read-only and read-write capabilities for mutable files and directories.[^tahoe-architecture]
It states that a capability includes the information needed to retrieve and validate its object, while its key-value layer has no human-meaningful names.[^tahoe-architecture]

# Implications for Plaza FS

Analysis: Plaza should use a small capability vocabulary rather than a global administrator or a permanent single owner. The initial vocabulary is: a scoped read capability, a scoped write capability, a membership-management capability, and a storage capability that carries no content-decryption key. A capability may target one file or a collection, and a collection may have multiple management-capability holders.

Analysis: Membership changes are signed proposals followed by a deterministic, signed epoch commit. The authorization rule for accepting a proposal is carried by the collection policy, not hard-coded into the cryptographic epoch mechanism. This permits a frontend to present a sole steward, peer consensus, delegated maintainers, or an intentionally dissolved group without changing the backend object model.

Analysis: Removing a recipient advances the target scope to a fresh content-key epoch. New manifests and blocks must use only the fresh key and only remaining authorized identities receive its wrapped form. This guarantees no future plaintext from that scope to a removed identity, assuming its device keys are not compromised. It cannot revoke plaintext, ciphertext keys, or copies acquired before the removal, so the product must state that boundary explicitly.

Analysis: Full MLS is a candidate for a future live-group-control implementation, not a dependency of the initial storage engine. Plaza needs the epoch and policy concepts now, but its durable content-key wrapping needs separate cryptographic format and threat-model work.

# Verdict

Verdict: **adapt** scoped least-authority capabilities and explicit membership epochs; **inspire** from MLS proposal, commit, branch, and reinitialization semantics; **defer** selection of an MLS library or a final storage-key construction.

# See also

* [Crypto and key management](crypto-key-management.md) - durable scoped keys and recipient wrapping.
* [Composable encrypted remote backup targets](composable-encrypted-remote-backup.md) - a storage capability without read authority.

[^mls]: RFC 9420: The Messaging Layer Security (MLS) Protocol, <https://www.rfc-editor.org/rfc/rfc9420.html>
[^tahoe-architecture]: Tahoe-LAFS Architecture, <https://tahoe-lafs.readthedocs.io/en/stable/architecture.html>
