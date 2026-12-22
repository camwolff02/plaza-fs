---
id: pf-cwxr
status: open
deps: []
links: []
created: 2026-12-17T01:18:50Z
type: research
priority: 3
assignee: cam
tags: [trust, identity, privacy]
---
# Research and specify scoped trust attestations

Threat-model signed, locally evaluated relationship attestations and evaluate DID/VC interoperability without adding a global identity, trust score, or discovery service to Plaza FS.

## Acceptance Criteria

A cited threat-model finding and a proposed local policy boundary say whether a typed attestation record is justified.


## Notes

**2026-12-22T01:45:28Z**

This research should include OpenPGP Web of Trust and its protocol-linked certification/delegation model, while keeping policy local and scoped.

**2026-12-22T01:47:59Z**

Draft concept added: docs/research/web-of-trust.md. Research gate passed OKF; full scripts/check has two Iroh socket-bind test failures in this environment.
