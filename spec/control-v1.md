<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Plaza Control API, version 1

Status: draft for the 0.1 release. Serves REQ-API-002, REQ-RMT-002, REQ-UI-001.

The Control API is how local programs operate a Plaza node: the `plaza` command-line
tool, the desktop app, scripts and agents. It is a JSON-over-HTTP API that a node
serves on the loopback interface only. It is not a peer protocol; peers use
[PXP](pxp-v1.md). An implementation MAY offer other local interfaces, but one that
offers this API MUST implement every endpoint marked required.

The key words MUST, MUST NOT, SHOULD and MAY are used as in RFC 2119.

## 1. Transport and discovery

- The node MUST listen on `127.0.0.1` or `::1` only. The port is chosen by the node.
- On start the node MUST write `<state>/control-url` (for example
  `http://127.0.0.1:52811`) and `<state>/control-token` (32 random bytes, lowercase hex),
  each readable only by the owning user (mode `0600` on Unix).
- Every request except `GET /healthz` MUST carry `Authorization: Bearer <token>`. A
  request without the right token gets `401`. WebDAV clients MAY instead use HTTP Basic
  authentication with any user name and the token as password.
- Bodies are UTF-8 JSON (`Content-Type: application/json`) except the content and
  WebDAV endpoints. Times are unix seconds (integers). Ids are text forms from
  [identity-v1](identity-v1.md): device and persona ids in the grouped form, folder and
  op ids in lowercase base32.
- Errors use the status code and the body `{"error": "<code>", "message": "<text>"}`.
  Codes: `bad_request`, `unauthorized`, `forbidden`, `not_found`, `conflict`,
  `unavailable` (no peer has the content), `internal`.

## 2. Objects

```jsonc
// System
{ "device_id": "...", "device_name": "Ada's laptop", "persona_id": "...",
  "display_name": "Ada", "version": "0.1.0", "release_number": 1,
  "addresses": ["192.168.1.20:41641", "relay:https://relay.example"],
  "uptime_s": 120, "fleet_enabled": false }

// FolderSummary
{ "id": "...", "label": "Photos", "path": "/home/ada/Photos",
  "kind": "send_receive" | "send_only" | "receive_only" | "on_demand",
  "write_mode": "open" | "leased", "role": "owner" | "manager" | "editor" | "viewer" | "none",
  "state": "idle" | "scanning" | "syncing" | "paused" | "error",
  "local_files": 10, "global_files": 12, "global_bytes": 4096,
  "need_files": 2, "need_bytes": 1024, "conflicts": 0,
  "members": 3, "devices_connected": 1, "paused": false, "last_error": null }

// Member
{ "persona_id": "...", "display_name": "Bo", "role": "editor", "path_prefix": "",
  "op_id": "...", "expires_at": 0, "invite": false, "me": false }

// Entry (one row of a directory listing, from the folder's global view)
{ "name": "report.txt", "path": "docs/report.txt", "kind": "file" | "directory" | "symlink",
  "size": 2048, "modified": 1766400000, "available": true, "conflict": false,
  "lease": { "holder_device": "...", "holder_name": "Ada's laptop", "me": true, "epoch": 3 } | null }

// DeviceSummary
{ "id": "...", "name": "Bo's phone", "persona_id": "...", "persona_name": "Bo",
  "connected": true, "addresses": ["..."], "last_seen": 1766400000, "mine": false }

// Event
{ "seq": 42, "time": 1766400000, "kind": "<kind>", "folder": "<id>" | null, "data": { } }
```

Event kinds: `folder_state` (`state`), `file_synced` (`path`, `action`:
`updated|deleted`), `conflict` (`path`, `copy`), `device_connected` (`device`),
`device_disconnected` (`device`), `share_changed`, `lease_changed` (`path`, `holder`),
`error` (`message`). A client MUST ignore kinds and fields it does not know.

## 3. Endpoints

All are required unless marked optional.

| Method and path | Body | Result |
| --- | --- | --- |
| `GET /healthz` | - | `200 {"ok": true}` without authentication |
| `GET /v1/system` | - | System |
| `PATCH /v1/system` | `{"device_name"?, "display_name"?}` | System |
| `GET /v1/folders` | - | `[FolderSummary]` |
| `POST /v1/folders` | `{"label", "path", "kind"?, "write_mode"?}` | FolderSummary. Creates the folder with this node's persona as owner; `path` is created if missing. |
| `GET /v1/folders/{id}` | - | FolderSummary plus `"members": [Member]`, `"devices": [DeviceSummary]` |
| `PATCH /v1/folders/{id}` | `{"paused"?, "kind"?, "versions_keep"?}` | FolderSummary |
| `DELETE /v1/folders/{id}` | - | `204`. Stops syncing; files on disk stay. |
| `POST /v1/folders/{id}/rescan` | - | `202` |
| `GET /v1/folders/{id}/members` | - | `[Member]` |
| `POST /v1/folders/{id}/share` | `{"role", "path_prefix"?, "expires_at"?, "persona_id"?}` | `{"op_id", "invitation"?}`. With `persona_id`, grants that persona. Without it, creates an invite grant and returns the invitation string. Requires manager. |
| `POST /v1/folders/{id}/revoke` | `{"op_id"}` | `204`. Requires manager, or that the grant is the caller's own (leaving). |
| `POST /v1/invitations/inspect` | `{"invitation"}` | `{"folder_label", "inviter_name", "inviter_device", "role", "path_prefix", "expires_at"}`. Read only: the UI shows this for consent before joining. |
| `POST /v1/join` | `{"invitation", "path", "kind"?}` | FolderSummary. Claims the invitation and starts syncing into `path`. |
| `GET /v1/folders/{id}/files?path=<dir>` | - | `[Entry]` for the direct children of `dir` (`""` = root) |
| `GET /v1/folders/{id}/content?path=<file>` | - | file bytes (`application/octet-stream`); fetched from peers if not local. Supports `Range`. |
| `PUT /v1/folders/{id}/content?path=<file>` | file bytes | `204`. Writes the file; it syncs as a local change. Requires editor. |
| `DELETE /v1/folders/{id}/content?path=<file>` | - | `204` |
| `POST /v1/folders/{id}/lease` | `{"path", "action": "acquire" \| "release"}` | Entry's `lease` object. `409 conflict` if the holder refused. |
| `GET /v1/folders/{id}/versions?path=<file>` | - | `[{"id", "saved_at", "size"}]` |
| `POST /v1/folders/{id}/versions/restore` | `{"path", "id"}` | `204` |
| `GET /v1/devices` | - | `[DeviceSummary]` |
| `POST /v1/devices` | `{"id", "name"?, "addresses"?}` | `DeviceSummary`. Adds or updates a known device and its address hints (`ip:port` or `relay:<url>`), so the node can dial it without discovery. |
| `POST /v1/devices/link-code` | - | `{"code", "expires_at"}`: a code to enter on a new device |
| `POST /v1/devices/link` | `{"code", "force"?}` | System: this device joins the persona that issued the code. `409` when this device's persona owns or is a member of a folder, unless `force` is `true`. The old persona key is kept as `persona.key.<time>-<n>.bak` in the state directory. |
| `GET /v1/events?since=<seq>&timeout=<s>` | - | `[Event]` with `seq > since`; waits up to `timeout` seconds (max 60) when none |
| `GET /v1/telemetry` | - | `{"counters": {"<name>": n}, "recent_errors": [Event], "events": [Event]}` |
| `POST /v1/shutdown` | - | `202`, then the node stops |
| `/dav/{id}/...` | WebDAV | Optional. A WebDAV (RFC 4918) view of the folder supporting at least `OPTIONS`, `PROPFIND` depth 0 and 1, `GET`, `HEAD`, `PUT`, `DELETE`, `MKCOL`, `MOVE`. It SHOULD support `LOCK` and `UNLOCK` (DAV class 2), because some clients mount a server without them read-only. A viewer gets `403` for every method that writes or locks. |

## 4. Security considerations

The token is equivalent to the user's access to all their Plaza folders. It never
leaves the machine and is never sent to peers. Binding only to loopback keeps other
hosts out; the token keeps out other local users and web pages, which cannot read the
token file. The node MUST reject requests whose `Host` header is not a loopback
address or `localhost`, which defends against DNS rebinding.
A node that lists fleet operators also runs these requests for them, carried in a
fleet-v1 `ControlCall` (fleet-v1 section 3.1). The token is not sent; the operator gets
the same access as its holder.
