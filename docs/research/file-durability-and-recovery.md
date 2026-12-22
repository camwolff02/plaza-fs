---
type: Research Finding
title: "File durability posture and recovery evidence"
description: "How Plaza can describe per-file backup posture and restore readiness using explicit policies and observed replica evidence."
tags: [research, backup, recovery, replicas]
status: draft
generated: { by: codex/gpt-6, at: "2026-12-22T01:45:34Z" }
stale_after: "2027-06-22T01:45:34Z"
sources:
  - id: cisa-backup
    resource: https://www.cisa.gov/sites/default/files/publications/data_backup_options.pdf
    title: "Data Backup Options"
  - id: restic-design
    resource: https://restic.readthedocs.io/en/v0.18.0/design.html
    title: "restic design and threat model"
  - id: plaza-remote-backup
    resource: composable-encrypted-remote-backup.md
    title: "Composable encrypted remote backup targets"
---

# Summary

CISA describes 3-2-1 as three copies, two media types, and one off-site copy, while its source does not establish 3-2-1-1-0 as a universal standard.[^cisa-backup]
restic notes that a storage writer can delete or manipulate backup data, so encryption and integrity checks do not alone guarantee availability or recovery.[^restic-design]
Plaza's existing remote-backup research says a replica receipt records acceptance at a point in time and does not prove continued retention or successful restoration.[^plaza-remote-backup]

# Details

The CISA 3-2-1 description counts the primary copy as one of three and calls for two backups on two media types, with one stored off-site.[^cisa-backup]
The mnemonic 3-2-1-1-0 is commonly used in more prescriptive backup discussions, but the reviewed CISA guidance supports 3-2-1 and does not define that extended mnemonic.[^cisa-backup]
Analysis: The mnemonic should be treated as a policy checklist, not a numeric durability guarantee: medium independence, failure domains, retention, and actual restore tests change the real risk.

# Implications for Plaza FS

Analysis: Prefer the user-facing term **durability posture** or **recovery readiness** over a purported per-file probability of safety. Store the desired policy separately from evidence: replica targets and failure domains, last successful inventory or challenge, reachability (online, offline, unknown), age, integrity verification, and last restore test.

Analysis: A status view can report which policy conditions are met and why, while keeping observations time-stamped and scoped. A device being offline is not necessarily a failed backup; it is a temporarily unverified copy. A green status must not imply guaranteed survival.

Analysis: Built-in version history can use immutable encrypted objects and manifests, while restore operations remain explicit and testable. A storage-only peer should not gain plaintext access. A user should be able to add a target and see which policy conditions that target improves.

Analysis: Candidate actionable work after research is to define the policy and evidence schema, add inventory freshness/reachability reporting, and prototype a restore drill. Avoid putting volatile online state into immutable file metadata; represent it as signed, expiring observations associated with the file's replica set.

# See also

* [Composable encrypted remote backup targets](composable-encrypted-remote-backup.md) - storage grants, receipts, retention, and restore boundaries.

[^cisa-backup]: "Data Backup Options", <https://www.cisa.gov/sites/default/files/publications/data_backup_options.pdf>
[^restic-design]: "restic design and threat model", <https://restic.readthedocs.io/en/v0.18.0/design.html>
[^plaza-remote-backup]: "Composable encrypted remote backup targets", <composable-encrypted-remote-backup.md>
