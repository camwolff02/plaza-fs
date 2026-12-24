<!-- SPDX-License-Identifier: CC-BY-4.0 -->
---
type: Decision
title: "ADR-0008: Opt-in debug telemetry"
description: "The transport and privacy boundary for optional development telemetry."
tags: [decision, observability, privacy]
status: stable
generated: { by: codex/gpt-6.1-terra, at: "2026-12-18T07:40:00Z" }
sources:
  - id: research
    resource: ../research/ui-platform-observability-and-file-first-apps.md
    title: "UI platform, observability, and file-first apps"
---

# ADR-0008: Opt-in debug telemetry

The observability research recommends local diagnostics by default, explicit opt-in for remote
export, and exclusion of sensitive fields.[^research]

## Decision

Debug builds may compile the default-off `otel-export` feature. An explicit collector endpoint
activates OTLP over gRPC. Release builds retain local diagnostics. Exported operation spans,
metrics, and diagnostic events use bounded values; file paths, names, contents, peer identifiers,
addresses, and free-form error messages are excluded. The collector operator controls access and
retention of received telemetry. Configuration instructions are in the [development guide](../development-environment.md).

[^research]: [UI platform, observability, and file-first apps](../research/ui-platform-observability-and-file-first-apps.md)
