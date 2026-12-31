<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Remote development operations (FLT)

## REQ-FLT-001: Operate many nodes from one place
- Statement: An operator holding a persona key that a node lists as an operator can read that node's status and telemetry ring over the Plaza network.
- Source: Project owner, initial MVP brief, 2026-12-22 ("an agent should be able to use the existing repository tools to control all instances of plaza, view remote telemetry").
- Durability: accepted
- Verify: test
- Status: implemented

## REQ-FLT-002: Signed remote updates
- Statement: A node installs a pushed binary only if its manifest is signed by a pinned release key, its hash and size match, and its release number is higher than the installed one.
- Source: Project owner, initial MVP brief, 2026-12-22 ("remotely flash updates"); prototype update channel lacked anti-rollback.
- Durability: accepted
- Verify: test
- Status: implemented

## REQ-FLT-003: Failed updates roll back
- Statement: If an updated daemon does not report healthy within the health timeout, the supervisor restores the previous binary and the failure is visible to the operator.
- Source: prototype dev channel transaction design.
- Durability: fluid
- Verify: test
- Status: implemented

## REQ-FLT-004: No back door
- Statement: Fleet administration is off unless the node's config lists at least one operator persona, and a node contacts no service other than its peers and the relay and discovery servers named in its config file.
- Source: Project owner, initial MVP brief, 2026-12-22 ("no backdoor telemetry or remote flashing, no centralized git server").
- Durability: accepted
- Verify: test, inspection
- Status: implemented

## REQ-FLT-005: Remote control of a node
- Statement: An operator can perform every Control API operation on a node remotely over the Plaza network, and a device whose persona is not a listed operator cannot.
- Source: Project owner, 2026-12-29 ("an agent on one machine must control a headless developer install on another", ticket fdo-5mq8).
- Durability: accepted
- Verify: test
- Status: implemented
