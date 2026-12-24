<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# ADR-0020: Desktop UI stack

Status: accepted. Date: 2026-12-22. Decided by: project owner.

## Context

The app needs a good desktop experience and a path to mobile, with a small codebase. The owner said the prior UI is disposable.

## Decision

- The app is Tauri 2 with Svelte 5 and TypeScript, in an Apple-like design.
- It talks only to the Control API (ADR-0015).
- Chosen over per-platform native UIs: one small codebase, and Tauri 2 can later target mobile.
- The prior UI prototype is dropped.

## Consequences

- Node 22+ and npm are needed to build the app.
- A web view is heavier than a native toolkit. We accept this for one codebase.
- Mobile support is future work and has its own ticket.

Serves: REQ-UI-001
