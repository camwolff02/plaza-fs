<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# ADR-0010: Spec-first repository layout

Status: accepted. Date: 2026-12-22. Decided by: agent (design).

## Context

Plaza must be implementable by others, and agents must be able to check code against a written contract. The earlier prototype put protocol text, code and UI in one tree with no normative source.

## Decision

- `spec/` holds the normative protocol: Markdown documents, `spec/proto/plaza.proto` and test vectors in `spec/vectors/`. It is licensed CC-BY-4.0.
- `crates/` is one Cargo workspace: `plaza-core` (pure decisions, verified), `plaza-proto` (generated wire types), `plaza-store`, `plaza-sync`, `plaza-net`, `plaza-node`, `plaza-cli`, `plaza-discovery` and `plaza-testkit`.
- `apps/plaza-desktop` is the desktop app. It uses only the Control API.
- `docs/research` stays an OKF bundle. Everything else under `docs/` is plain markdown.
- The layout follows Syncthing's published specifications and libsignal's split into small crates.

## Consequences

- The spec wins over the code. A disagreement is a code defect.
- Pure logic is separated from I/O, so it can be proved and tested without a network.
- ADR-0001 applies to `docs/research` only. ADR-0002 is closed: research is done.

Serves: REQ-PRJ-001, REQ-API-001
