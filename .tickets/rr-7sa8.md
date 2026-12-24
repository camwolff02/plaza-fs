---
id: rr-7sa8
status: open
deps: []
links: []
created: 2026-12-23T02:10:16Z
type: feature
priority: 2
assignee: Cameron Wolff
parent: rr-mtaw
tags: [remote]
---
# Tie WebDAV LOCK to write leases

The MVP gateway uses an in-memory DAV lock system so Finder mounts read-write. Map a DAV LOCK on a leased folder to a lease request, and UNLOCK to release. Also document Windows WebClient limits (deprecated, refuses Basic over http by default, 50 MB cap). Source: FUSE and Seafile research survey, 2026-12-22.

