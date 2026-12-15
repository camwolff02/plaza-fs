---
type: Research Finding
title: "Crypto and key management: stable identity, scoped file keys"
description: "What Signal's session protocols and age's recipient-encrypted file format imply for identity, scoped keys, rotation, and recovery research."
tags: [research, cryptography, keys, encryption, identity]
status: stable
generated: { by: codex/gpt-5, at: "2026-12-14T00:00:00Z" }
stale_after: "2027-06-14T00:00:00Z"
sources:
  - id: signal-x3dh
    resource: https://signal.org/docs/specifications/x3dh/
    title: "The X3DH Key Agreement Protocol"
  - id: signal-ratchet
    resource: https://signal.org/docs/specifications/doubleratchet/
    title: "The Double Ratchet Algorithm"
  - id: age-spec
    resource: https://c2sp.org/age%40main
    title: "age file encryption format"
---

# Summary

Signal X3DH separates long-term identity keys from signed, one-time, and ephemeral keys used
to establish a shared secret.[^signal-x3dh]
The Double Ratchet derives new keys during message exchange and is designed to limit the effect
of a temporary compromise of current chain keys.[^signal-ratchet]
The age format encrypts a file key for one or more recipients, then authenticates the recipient
header and encrypts the payload as a stream.[^age-spec]

# Details

X3DH requires both parties to have long-term identity public keys, while the receiving party
periodically changes its signed prekey and consumes one-time prekeys per protocol run.[^signal-x3dh]
It states that comparing identity keys through an authenticated channel is needed for a
cryptographic guarantee of peer identity.[^signal-x3dh]
The protocol deletes used one-time prekey private material and eventually deletes old signed
prekey private material for forward secrecy.[^signal-x3dh]

The Double Ratchet derives a distinct message key for each sending or receiving ratchet step and
mixes new Diffie-Hellman outputs into later chain keys.[^signal-ratchet]
It explicitly handles lost and out-of-order messages by retaining skipped message keys.[^signal-ratchet]

The age format has a version line, one or more recipient stanzas, a header MAC, and seekable
streaming encryption.[^age-spec]
Multiple recipient stanzas provide independent ways to unwrap the same file key.[^age-spec]

# Implications for Plaza FS

Analysis: Adapt the separation of long-lived device identity from replaceable encryption keys.
For durable folder data, use a random folder or file key wrapped independently for each
authorized device, rather than using a transport-session ratchet as storage encryption. Make
key-version metadata explicit so new writes can use replacement keys while older versions remain
readable until a deliberate re-encryption and retirement procedure completes. Treat recovery,
revocation, metadata privacy, and encrypted-content addressing as unresolved requirements for
the later security design; this research does not establish a complete threat model.

# Verdict

Verdict: **adapt** stable identities plus scoped, replaceable keys and multi-recipient key
wrapping; **inspire** from ratcheting for live transport sessions; **defer** key recovery,
revocation guarantees, and primitive selection to a security ADR after threat-model research.

# See also

* [Content-addressed storage](content-addressed-storage.md) - the encrypted block and manifest
  format this topic constrains.

[^signal-x3dh]: The X3DH Key Agreement Protocol, <https://signal.org/docs/specifications/x3dh/>
[^signal-ratchet]: The Double Ratchet Algorithm, <https://signal.org/docs/specifications/doubleratchet/>
[^age-spec]: age file encryption format, <https://c2sp.org/age%40main>
