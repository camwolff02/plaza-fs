<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Plaza Exchange Protocol, version 1 (PXP)

Status: draft for the 0.1 release.

PXP is how two Plaza devices keep shared folders in sync. It carries file metadata
(indexes), file content (blocks), the folder access-control log, and write-lease
handoffs. Its design follows Syncthing's Block Exchange Protocol v1: an index of
versioned file records per device, content addressed by block hash, and incremental
index exchange. It adds personas and roles ([identity-v1](identity-v1.md)), path-scoped
access, and single-writer leases.

The key words MUST, MUST NOT, REQUIRED, SHOULD, SHOULD NOT and MAY are used as in
RFC 2119. Message names refer to `spec/proto/plaza.proto` (package `plaza.v1`), which is
part of this specification.

## 1. Terms

- **Device**: one installation, identified by its Ed25519 public key (`DeviceId`).
- **Short id**: the first 8 bytes of a `DeviceId` read as a big-endian `u64`.
- **Persona**: a person's key. Devices carry a `DeviceCertificate` from their persona.
- **Folder**: a set of files that a group of personas shares, identified by `FolderId`.
- **Index**: for one folder and one device, the set of `FileInfo` records that device
  announces.
- **Global entry**: for one name, the winning record across all known indexes (section 6).
- **Normalized path**: see section 5.1.

## 2. Transport

REQ-NET-001, REQ-SEC-001.

A PXP connection MUST be a QUIC connection (RFC 9000) secured with TLS 1.3
(RFC 9001). Each side MUST authenticate with its device key as a raw public key
(RFC 7250, Ed25519), and each side MUST take the peer's `DeviceId` from the
handshake, never from a message. The ALPN identifier is `plaza/pxp/1`. Connections
for other Plaza protocols use `plaza/fleet/1` ([fleet-v1](fleet-v1.md)) and
`plaza/link/1` ([identity-v1](identity-v1.md)).

Implementations MAY reach the peer directly, by UDP hole punching, or through a relay
that forwards encrypted QUIC packets. The reference implementation uses iroh, whose
relay protocol is a conforming way to forward packets (informative). The relay never
sees plaintext.

## 3. Framing

The dialing device opens one bidirectional QUIC stream. Every message on it is a
`Frame`, written as a 4-byte big-endian unsigned length followed by that many bytes of
the encoded `Frame`. A receiver MUST close the connection when a length exceeds
33,554,432 bytes (32 MiB). A connection ends with an optional `Close` frame. After a
`Close`, a sender MUST NOT send further frames.

## 4. Session

```mermaid
sequenceDiagram
  participant D as dialer
  participant A as acceptor
  D->>A: Hello
  A->>D: Hello
  D->>A: ClusterConfig
  A->>D: ClusterConfig
  Note over D,A: AclWant / AclSync, Index, IndexUpdate,<br/>Request / Response, LeaseRequest / LeaseResponse, Ping
```

1. Each side MUST send `Hello` first. `device_certificate` MUST be an encoded
   `Signed(DeviceCertificate)` whose `device` equals the sender's authenticated key and
   which verifies under [identity-v1](identity-v1.md). A receiver MUST close the
   connection if it does not. The persona in that certificate is the peer's persona for
   every authorization decision in the session.
2. Each side then SHOULD send `ClusterConfig`, listing only folders in which the peer's
   persona currently holds a role (REQ-SHR-005). For each folder it gives the genesis,
   the sender's ACL heads, the kind, the sender's `FolderIndexState` for its own index
   and for each other index it holds, and `DeviceHint`s for other member devices it
   knows. A device that shares no folder with the peer MAY send an empty `ClusterConfig`
   and still accept `AclSync`, so that a new member can present an invitation claim.
3. Each side MAY send a new `ClusterConfig` at any time. It replaces the previous one.
4. Either side SHOULD send `Ping` when it has sent nothing for 60 seconds, and MAY close
   a connection on which it has received nothing for 180 seconds.

### 4.1 Access-control exchange

When a peer's ACL heads for a folder differ from its own, a device sends `AclWant` with
its heads. The receiver answers `AclSync` with the ops the sender may lack. A device
sends `AclSync` ops, its heads and `DeviceHint`s for a folder only to a peer whose
persona holds a role in it (REQ-SHR-005), and answers an `AclWant` from any other peer
with nothing. When such a peer lists the folder in its `ClusterConfig`, the device sends
it an `AclWant` with no heads, so that a new member can answer with its invitation
claim. Ops are
verified and folded as in [identity-v1](identity-v1.md); an op that fails
verification is dropped. A device MUST bring its ACL view up to date with the heads it
was sent before it trusts a role that depends on the missing ops.

### 4.2 Introductions

A `DeviceHint` carries a member device's certificate and its last known addresses. A
receiver MAY store and dial hinted devices whose persona holds a role in the folder.
This is how members who joined through different people find each other.

## 5. File records

### 5.1 Names

REQ-SYN-011.

`FileInfo.name` is a normalized path: UTF-8 in Unicode NFC; components separated by a
single `/`; no leading or trailing `/`; no empty, `.` or `..` component; no NUL or `\`
byte. A receiver MUST drop a record whose name is not normalized, and MUST NOT write
outside the folder root or through a symlinked parent directory.

The names `.plaza` (the folder's state directory) and `.plazaignore` at the root are
reserved. They MUST NOT be announced.

### 5.2 Fields

| Field | Rule |
| --- | --- |
| `kind` | file, directory or symlink |
| `size` | content length; 0 for directories, symlinks and deleted records |
| `permissions` | Unix mode bits `0o7777`; 0 means unknown, and a receiver then keeps its local mode |
| `modified_s`, `modified_ns` | modification time |
| `modified_by` | short id of the device that made this version |
| `deleted` | the record is a tombstone. `blocks` MUST be empty. Tombstones MUST be kept and announced like other records (REQ-SYN-004). |
| `invalid` | the record exists but is not available (for example, a receive-only local change). It never wins against a valid record. |
| `version` | the version vector (section 5.3) |
| `sequence` | the announcing device's sequence number for this record (section 7) |
| `block_size`, `blocks` | content blocks (section 5.4) |
| `blocks_hash` | BLAKE3-256 of the concatenation of the block hashes in order |
| `lease` | the write lease (section 8), or unset in open folders |

### 5.3 Version vectors

A `Vector` is a list of `Counter{id, value}` sorted by `id` ascending, with no duplicate
ids and no zero values. A receiver MUST drop a record whose vector is not well formed.
A device that changes a file sets its own counter to `max(old + 1, now)`, where `now` is
the current Unix time in seconds and `old` is the counter in the version it last saw.
Vectors are compared counter by counter, a missing counter counting as zero:

- `a` **dominates** `b` when every counter of `a` is at least that of `b`.
- `a` is **greater** than `b` when it dominates `b` and the two differ.
- They are **concurrent** when neither dominates.

Merging takes the maximum of each counter. These operations are specified by, and
proved in, the reference `plaza_core::vector` (REQ-PRJ-002).

### 5.4 Blocks

REQ-SYN-002.

A file's content is split into consecutive blocks of `block_size` bytes; the last block
MAY be shorter. `block_size` MUST be a power of two from 131,072 (128 KiB) to 16,777,216
(16 MiB). A sender SHOULD choose the smallest such size that gives fewer than 2000
blocks. A receiver MUST accept any valid size. Each `BlockInfo` gives the BLAKE3-256
hash and the size of the block. A receiver MUST verify every block against its hash
before the content becomes visible at the file's path.

## 6. Global entry and conflicts

REQ-SYN-005.

For each name, the global entry is the record that is greater than every other record
for that name. When records are concurrent, the winner is chosen by comparing, in this
order (the first difference decides):

1. a valid record wins over an `invalid` one;
2. a live record wins over a `deleted` one, so a conflicting delete never destroys an edit;
3. the later `modified_s`, then the later `modified_ns`;
4. the higher `modified_by`;
5. the higher `content_tag`, the first 8 bytes of `blocks_hash` read big endian.

This order is total, so all devices pick the same winner. The reference
`plaza_core::conflict::wins` is proved antisymmetric and transitive.

When a device applies a global entry that is concurrent with its own local record and
its own record loses, it MUST keep its local content as a **conflict copy** named
`<stem>.plaza-conflict-<YYYYMMDD>-<HHMMSS>-<id>.<ext>`. Here `<id>` is the first 7
characters of the losing device's id. If the name has no extension, the `.<ext>` part
is left out. A conflict copy MUST NOT overwrite an existing file: when that name is
taken, the device appends `-<n>` after `<id>`, before the extension, with the smallest
`n` from 2 to 1000 that gives a free name. The conflict copy is an ordinary new file
and syncs normally.

## 7. Index exchange

REQ-SYN-003.

Each device numbers the changes to its own index for a folder with a strictly
increasing `sequence`, starting at 1, and keeps a random 64-bit `index_id` for that
numbering. If a device ever loses its index, it MUST pick a new `index_id`.

- In `ClusterConfig`, each side lists, for each index it holds, the `index_id` and the
  highest `sequence` it has received.
- If the peer reported the sender's current `index_id`, the sender sends `IndexUpdate`
  with only records whose sequence is greater than the reported one. Otherwise it sends
  `Index`, the full index, which replaces what the receiver held for that device and
  folder.
- After that, the sender sends `IndexUpdate` for each new local change, in increasing
  sequence order. `prev_sequence` names the last sequence sent before.
- A sender MUST filter its records to names the peer's persona can read
  (REQ-SHR-005). Because of this, sequence numbers that a peer receives can have gaps.
  When the peer persona's grants in the folder change, the sender sends `Index` again,
  so that records filtered out before reach the peer.
- A receiver MUST drop records under names the peer's persona cannot write, and SHOULD
  count them (REQ-SHR-005).
- A device MAY relay other devices' indexes. It does so only for indexes the peer
  reported in `index_states`, and only with the same filtering.

## 8. Write leases

REQ-SYN-009.

In a folder whose genesis sets `WRITE_MODE_LEASED`, every file record carries a `Lease`
naming a holder (by short id and full device key) and an epoch. A file created on a
device starts with that device as holder at epoch 1.

- Only a record announced by the current holder, or carrying a higher epoch, may
  become the new global entry. Between two lease states, the one with the higher epoch
  wins. At an equal epoch the lower holder id wins (`plaza_core::lease::newer`).
- A device that wants to write sends the holder a `LeaseRequest` with the epoch it has
  seen.
  - If the holder's local file matches its latest announced record, it SHOULD answer
    `GRANTED` with a `LeaseTransfer` it signed (context `plaza/lease-transfer/v1`). The
    transfer names the next epoch and the receiving device, and the holder then
    announces the record with the new lease.
  - Otherwise it answers `BUSY`.
- A device that is not the holder MUST NOT announce a change to the file. If the local
  file changes anyway, the device keeps the changed content as a conflict copy and
  restores the leased content.
- A holder MAY release a lease (`to_device` empty), after which the first transfer to
  claim it at the next epoch wins under the rule above.

Leases coordinate writers that already hold edit rights. They are not an access
control: roles are (section 9).

## 9. Authorization

REQ-SHR-005, REQ-SHR-006.

For every folder, a device evaluates the folder's ACL log ([identity-v1](identity-v1.md))
and applies these rules to each peer, using the persona of the peer's certificate:

| Message | Allowed when the peer's persona can |
| --- | --- |
| sending `Index`, `IndexUpdate` records to the peer | read the record's name |
| accepting `Index`, `IndexUpdate` records from the peer | write the record's name |
| answering a `Request` | read `name`; otherwise answer `FORBIDDEN` |
| answering a `LeaseRequest` | write `name`; otherwise `FORBIDDEN` |
| accepting `AclSync` ops | always: ops carry their own authority |

A role is evaluated at the current time, so an expired grant stops access without a
revoke. When access is revoked, a device stops sending the revoked scope at once. It
cannot remove copies the peer already holds.

## 10. Content requests

A `Request` asks for `size` bytes at `offset` of file `name` in `folder`, and SHOULD
carry the block's expected `hash`. A device MAY serve the bytes from any local file
whose block has that hash. The answer is a `Response` with the same `id`. Requests MAY
be answered in any order, and a device SHOULD keep many requests in flight. `size` MUST
NOT exceed 16 MiB. When the served data does not match `hash`, the responder SHOULD
answer `HASH_MISMATCH` and rescan the file.

## 11. Folder kinds

REQ-SYN-007.

The kind is local to each device and is announced in `ClusterConfig` for information.

- **send_receive**: applies global entries and announces local changes.
- **send_only**: announces local changes and never applies remote records.
- **receive_only**: applies global entries; local changes are announced with `invalid`
  set, so they never win.
- **on_demand**: applies metadata, directories and deletions, and fetches file content
  only when it is opened (REQ-RMT-001).

## 12. Limits

A receiver MAY close a session that sends more than 1,000,000 records for one folder,
more than 4096 requests in flight, or names longer than 4096 bytes. It SHOULD report
the reason in a `Close`. A receiver MAY answer fewer requests at once than a peer has in
flight, and hold the rest until earlier answers are sent; the reference answers at most
64 requests, or 64 MiB of requested data, at once per session.

## 13. Security considerations

- Peers are authenticated by the transport. Every authorization decision uses the
  persona of a verified certificate, never a claimed identity.
- Content is authenticated by block hash, and metadata by the authenticated session of
  the device that announced it. A member with write access can announce any content
  under its scope; that is what write access means.
- Version vectors and modification times come from peers. A dishonest editor can win
  conflicts with a future time, but cannot write outside its scope.
- Relays and discovery servers see connection metadata (which devices talk and when)
  but no content.
