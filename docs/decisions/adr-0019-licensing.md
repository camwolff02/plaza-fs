<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# ADR-0019: Licensing

Status: accepted. Date: 2026-12-22. Decided by: project owner.

## Context

The code and the specs have different reuse needs.

## Decision

- Code is AGPL-3.0-only.
- Specs and docs are CC-BY-4.0, so other implementations can reuse the text.
- Every source file starts with an SPDX line. `scripts/lint-text` checks it.
- A contribution is licensed under the same terms as the files it changes. No contributor agreement is required.

## Consequences

- A hosted fork must publish its changes.
- A dependency must be compatible with AGPL-3.0-only.

Serves: REQ-PRJ-005
