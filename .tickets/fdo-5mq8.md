---
id: fdo-5mq8
status: in_progress
deps: []
links: []
created: 2026-12-30T00:11:14Z
type: feature
priority: 1
assignee: Cameron Wolff
parent: fdo-yx96
tags: [fleet, cli, remote]
reqs: [REQ-FLT-001, REQ-FLT-004, REQ-FLT-005]
---
# Run any plaza command on a remote node through fleet

Project owner, 2026-12-29: an agent on one machine must control a headless developer install on another (a Mac with the UI, a second Linux machine headless). Extend fleet-v1 with a request that carries one Control API call, and add a global plaza --remote <device> flag so every plaza subcommand works against a remote node over Plaza, opt-in operators only (REQ-FLT-004). Add headless developer node commands.

## Acceptance Criteria

plaza --remote <device> folders list, folders add, share and join work against a remote node in a cluster test; a non-operator is refused; spec, proto and trace updated


## Notes

**2026-12-30T00:58:46Z**

## Decisions
| Choice | Options | Reason | Req |
| --- | --- | --- | --- |
| The answer travels in a new `FleetResponse.control` field (`ControlReply { status, content_type, body }`), not in `json` | JSON with a base64 body; a new proto field | `cat` and `put` move raw bytes; a proto field needs no base64 and keeps `json` for the other requests | REQ-FLT-005 |
| `ok = true` for every executed call, error statuses included; `ok = false` only when the node refuses the call (method, path, size) | map HTTP errors to `ok = false` | the CLI reads remote errors with the same status and body check as local ones, so error codes stay identical | REQ-FLT-005 |
| The allowlist also refuses `.` and `..` segments and `?` or `#` in path or query, and allows only GET, POST, PUT, PATCH, DELETE | prefix check only | keeps `/dav/` and `/healthz` out even if routing ever normalized paths | REQ-FLT-005 |
| 31 MiB limit on the request body and on the answer body | chunk large bodies like `UpdateChunk`; raise the frame limit | every call fits one 32 MiB frame with no new stream protocol; larger `cat`/`put` over `--remote` fail with a clear error | REQ-FLT-005 |
| The node runs calls through `control::router` built per fleet session with a fresh in-memory token (`Loopback`), not by reading `control-token` | read the token file; call handlers directly | same guard, handlers, body limit and errors as HTTP, and no token leaves the process | REQ-FLT-005 |
| `fleet.redact_paths` does not limit `ControlCall` (spec section 3) | refuse ControlCall when redaction is on; leave redaction to status and telemetry | the owner chose full control for operators; the owner should confirm this reading | REQ-FLT-005 |
| `--operator`, `--addr`, `--relay`, `--lan` moved from `plaza fleet` to the top level (before the subcommand), shared by `fleet` and `--remote`; `--remote` is clap-global | keep a second copy of the options; make them global | a global `--addr` collides with `devices add --addr`. Changes `plaza fleet --operator X status D` to `plaza --operator X fleet status D`; `PLAZA_OPERATOR` is unaffected | REQ-FLT-005 |
| With `--remote`, `folders add` and `join` send the path unchanged (a remote path) | absolutize locally | a local cwd means nothing on the remote node; the node already refuses relative paths | REQ-FLT-005 |
| The cluster test drives `plaza_cli::client::ControlClient::remote`, the transport every subcommand uses, not the `plaza` binary; plaza-testkit gains a plaza-cli dev-dependency | spawn the binary | cargo exposes a binary path only to tests of its own package; argument parsing is covered by unit tests in plaza.rs | REQ-FLT-005 |
| `tower` moves from a dev-dependency to a dependency of plaza-node | `axum` re-exports only | needed for `ServiceExt::oneshot`; already in both lock files through axum, no new crate | REQ-FLT-005 |
| Left out the ticket text "Add headless developer node commands" | include it | not in the owner's 2026-12-29 brief for this change; it fits fdo-f3iu | - |
| Committed as two commits (node and spec, then CLI and tests) | one commit | about 760 changed lines in total, over the 600-line budget; each commit is under 450 | - |

**2026-12-30T00:58:47Z**

## Evidence
| Req | Check | Result | Commit | Producer |
| --- | --- | --- | --- | --- |
| REQ-FLT-005 | `cargo test --locked --workspace --exclude plaza-testkit --exclude plaza-net` in devenv: fleet::tests::control_calls_reach_only_the_v1_api, a_control_call_maps_to_one_request, a_control_call_runs_the_local_handlers; client::tests::a_target_splits_into_path_and_query; plaza tests remote_and_dial_options_parse_for_any_command, local_only_commands_refuse_remote | all passed | d16e176 and the CLI commit that adds this note | author (low) |
| REQ-FLT-004 | same run: fleet::tests::only_listed_operators_with_matching_devices_pass | passed | d16e176 | author (low) |
| REQ-FLT-001 | same run: fleet::tests::status_redacts_folder_paths_when_asked, only_listed_operators_with_matching_devices_pass | passed | d16e176 | author (low) |
| all | `plaza-check --skip test` (text, worktrees, tickets, docs, trace, fmt, clippy, desktop) | check: all steps passed (tier: fast) | CLI commit | author (low) |
| all | `scripts/trace --check` | 44 requirements, 44 implemented, 0 problems | both commits | author (low) |

NOT VERIFIED: REQ-FLT-005: cluster test an_operator_runs_control_api_calls_on_remote_nodes_and_others_are_refused (status, folders list, folders add, share, join on a second node, /healthz refused, a non-operator refused) compiles (`cargo test -p plaza-testkit --no-run`), but the sandbox blocks socket binds: Net(Bind("Failed to create netmon monitor")). CI's cluster job runs it.
NOT VERIFIED: REQ-FLT-004: the non-operator refusal over a real connection is in that same cluster test, not run for the same reason.
The test step of the gate was skipped because plaza-net's 2 discovery tests fail in this sandbox with the same bind error.

**2026-12-30T02:59:28Z**

Review answers (fresh-context adversarial review, 1 round).
## Decisions
| Choice | Options | Reason | Req |
| Refuse ControlCall while fleet.redact_paths is set | (a) refuse; (b) ignore redaction for operators | the owner has not agreed to let operators see redacted paths; (a) keeps the setting's promise, and the owner can loosen it | REQ-FLT-004, REQ-FLT-005 |
| Refuse folder roots that are, contain or sit inside the node's state directory | refuse; allow | keeps config, keys and the release-key list out of reach of folder writes, for local and remote callers | REQ-FLT-005 |
| State the trust model plainly: a listed operator equals a login as the daemon's OS user | soften; state plainly | the review showed the old claim (operators cannot install unsigned binaries) was false | REQ-FLT-005 |
## Evidence
| REQ-FLT-005 | cargo test --locked -p plaza-node --lib (devenv) | redacted_nodes_refuse_control_calls and the state-dir case pass; planted bugs (check removed) fail each | 3rd commit | author (low) |
| REQ-FLT-005 | cargo test --locked --workspace --exclude plaza-testkit --exclude plaza-net; scripts/check --skip test --skip desktop | all ok | 3rd commit | author (low) |
Not changed: N3 (outsider test accepts any error: the exact refusal text cannot be checked without running the cluster test here), N1, N2, N6, N7 (older or low impact), N8 (ADR-0016 update belongs with the owner's call on the trust model).
