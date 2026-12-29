---
id: pf-glkg
status: open
deps: []
links: []
created: 2026-12-17T01:18:59Z
type: feature
priority: 3
assignee: cam
tags: [streams, extensions, privacy]
---
# Specify a capability-scoped Plaza stream extension

Specify a transport-independent live-stream extension above Plaza FS: signed publisher, scope, track metadata, lifetime, recording policy, and plug-in transforms. Keep media, devices, codecs, and discovery out of the trusted filesystem core.

## Acceptance Criteria

A stream-extension design states its object model, authorization, recording transform, and a MoQT experiment boundary.


## Notes

**2026-12-29T23:27:27Z**

Messaging on Plaza is tracked in dc-ib5b; it cites the iroh chat example (https://docs.iroh.computer/examples/chat), which carries chat over iroh-gossip topics. A stream extension and a gossip room are two candidate transports for it.
