<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# ADR-0016: Fleet administration and signed updates

Status: accepted. Date: 2026-12-22. Decided by: project owner.

## Context

Agents need to run Plaza on several machines, read their state and update them. Owner goals: "no backdoor telemetry or remote flashing, no centralized git server/github", and agents controlling all instances, viewing telemetry and flashing updates. The HTTP dev channel prototype does not meet them.

## Decision

- Administration runs over the Plaza network. It is off unless the user adds an operator to a local opt-in operator list.
- A release is signed with a release key. Each release has a `release_number`. A node refuses a lower number (anti-rollback).
- A supervisor installs an update, runs a health check and rolls back if it fails.
- This replaces the HTTP dev channel prototype.
- The spec is `spec/fleet-v1.md`.

## Consequences

- No default operator exists, so there is no hidden remote control and no telemetry that the user did not enable.
- The development team can run a fleet of dev builds with the same tools that ship.
- Release keys need a safe storage and rotation procedure.

Serves: REQ-FLT-001..004
