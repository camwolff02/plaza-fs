---
id: dft-vlgf
status: open
deps: []
links: []
created: 2026-12-30T00:26:08Z
type: epic
priority: 2
assignee: Cameron Wolff
tags: [research, webdav, interoperability, architecture]
reqs: [REQ-RMT-002, REQ-RMT-003]
---
# Research what Plaza can learn from WebDAV and its extensions as a writable, collaborative web

Owner goal (2026-12-29): "Plaza, and its features built on top, may be best thought of as a modern version of WebDAV, and applications on plaza like extensions to WebDAV ... complete the original vision of the web as a writeable, collaborative, medium." Read the WebDAV core and extension family and record, for each, what Plaza should adopt, adapt or avoid: RFC 4918 (properties, collections, COPY/MOVE, locking; https://www.rfc-editor.org/rfc/rfc4918), RFC 3253 DeltaV versioning (https://www.rfc-editor.org/rfc/rfc3253), RFC 3744 ACL (https://www.rfc-editor.org/rfc/rfc3744), RFC 6578 sync-collection, which returns only members added, changed or removed since an opaque sync-token (https://www.rfc-editor.org/rfc/rfc6578), and the app-level extensions CalDAV (RFC 4791) and CardDAV (RFC 6352). Questions: (1) which WebDAV property, lock and ACL ideas map onto folder roles, write leases and version heads, and which conflict with them; (2) whether versions and conflict copies should be exposed as DeltaV-style history or kept out of the DAV view; (3) whether index exchange can back a sync-collection REPORT so DAV clients sync incrementally; (4) what the /dav/{id}/ gateway (spec/control-v1.md section 3) lacks versus RFC 4918 class 1 and 2 (directory MOVE, rr-w9nh; real locks, rr-7sa8); (5) what a Plaza app must provide to behave as a DAV-style extension (a document type, a sharing model, a sync report), and how that relates to pf-x5px and pf-mijh. Analysis: Plaza is peer to peer, offline-first and multi-writer, unlike WebDAV, so the useful output is a mapping table, not a plan to become a DAV server. Links: rr-7sa8, rr-w9nh, pf-x5px, pf-dymz, pf-ay31 (closed).

## Acceptance Criteria

Child dft-w9a0 delivers the mapping. A cited research concept in docs/research/ maps each WebDAV core feature and extension to adopt, adapt or avoid for Plaza, answers questions 1 to 5, and lists justified follow-on tickets

