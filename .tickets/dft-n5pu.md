---
id: dft-n5pu
status: open
deps: [dft-abhx]
links: []
created: 2026-12-30T00:26:09Z
type: research
priority: 3
assignee: Cameron Wolff
parent: dft-vlgf
tags: [research, contacts, carddav, apps, idea]
---
# Research contacts support in Plaza based on CardDAV and vCard, evaluating Radicale v3

Owner goal (2026-12-29): "Contacts support in Plaza, likely built using or based on the CardDav standard. Look into Radicale v3." Sources: CardDAV, RFC 6352 (https://www.rfc-editor.org/rfc/rfc6352); vCard, RFC 6350 (https://www.rfc-editor.org/rfc/rfc6350); Radicale v3 (https://radicale.org/v3.html): supports CardDAV, cites RFC 6352 for strict PUT preconditions, stores data on the filesystem, GPLv3. Questions: (1) one .vcf per contact in a Plaza folder, and how two devices editing one card behave (conflict copy or field merge); (2) how a contact relates to a persona: may a card carry a persona id and invitation, and what must never be published automatically (the social graph stays private); (3) shared address books through folder roles; (4) client compatibility for Apple Contacts, Thunderbird and DAVx5; (5) whether Radicale runs unmodified over a synced folder (its docs do not say; test it). Analysis: contacts are small, rarely edited files, so the open question is identity linkage, not storage. Do not conflate a contact card with a trust attestation (pf-cwxr). Shares the Radicale experiment with the calendar ticket.

## Acceptance Criteria

A cited research concept gives the file layout, the persona-linkage rule, the Radicale-over-synced-folder result and a build-versus-reuse recommendation for contacts


## Notes

**2026-12-30T00:26:48Z**

No requirement covers this yet; the research may propose fluid requirements. Run after the WebDAV mapping in parent dft-vlgf.
