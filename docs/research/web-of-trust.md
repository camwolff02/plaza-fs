---
type: Research Finding
title: "OpenPGP Web of Trust and local trust policy"
description: "What OpenPGP's certification and delegation records can contribute to Plaza's locally evaluated trust attestations."
tags: [research, trust, identity, openpgp]
status: draft
generated: { by: codex/gpt-6, at: "2026-12-22T01:45:34Z" }
stale_after: "2027-06-22T01:45:34Z"
sources:
  - id: openpgp-rfc
    resource: https://www.rfc-editor.org/rfc/rfc9580.html
    title: "RFC 9580: OpenPGP"
  - id: openpgp-dev
    resource: https://openpgp.dev/book/signing_components.html
    title: "OpenPGP for application developers: Signatures on components"
  - id: wikipedia-wot
    resource: https://en.wikipedia.org/wiki/Web_of_trust
    title: "Web of trust"
---

# Summary

OpenPGP supports identity certifications and trust signatures that can express trusted introducers and delegation depth.[^openpgp-rfc]
The OpenPGP format defines records used for Web of Trust calculations, but does not specify a single required algorithm for calculating trust.[^openpgp-dev]
The Web of Trust concept therefore combines key certifications with user-selected judgments about which introducers to trust, rather than providing one universal trust score.[^openpgp-dev][^wikipedia-wot]

# Details

OpenPGP defines trust-signature fields for delegation depth and amount, alongside revocable certification signatures.[^openpgp-rfc]
OpenPGP developer guidance describes local implementations evaluating certification paths and notes that trust calculations are not specified exactly by the RFC.[^openpgp-dev]

# Implications for Plaza FS

Analysis: Reuse the separation between portable signed claims and local evaluation policy. A Plaza attestation could state a scoped claim about a key, with expiry and revocation, while each client decides which issuers and paths it accepts. Do not turn path length or endorsements into a global person score.

Analysis: The existing scoped-capability model must remain the authority for access. Trust assertions may guide display or invitation decisions but must never silently grant file access, membership, or discovery visibility.

# See also

* [File-first data, local trust, agent context, and streams](file-first-trust-agent-search-and-streams.md) - proposed attestation boundary.

[^openpgp-rfc]: "RFC 9580: OpenPGP", <https://www.rfc-editor.org/rfc/rfc9580.html>
[^openpgp-dev]: "OpenPGP for application developers: Signatures on components", <https://openpgp.dev/book/signing_components.html>
[^wikipedia-wot]: "Web of trust", <https://en.wikipedia.org/wiki/Web_of_trust>
