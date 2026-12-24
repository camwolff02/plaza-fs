<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# ADR-0018: Test tiers and Colima

Status: accepted. Date: 2026-12-22. Decided by: project owner.

## Context

Plaza is a network system, so unit tests alone miss most failures. Each tier must be cheap enough to run often.

## Decision

- Tier 1: proofs (Verus). Tier 2: unit and property tests.
- Tier 3: cluster tests that start real `plazad` processes on loopback. They run on Linux and macOS CI.
- Tier 4: container scenarios with `docker compose` (`scripts/e2e-compose`). They cover NAT, relays and partitions.
- Colima is the standard local container runtime (owner decision 2026-12-22). CI uses Docker.

## Consequences

- A developer on a Mac runs `colima start` once, then every tier.
- A failure in a container scenario must leave logs that an agent can read.
- Tier 4 is slower and runs in the full gate only.

Serves: REQ-PRJ-004
