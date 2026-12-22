<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Specification, verification and process (PRJ)

## REQ-PRJ-001: Open specification
- Statement: Every message a Plaza implementation must send or accept is specified in spec/, with the wire schema in spec/proto/plaza.proto and test vectors in spec/vectors/.
- Source: Project owner, initial MVP brief, 2026-12-22 ("shipped as both a spec ... and a reference rust implementation").
- Durability: accepted
- Verify: inspection, test
- Status: implemented

## REQ-PRJ-002: Formally verified core
- Statement: The decision functions in plaza-core are proved with Verus in CI, and a failing proof fails the gate.
- Source: Project owner, initial MVP brief, 2026-12-22 ("formally verify this for the MVP, likely using verus").
- Durability: accepted
- Verify: proof
- Status: implemented

## REQ-PRJ-003: Traceability
- Statement: Every implemented requirement is cited by at least one code site and one test or proof, and the gate fails otherwise.
- Source: Project owner, initial MVP brief, 2026-12-22 ("traceability from requirements to design to implementation to testing").
- Durability: accepted
- Verify: test
- Status: implemented

## REQ-PRJ-004: Multi-node tests in CI
- Statement: CI runs multi-node scenarios with real daemon processes on every change, on Linux and macOS, and container scenarios on Linux.
- Source: Project owner, initial MVP brief, 2026-12-22 (multi-machine simulated testing in CI).
- Durability: accepted
- Verify: test
- Status: implemented

## REQ-PRJ-005: Licensing
- Statement: Code is AGPL-3.0-only and specifications and docs are CC-BY-4.0, declared by an SPDX line in every source file.
- Source: Project owner, initial MVP brief, 2026-12-22, answer 2026-12-22 ("AGPL-3.0-only, specs CC-BY-4.0").
- Durability: accepted
- Verify: test
- Status: implemented
