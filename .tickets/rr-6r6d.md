---
id: rr-6r6d
status: open
deps: []
links: []
created: 2026-12-23T03:07:04Z
type: bug
priority: 2
assignee: Cameron Wolff
parent: rr-mtaw
tags: [node]
---
# Resend ClusterConfig when a grant expires

When a grant passes its expires_at, the peer is not told; the next ClusterConfig is sent only on reconnect. Source: plaza-node integration report, 2026-12-22.

