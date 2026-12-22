# Decisions

Design and process decisions that still constrain the work, one concept each.

* [ADR-0001](adr-0001-okf-v03-bundle.md) - Docs: an OKF v0.3 bundle with per-claim
  citations and honest trust tiers
* [ADR-0002](adr-0002-research-before-design.md) - Process: research phase first; design
  starts only after the research tickets are closed
* [ADR-0003](adr-0003-multi-harness-infrastructure.md) - Infra: one set of skills,
  tickets, and a gate shared by every harness and human
* [ADR-0004](adr-0004-codex-privacy-boundary.md) - Privacy: the `codex` CLI is reserved
  for public, non-sensitive work
* [ADR-0005](adr-0005-linux-core-and-iroh-quic.md) - Architecture: Linux core daemon,
  Plaza application protocol, and Iroh-backed QUIC transport
* [ADR-0006](adr-0006-scoped-capabilities-and-replica-targets.md) - Architecture: scoped
  capabilities, future-access revocation, and encrypted storage-only replicas
* [ADR-0007](adr-0007-two-peer-folder-sync-mvp.md) - two-peer folder-sync MVP with explicit
  security and filesystem exclusions
* [ADR-0008](adr-0008-opt-in-telemetry.md) - opt-in debug telemetry and its privacy boundary
* [ADR-0009](adr-0009-zero-admin-onboarding-and-pairing.md) - Onboarding:
  account-free device pairing through signed invitations, with an explicit operator boundary
