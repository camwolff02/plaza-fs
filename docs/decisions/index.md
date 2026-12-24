<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Decision log

Decisions that still constrain the work. One file per decision, never deleted: a
decision that changes gets a new ADR, and the old one gets a status that names it.

| ID | Title | Status | Date | Link |
|---|---|---|---|---|
| ADR-0001 | Docs: an OKF v0.3 bundle | superseded in part by ADR-0010: OKF now applies to docs/research only | 2026-12-14 | [adr-0001-okf-v03-bundle.md](adr-0001-okf-v03-bundle.md) |
| ADR-0002 | Process: research phase first | superseded by ADR-0010 | 2026-12-14 | [adr-0002-research-before-design.md](adr-0002-research-before-design.md) |
| ADR-0003 | Infra: one set of skills, tickets, and a gate | amended by ADR-0017 | 2026-12-14 | [adr-0003-multi-harness-infrastructure.md](adr-0003-multi-harness-infrastructure.md) |
| ADR-0004 | Privacy: the `codex` CLI boundary | accepted | 2026-12-14 | [adr-0004-codex-privacy-boundary.md](adr-0004-codex-privacy-boundary.md) |
| ADR-0005 | Linux core daemon and Iroh-backed QUIC | accepted for the prototype | 2026-12-14 | [adr-0005-linux-core-and-iroh-quic.md](adr-0005-linux-core-and-iroh-quic.md) |
| ADR-0006 | Scoped capabilities and encrypted replica targets | accepted for the prototype | 2026-12-15 | [adr-0006-scoped-capabilities-and-replica-targets.md](adr-0006-scoped-capabilities-and-replica-targets.md) |
| ADR-0007 | Two-peer encrypted folder-sync MVP | superseded by ADR-0011..0013 | 2026-12-17 | [adr-0007-two-peer-folder-sync-mvp.md](adr-0007-two-peer-folder-sync-mvp.md) |
| ADR-0008 | Opt-in debug telemetry | accepted | 2026-12-18 | [adr-0008-opt-in-telemetry.md](adr-0008-opt-in-telemetry.md) |
| ADR-0009 | Zero-admin onboarding and pairing | draft | 2026-12-22 | [adr-0009-zero-admin-onboarding-and-pairing.md](adr-0009-zero-admin-onboarding-and-pairing.md) |
| ADR-0010 | Spec-first repository layout | accepted | 2026-12-22 | [adr-0010-spec-first-repository-layout.md](adr-0010-spec-first-repository-layout.md) |
| ADR-0011 | Wire format: protobuf | accepted | 2026-12-22 | [adr-0011-wire-format-protobuf.md](adr-0011-wire-format-protobuf.md) |
| ADR-0012 | Personas and the ACL log | accepted | 2026-12-22 | [adr-0012-personas-and-acl-log.md](adr-0012-personas-and-acl-log.md) |
| ADR-0013 | Single-writer write leases | accepted | 2026-12-22 | [adr-0013-single-writer-write-leases.md](adr-0013-single-writer-write-leases.md) |
| ADR-0014 | Formal verification with Verus | accepted | 2026-12-22 | [adr-0014-formal-verification-verus.md](adr-0014-formal-verification-verus.md) |
| ADR-0015 | Control API as the one frontend interface | accepted | 2026-12-22 | [adr-0015-control-api-frontend-interface.md](adr-0015-control-api-frontend-interface.md) |
| ADR-0016 | Fleet administration and signed updates | accepted | 2026-12-22 | [adr-0016-fleet-administration-and-signed-updates.md](adr-0016-fleet-administration-and-signed-updates.md) |
| ADR-0017 | Harness-neutral agent infrastructure | accepted | 2026-12-22 | [adr-0017-harness-neutral-agent-infrastructure.md](adr-0017-harness-neutral-agent-infrastructure.md) |
| ADR-0018 | Test tiers and Colima | accepted | 2026-12-22 | [adr-0018-test-tiers-and-colima.md](adr-0018-test-tiers-and-colima.md) |
| ADR-0019 | Licensing | accepted | 2026-12-22 | [adr-0019-licensing.md](adr-0019-licensing.md) |
| ADR-0020 | Desktop UI stack | accepted | 2026-12-22 | [adr-0020-desktop-ui-stack.md](adr-0020-desktop-ui-stack.md) |
| ADR-0021 | Transport: QUIC with raw public keys via iroh | accepted | 2026-12-22 | [adr-0021-transport-quic-iroh.md](adr-0021-transport-quic-iroh.md) |

## How to add a decision

1. Pick the next number. Name the file `adr-NNNN-short-slug.md`.
2. Start with the SPDX line, then the heading `# ADR-NNNN: Title`.
3. Write the status line: `Status: accepted. Date: YYYY-MM-DD. Decided by: <who>.` Use
   `project owner` only for a choice the owner stated, and quote it. Otherwise write
   `agent (design)`.
4. Write `## Context`, `## Decision` and `## Consequences`, in 20 to 50 lines.
5. End with `Serves: REQ-...`. A decision that serves no requirement adds one or says why.
6. If it replaces an earlier ADR, add a `Superseded by:` line in the old file and change
   its `status:` front matter. Add a row to the table above.
7. Run `scripts/check`.
