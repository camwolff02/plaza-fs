<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Security policy

## Report a vulnerability

Report it privately through GitHub security advisories on this repository: open the
Security tab, then "Report a vulnerability". Do not open a public issue or pull request for
it. Include the version or commit, steps to reproduce, and the impact you see.

We aim to acknowledge a report within 7 days and to tell you what we plan within 30 days.
We will credit you in the advisory if you want.

## Scope

In scope:

- The protocol in `spec/` and its reference implementation in `crates/`: identity,
  signatures, the access-control log, write leases, transport, discovery and the fleet
  update path.
- The Control API and the desktop app in `apps/`.
- Anything that lets a peer read, write or delete data it has no role for, or that breaks
  signature or rollback checks.

Out of scope:

- Attacks that need control of the user's own device or its state directory.
- Denial of service by a peer that the owner already trusts.
- Third-party services that a user chose to configure, such as a relay.

## Bounty

There is no bug bounty.
