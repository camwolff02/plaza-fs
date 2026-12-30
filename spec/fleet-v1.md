<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Plaza Fleet Administration, version 1

Status: draft for the 0.1 release. Serves REQ-FLT-001 to REQ-FLT-005.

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
`FleetResponse` carrying the same `id`, using the same framing. The node handles the
requests of one session in order.

## 3. Requests

| Request | Effect | `json` in the response |
| --- | --- | --- |
| `StatusQuery` | none | `{"device_id", "device_name", "version", "release_number", "target", "uptime_s", "folders": [FolderSummary], "devices": [DeviceSummary], "last_update": {"release_number", "result": "installed" \| "rolled_back" \| "rejected", "reason", "time"} \| null}` |
| `TelemetryQuery` | none | `{"events": [Event], "counters": {...}, "next": <seq>}`: up to `max_events` (at most 1000) events with `seq > since_event` from the node's telemetry ring |
| `RescanCommand` | rescans `folder`, or all folders | `{}` |
| `RestartCommand` | the daemon exits with code 76 after answering; the supervisor restarts it | `{}` |
| `UpdateOffer` | see section 4 | `{"staged": true, "release_number": n}` |
| `ControlCall` | see section 3.1 | empty; the answer is in `control` |

`FolderSummary`, `DeviceSummary` and `Event` are the objects of
[control-v1](control-v1.md). Telemetry events MUST NOT contain file content or keys.
They MAY contain folder-relative paths, because the operator is trusted by the node's
owner; a node SHOULD offer a setting that redacts paths. That setting applies to
`StatusQuery` and `TelemetryQuery`, and while it is set the node MUST refuse every
`ControlCall` (`ok = false`), because control calls return paths unredacted.

### 3.1 Control calls

A `ControlCall` carries one Control API request ([control-v1](control-v1.md)), so an
operator can do on the node everything its local client can do (REQ-FLT-005). Its fields
are `method`, `path`, `query` (the query string without the leading `?`, empty for none),
`content_type` (empty for none) and `body`. The node MUST answer `ok = false`, without
executing anything, unless all of these hold:

1. `method` is `GET`, `POST`, `PUT`, `PATCH` or `DELETE`;
2. `path` starts with `/v1/`, has no `.` or `..` segment, and neither `path` nor `query`
   contains `?` or `#`, so the WebDAV gateway and `/healthz` are not reachable;
3. `body` is at most 31 MiB.

Otherwise the node executes the request in process against its own Control API, as a
request from the local client that holds the bearer token. The same handlers, validation,
limits and errors apply as to a local call. The answer has `ok = true`, an empty `json`,
and `control` holding the HTTP `status`, the `content_type` and the `body` of the Control
API answer, error answers of control-v1 included. The node answers `ok = false` instead
when that body is larger than 31 MiB, so that every answer fits in one frame. A long poll
such as `GET /v1/events` with a `timeout` delays the later requests of the session.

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

A listed operator has full control of the node, the same as the holder of the local
Control API token: through `ControlCall` it can read and write file content, add and
remove folders, share and join folders, link a device to the owner's persona (which gives
that device every folder of the persona) and stop the node. A folder may be rooted at any
path the daemon's operating-system user can write, except the node's state directory, so
an operator can in practice write any such file. Treat a listed operator as a login as
that user: through files outside Plaza it can change what the node runs, so the release-key
check protects against an unlisted party, not against an operator. That is why fleet
administration stays off until the node's owner lists an operator, and why setting
`redact_paths` turns `ControlCall` off. An operator cannot reach the WebDAV gateway. A node's owner revokes an operator by
removing it from `operators`. Fleet traffic is authenticated and encrypted by the
transport like all Plaza traffic.
