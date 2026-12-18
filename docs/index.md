---
okf_version: "0.3"
title: "Plaza FS knowledge bundle"
description: "Durable knowledge for the Plaza FS project: requirements, decisions, research findings, and the conventions that keep this bundle trustworthy."
x-plaza-fs-phase: implementation
---

# Plaza FS

[Plaza FS](https://github.com/cam/plaza-fs) is a decentralized, self-hosted file storage
and sync system: Syncthing-inspired device-to-device sync with a Google-Drive-like
experience. This bundle holds the durable knowledge of the project. Work (planned, in
progress, done) lives in [.tickets/](https://github.com/cam/plaza-fs/tree/main/.tickets);
facts and decisions live here.

The project is in the **implementation phase**: requirements, protocol, and prototype work
trace to the completed research findings. Read
[AGENTS.md](https://github.com/cam/plaza-fs/blob/main/AGENTS.md) first if you are an
agent or a new collaborator.

## Top level

* [Documentation conventions](okf-conventions.md) - how this bundle is written and
  maintained, using OKF v0.3 fully.
* [Reproducible development environment](development-environment.md) - devenv setup and
  project commands for the Rust and Tauri toolchain.
* [Glossary](glossary.md) - the project vocabulary, one entry per term.
* [Ticket conventions](tickets.md) - how work is tracked in `.tickets/` and driven by
  `scripts/tk`.

## Requirements

* [SRS](requirements/srs.md) - testable functional and quality requirements for the
  prototype and later implementations.

## Decisions

* [ADR-0001](decisions/adr-0001-okf-v03-bundle.md) - Docs: an OKF v0.3 bundle with
  per-claim citations and honest trust tiers.
* [ADR-0002](decisions/adr-0002-research-before-design.md) - Process: research phase
  first; design starts only after the research tickets are closed.
* [ADR-0003](decisions/adr-0003-multi-harness-infrastructure.md) - Infra: one set of
  skills, tickets, and a gate shared by every harness and human.
* [ADR-0004](decisions/adr-0004-codex-privacy-boundary.md) - Privacy: the `codex` CLI is
  reserved for public, non-sensitive work.
* [ADR-0005](decisions/adr-0005-linux-core-and-iroh-quic.md) - Architecture: Linux core
  daemon and Iroh-backed QUIC.
* [ADR-0006](decisions/adr-0006-scoped-capabilities-and-replica-targets.md) - Architecture:
  scoped capabilities, future-access revocation, and encrypted replica targets.

## Protocol

* [Plaza Protocol v1](protocol/v1.md) - QUIC application handshake, repository transfer, and
  invitation format.

## Research

* [Research plan](research/plan.md) - the topics, the method, and the question each
  concept must answer.
