---
id: dft-yf1r
status: open
deps: [dft-abhx]
links: []
created: 2026-12-30T00:26:09Z
type: research
priority: 3
assignee: Cameron Wolff
parent: dft-vlgf
tags: [research, calendar, caldav, apps, idea]
---
# Research calendar and to-do support in Plaza based on CalDAV and iCalendar

Owner goal (2026-12-29): "Calendars and To-Do list support in Plaza, likely built using or based on the CalDAV standard." Sources: CalDAV, RFC 4791 (https://www.rfc-editor.org/rfc/rfc4791); iCalendar, RFC 5545 (https://www.rfc-editor.org/rfc/rfc5545); sync-collection, RFC 6578 (https://www.rfc-editor.org/rfc/rfc6578). Radicale v3 supports CalDAV for calendars and to-do lists and "Stores all data on the file system in a simple folder structure" (https://radicale.org/v3.html), which suggests a calendar can be a Plaza folder of .ics files. Radicale is GPLv3 (same page); Plaza code is AGPL-3.0-only, so state whether embedding, bundling or running it as a separate process is license-compatible. Questions: (1) one .ics file per event or task, or one per calendar, and how each behaves under conflict copies; (2) whether concurrent edits to one event can merge or need a lease; (3) how CalDAV scheduling (invites, free-busy) maps to personas and roles; (4) whether the DAV gateway can serve CalDAV directly or an app owns the projection (index, recurrence expansion), per docs/research/ui-platform-observability-and-file-first-apps.md; (5) which clients must work (Apple, Thunderbird, DAVx5). Analysis: Radicale docs say multifilesystem_nolock "Must only be used with a single process", so running Radicale over a folder that sync writes underneath needs testing. Not yet verified: Radicale item file layout. Links: rr-7sa8, pf-x5px, pf-dymz.

## Acceptance Criteria

A cited research concept recommends a file layout, a sync and conflict approach and build-versus-reuse for calendars and to-dos, with the Radicale-over-synced-folder experiment and the license verdict recorded


## Notes

**2026-12-30T00:26:47Z**

No requirement covers this yet; the research may propose fluid requirements. Run after the WebDAV mapping in parent dft-vlgf.
