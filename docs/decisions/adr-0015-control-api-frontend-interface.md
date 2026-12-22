<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# ADR-0015: Control API as the one frontend interface

Status: accepted. Date: 2026-12-22. Decided by: agent (design).

## Context

A CLI, a desktop app and agents all need to operate a node. Separate paths would drift and each would need its own tests.

## Decision

- The node exposes one Control API: HTTP and JSON on loopback, with a bearer token read from a file in the state directory.
- The CLI, the desktop app (which embeds a node and calls its Control API) and agents use only this API.
- A WebDAV gateway on the same node lets a user mount folders, including on-demand ones.
- The spec is `spec/control-v1.md`.

## Consequences

- Anything the UI can do, an agent can do and a test can do.
- The token file is the only credential. Binding to a non-loopback address is a deliberate, visible option.
- The API is versioned in its path.

Serves: REQ-API-001, REQ-API-002, REQ-RMT-002
