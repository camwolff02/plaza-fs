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

