<!-- SPDX-License-Identifier: CC-BY-4.0 -->
---
type: Decision
title: "ADR-0009: Zero-admin onboarding and pairing"
description: "Onboarding pairs devices through an out-of-band signed invitation without accounts, domains, or operator infrastructure."
tags: [decision, onboarding, pairing, identity, privacy]
status: draft
generated: { by: codex/gpt-6.1-terra, at: "2026-12-22T08:00:00Z" }
sources:
  - id: srs
    resource: ../requirements/srs.md
    title: "Software Requirements Specification: Plaza FS"
  - id: governance
    resource: adr-0006-scoped-capabilities-and-replica-targets.md
    title: "ADR-0006: Scoped capabilities and encrypted replica targets"
  - id: mvp
    resource: adr-0007-two-peer-folder-sync-mvp.md
    title: "ADR-0007: Two-peer encrypted folder-sync MVP"
---

# ADR-0009: Zero-admin onboarding and pairing

Status: draft. Date: 2026-12-22. Decision-makers: project owner and implementation team.

## Context and problem

Installing typical self-hosted sync infrastructure demands operator setup: domains, TLS
certificates, reverse proxies, containers, or a mesh VPN. The product goal in the SRS is a
system a non-expert can install on one device and extend to another without any of that
administrative work.[^srs] The SRS already assumes users verify a device or sharing
invitation before granting access, and that relays are connectivity helpers, never
authorities.[^srs]

The two-peer MVP requires the exchanging of node addresses out of band and a manual
allowlist.[^mvp] The desktop UI guides users through exchanging and adding addresses on both
devices, and stores paired addresses locally. Invitation import and QR scanning remain future
work. This decision specifies the intended flow and the boundaries between the default
zero-admin path and the operator-controlled path.

## Decision outcome

### Onboarding flow

The default onboarding sequence is:

1. Install the application. The app creates a local device identity and a default local
   space on first launch. No account, e-mail address, or phone number is requested.
2. The owner creates or selects a space and chooses "add device" or "share".
3. The sender produces a self-contained signed invitation object (the SRS already requires
   this opaque signed artifact independently of presentation, requirement
   PF-FR-010).[^srs]
4. The invitation travels out of band: displayed as a QR code for a camera on the same
   physical scene, or copied as a link/text token over any channel the user already trusts.
5. The receiving device imports the invitation, shows the human-readable sender identity
   and scope, and asks for explicit consent before contacting anyone.
6. On acceptance, the receiver exchanges its own device identity and connectivity
   information with the sender over the transport channel; the grant encoded in the
   invitation is then bound to that verified peer identity, following the transport-binding
   rule of PF-SR-001.[^srs]
7. Both devices display the pairing persistently, with an explicit remove action that
   revokes future authority (epoch advancement under ADR-0006 semantics).[^governance]

### Identity and verification

The device identity is the transport keypair already selected in ADR-0005 and ADR-0007; the
invitation flow adds no second identity system. Verification in step 5 is human judgment
aided by the app: the receiver sees a short fingerprint of the sender identity and the
requested scope before accepting. The system never treats possession of an invitation token
alone as authority; the grant binds to the cryptographic peer identity presented during the
authenticated handshake, so a forwarded token cannot confer access by itself.

### Connectivity without administration

Default connectivity uses the transport's built-in relay and discovery, which observes
connection metadata only and receives no content keys (PF-SR-003).[^srs] No domain, port
forward, proxy, container, or VPN is required. Direct connections are preferred when NAT
traversal succeeds (PF-NR-002).[^srs]

### Operator boundary (explicitly optional)

Everything an administrator may want stays available but out of the default flow: hosting
relay or discovery infrastructure (PF-NR-003), pinning endpoints, inspecting path state
(PF-NR-004), and pre-provisioning grants by script. The zero-admin path must not depend on
any of these being configured; the operator path must not require touching the onboarding
UI.

### Recovery

Device loss is handled at the level of capabilities, not accounts: a replacement device is
paired with a fresh invitation from a surviving member, and the lost device's authority is
removed with the standard revocation flow. Because there is no account, recovery from the
loss of every device is out of scope for onboarding; encrypted remote backup targets
(ADR-0006) are the durable-copy story.[^governance]

## Consequences

* A new user reaches a syncing pair of devices with no infrastructure beyond the two
  devices and whatever relay the transport ships with.
* The invitation object, not the UI, is the normative artifact; QR, link, and text token
  are renderings of it, keeping the CLI capable of the same flow.
* Consent and fingerprint display become UI requirements that gate shipping, not polish.
* Token-forwarding resistance rests on identity binding at handshake time; the protocol
  review for PF-FR-010 must confirm the grant binds to the imported peer identity and not
  to the token bearer.
* Multi-device-per-person onboarding (adding a second device to one's own space) follows
  the identical flow and needs no separate mechanism.

[^srs]: [Software Requirements Specification: Plaza FS](../requirements/srs.md)
[^governance]: [ADR-0006: Scoped capabilities and encrypted replica targets](adr-0006-scoped-capabilities-and-replica-targets.md)
[^mvp]: [ADR-0007: Two-peer encrypted folder-sync MVP](adr-0007-two-peer-folder-sync-mvp.md)
