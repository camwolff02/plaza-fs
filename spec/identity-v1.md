<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Plaza Identity and Sharing, version 1

Status: draft for the 0.1 release.

This document specifies Plaza's keys and identifiers, the signed documents that bind
them, folder creation, the access-control log that decides who can read and write
what, invitations, and linking a new device to a person. Message names refer to
`spec/proto/plaza.proto`. The key words MUST, SHOULD and MAY are used as in RFC 2119.

## 1. Keys and identifiers

All keys are Ed25519 (RFC 8032). Signatures MUST be verified with the strict rules of
RFC 8032 section 5.1.7, which reject non-canonical encodings and small-order points.

| Identifier | Bytes | Text form |
| --- | --- | --- |
| `DeviceId` | the device public key | grouped base32 with check characters (1.1) |
| `PersonaId` | the persona public key | grouped base32 with check characters (1.1) |
| `FolderId` | BLAKE3-256 of the encoded `Signed(FolderGenesis)` | 52 lowercase base32 characters, no padding |
| `AclOpId` | BLAKE3-256 of the encoded `Signed(AclOp)` | 52 lowercase base32 characters, no padding |
| short id | the first 8 bytes of a `DeviceId`, big-endian `u64` | first 7 characters of the text form |

### 1.1 Grouped base32 form

This is the form Syncthing uses for device ids, with the same check-character scheme.

1. Encode the 32 bytes with base32 (RFC 4648 alphabet, uppercase, no padding),
   which gives 52 characters.
2. Split them into 4 groups of 13 characters. After each group, append one check
   character computed over that group as follows. Use the alphabet `A-Z2-7`. Walk the
   characters from left to right, with a factor that starts at 1 and then alternates
   between 2 and 1. For each character, let `a` be its alphabet index times the
   factor, and add `a / 32 + a % 32` to a running sum. The check character is the one
   at index `(32 - sum % 32) % 32`.
3. The 56 characters are shown as 8 groups of 7, joined by `-`.

A parser MUST remove `-` and spaces and convert the text to uppercase. It SHOULD then
map `0` to `O`, `1` to `I` and `8` to `B`. It MUST verify all four check characters.
Test vectors are in `spec/vectors/ids.json`.

## 2. Signatures

REQ-SEC-002.

A signed document is a `Signed { body, signer, signature }`. Here `body` is the
encoded inner message, exactly as it was signed, and `signer` is the public key. The
signature input is the following, in order:

```
context (ASCII) || 0x00 || body
```

| Context | Inner message | Signer |
| --- | --- | --- |
| `plaza/device-cert/v1` | `DeviceCertificate` | the persona |
| `plaza/persona-profile/v1` | `PersonaProfile` | the persona |
| `plaza/folder-genesis/v1` | `FolderGenesis` | the owner persona |
| `plaza/acl-op/v1` | `AclOp` | the author persona |
| `plaza/invite-claim/v1` | grant op id (32 bytes) followed by persona key (32 bytes) | the invite key |
| `plaza/lease-transfer/v1` | `LeaseTransfer` | the holder device |
| `plaza/announce/v1` | `Announcement` | the device |
| `plaza/release/v1` | `ReleaseManifest` | a release key |

A verifier MUST check the signature over the received `body` bytes. It MUST NOT
re-encode the message before verifying. It MUST also check that the key the inner
message names as signer (for example `DeviceCertificate.persona`) equals `signer`.
Test vectors are in `spec/vectors/signatures.json`.

## 3. Devices and personas

REQ-SEC-001, REQ-SHR-001.

Each installation has one device key, which is also its transport key ([pxp-v1](pxp-v1.md)
section 2). A persona certifies each of its devices with a `DeviceCertificate`. A
certificate is valid when its signature verifies under the persona, `device` is the
device key, and `expires_at` is zero or in the future. All access is granted to
personas. A device acts with the access of the persona in its certificate.

### 3.1 Linking a device

REQ-SHR-008.

1. An existing device of the persona makes a `LinkCode` holding the following and
   shows it to the user (as text or a QR code):
   - its device key;
   - its addresses;
   - a random 32-byte `link_secret`;
   - an expiry of at most 10 minutes.
   Its text form is `plaza-link:` followed by the unpadded base64url (RFC 4648 section 5)
   encoding of the `LinkCode` message.
2. The new device dials the existing device with ALPN `plaza/link/1`, opens a stream,
   and sends a `LinkRequest` holding the secret and its device key.
3. The existing device MUST check the following, and otherwise answer `ok = false`:
   - the secret matches a code it issued;
   - the code is unexpired and unused;
   - the request's `device` equals the connection's authenticated key.
4. If the checks pass, it answers with the persona seed, a fresh `DeviceCertificate`
   for the new device and the `PersonaProfile`, and then marks the code used.

The persona seed travels only inside the authenticated, encrypted link connection.
Anyone who sees a link code before it is used can take over the persona, so it MUST be
shown only on the user's screen and MUST be single use.

## 4. Folders

A folder starts as a `FolderGenesis` signed by its owner. The genesis holds the
following:

- the owner persona;
- a label;
- the creation time;
- 16 random bytes;
- the folder's write mode (open or leased, [pxp-v1](pxp-v1.md) section 8).

The `FolderId` is the hash of the encoded signed genesis, so a folder id commits to its
owner, and no one can forge another folder with the same id.

## 5. The access-control log

REQ-SHR-001 to REQ-SHR-004.

A folder's access is the result of an append-only set of signed `AclOp`s. Each op names
the following:

- the folder;
- the author's current heads as `parents`;
- its author persona;
- one of `Grant`, `Revoke` or `Claim`.

An op is **well formed** when all of these hold:

- the signature verifies under `author`;
- `folder` is the folder's id;
- a `Grant`'s role is viewer, editor or manager;
- a `Grant`'s `path_prefix` is empty or a normalized path ([pxp-v1](pxp-v1.md) 5.1);
- a `Claim`'s `invite_signature` verifies under the invite key of the grant it names.

Devices MUST discard ops that are not well formed.

### 5.1 Ordering

All members MUST order the ops of a folder the same way. Repeat the following until no
op is left:

1. An op is **ready** when every one of its parents has been ordered, or is unknown.
   An op whose parent is unknown SHOULD be held until the parent arrives.
2. Among the ready ops, take the next one by kind first and then by id: every `Revoke`
   before every `Claim`, every `Claim` before every `Grant`, and within a kind the
   lowest `AclOpId` (bytewise) first.

### 5.2 Folding

The access state starts with the owner and no grants. Apply the ordered ops one at a
time. An op that is not authorized is skipped; it stays in the log, so that all members
skip the same ops. A device MAY refuse to store or forward an op that its own fold skips
when the op arrives, so that a peer cannot use the log to spread unauthorized ops. A
device MUST bound the ops it holds while their parents are missing, and MAY drop the
oldest of them.

- **Grant** is authorized when the author's role over `path_prefix` is at least manager
  and at least the granted role, the granted role is not owner, and the subject is not
  the owner (REQ-SHR-003). It adds the grant.
- **Revoke** is authorized when the target grant is in force and one of these holds:
  - the author is the owner;
  - the author is the target's subject (leaving);
  - the author's role over the target's prefix is at least manager and at least the
    target's role.

  It removes the grant.
- **Claim** is authorized when the target is a grant to an invite key that is in force,
  and the claim's persona is the author. In one step it removes the invite grant and
  adds a grant to that persona with the same role, prefix and expiry. The invite grant
  is then no longer in force, so a second claim of it is not authorized.

During the fold, a role is the highest role among the grants in force whose subject is
the persona and whose prefix covers the path. Expiry is ignored during the fold, so
the result does not depend on any clock. The owner's role is always owner. The
reference `plaza_core::acl::apply` implements one step of this fold and is proved to
grant no role above its author's and never to grant owner (REQ-PRJ-002).

A prefix `p` **covers** path `q` when `p` is empty, or `q` equals `p`, or `q` starts with
`p` followed by `/`.

### 5.3 Access at a time

The role of a persona over a path at time `t` is computed the same way, but only from
grants with `expires_at` zero or greater than `t`. This role is what [pxp-v1](pxp-v1.md)
section 9 enforces.

Roles mean the following:

- viewer: read;
- editor: read and write;
- manager: read, write, and share or revoke up to manager;
- owner: everything, and the owner cannot be revoked.

### 5.4 Revocation

Revoking a grant stops future access under it (REQ-SHR-006). Grants that the revoked
persona made earlier, while it was a manager, stay in force. This matches what people
expect from document sharing: the people they added stay until someone removes them.
Revocation cannot recall copies that a member already received.

## 6. Invitations

REQ-SHR-007.

To invite someone without knowing their persona in advance, a manager does the
following:

1. It makes a fresh **invite key**.
2. It writes a `Grant` whose subject is that key.
3. It sends an `Invitation` holding:
   - the genesis;
   - the ACL ops that the grant depends on;
   - the grant op id;
   - the invite key's secret seed;
   - the inviter's device key and addresses;
   - display labels.

The text form is `plaza-invite:` followed by the unpadded base64url (RFC 4648 section 5)
encoding of the `Invitation`.

To accept, the recipient does the following:

1. It verifies the genesis and the ops.
2. It shows the user who is inviting them, to what, and at what role, and asks for
   consent.
3. It signs a `Claim` op with its persona and adds the invite key's signature over the
   claim input (section 2).
4. It dials the inviter's device and sends the claim in `AclSync` (or sends it to any
   member it can reach).

Once a member has folded the claim, the recipient is a member like any other.

An invitation is single use. The first claim that the fold applies uses up the invite
grant (section 5.2), and every later claim of it is skipped, whoever makes it. Revoking
the claimed grant therefore cannot be undone by claiming the same invitation again. A
manager makes a new invitation for each recipient.

Until it is claimed, an invitation is a bearer secret: anyone holding it can claim it,
until the grant expires or is revoked. Managers SHOULD give invitations an expiry and
SHOULD revoke invite grants that are no longer needed.

## 7. Security considerations

- A persona seed on a device gives that device full use of the persona. Losing a device
  means rotating to a new persona, which is not specified in version 1. Removing a
  device's certificate from service is a planned extension.
- The ACL log is protected by signatures, not by secrecy. Members can see who has which
  role.
- The ordering puts revokes before concurrent grants. So a manager who is removed while
  offline cannot win a race by granting at the same moment, unless its grant names the
  revoke's parents as well.
