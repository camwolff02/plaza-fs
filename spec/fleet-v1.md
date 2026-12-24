<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Plaza Fleet Administration, version 1

Status: draft for the 0.1 release. Serves REQ-FLT-001 to REQ-FLT-004.

Fleet administration lets an operator inspect, restart and update many Plaza nodes
over the Plaza network, with no central server. It exists so that developers, and the
agents that develop Plaza, can run development builds on several machines and debug
them from one place. It is **off unless the node's owner turns it on**, by naming the
operators the node trusts.

The key words MUST, MUST NOT, SHOULD and MAY are used as in RFC 2119.

## 1. Roles and keys

- An **operator** is a persona ([identity-v1](identity-v1.md)). The operator's tool dials
  nodes with a device key that the operator persona certified.
- A **release key** is an Ed25519 key that signs `ReleaseManifest`s. It is separate from
  operator keys, so a compromised operator laptop cannot publish a release.
- A node's fleet configuration names `operators` (persona ids) and `release_keys`
  (public keys). If `operators` is empty, the node MUST refuse every `plaza/fleet/1`
  connection (REQ-FLT-004).

## 2. Transport

A fleet session is a connection with ALPN `plaza/fleet/1` (see [pxp-v1](pxp-v1.md),
section "Transport"). The operator opens one bidirectional stream and sends the encoded
`Signed(DeviceCertificate)` of its device as the first message, framed as in PXP (a
4-byte big-endian length, then the bytes). The node MUST check the following, and
otherwise close the connection:

1. the certificate is valid and names the connection's authenticated device key;
2. its persona is listed in `operators`.

After that, the operator sends `FleetRequest` messages and the node answers each with a
`FleetResponse` carrying the same `id`, using the same framing.

## 3. Requests

| Request | Effect | `json` in the response |
| --- | --- | --- |
| `StatusQuery` | none | `{"device_id", "device_name", "version", "release_number", "target", "uptime_s", "folders": [FolderSummary], "devices": [DeviceSummary], "last_update": {"release_number", "result": "installed" \| "rolled_back" \| "rejected", "reason", "time"} \| null}` |
| `TelemetryQuery` | none | `{"events": [Event], "counters": {...}, "next": <seq>}`: up to `max_events` (at most 1000) events with `seq > since_event` from the node's telemetry ring |
| `RescanCommand` | rescans `folder`, or all folders | `{}` |
| `RestartCommand` | the daemon exits with code 76 after answering; the supervisor restarts it | `{}` |
| `UpdateOffer` | see section 4 | `{"staged": true, "release_number": n}` |

`FolderSummary`, `DeviceSummary` and `Event` are the objects of
[control-v1](control-v1.md). Telemetry events MUST NOT contain file content or keys.
They MAY contain folder-relative paths, because the operator is trusted by the node's
owner; a node SHOULD offer a setting that redacts paths.

## 4. Updates

An `UpdateOffer` carries an encoded `Signed(ReleaseManifest)` (context
`plaza/release/v1`) and an empty `binary`. A binary can be larger than one 32 MiB frame,
so the operator sends it after the offer as `FleetRequest`s with the offer's `id` and an
`UpdateChunk` each. Every chunk fits in one frame; the reference sends 4 MiB chunks. The
last chunk has `last` set, and an empty binary is one empty chunk with `last` set. The
node answers the offer once, after the last chunk. It hashes and writes the chunks as
they arrive, and it reads and drops the remaining chunks of an offer it rejects. The
node MUST reject the offer, recording `result: "rejected"` and the reason, unless all of
these hold:

1. the signature verifies and the signer is one of `release_keys`;
2. `target` equals the node's own target triple;
3. `binary_size` and the BLAKE3 hash of the received binary match the manifest;
4. `release_number` is greater than the node's installed release number (anti-rollback);
5. `binary_size` is at most 256 MiB.

When it accepts, the node does the following:

1. It writes the binary to `<state>/bin/<release_number>/plazad` with mode `0755` and
   fsyncs it.
2. It writes `<state>/bin/pending` holding the release number and the encoded manifest.
3. It answers `staged: true`.
4. It exits with code 75.

The **supervisor** (`plazad run`) runs the daemon from `<state>/bin/current` (a
symlink) and handles the exit codes:

- **75:** it points `current` at the pending release and keeps the old target as
  `previous`. It starts the daemon, then waits up to 30 seconds for the daemon to write
  `<state>/health` with the new release number.
- **No health file in time, or an exit before it:** it points `current` back at
  `previous`, starts the old daemon, and records `rolled_back` with the reason in
  `<state>/bin/last-update`. The restarted node reports that record in `StatusQuery`
  (REQ-FLT-003).
- **Health file arrives:** it records `installed` and deletes `pending`.
- **76:** it restarts the daemon unchanged.
- **0:** it stops.
- **Any other code:** it restarts the daemon with a back-off that doubles from 1 s to
  60 s.

The installed release number is the `release_number` of the manifest at `current`. A
build that was never installed by an update has release number 0, its build default.

## 5. Security considerations

An operator can read status and paths and can restart a node, but cannot read file
content through fleet requests and cannot install a binary that a release key did not
sign. A node's owner revokes an operator by removing it from `operators`. Fleet
traffic is authenticated and encrypted by the transport like all Plaza traffic.
