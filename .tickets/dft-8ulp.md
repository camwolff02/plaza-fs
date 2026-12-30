---
id: dft-8ulp
status: open
deps: []
links: []
created: 2026-12-30T00:26:09Z
type: feature
priority: 4
assignee: Cameron Wolff
tags: [idea, network, relay, cache, proxy]
reqs: [REQ-NET-002]
---
# Support proxies, relays and caching once the core is settled

Owner idea (2026-12-29): "add a ticket in the future to support proxies, relays, and caching, once plaza is more figured out." Today Plaza uses iroh relays that forward only ciphertext and can be configured or disabled (REQ-NET-002, ADR-0021); a node syncs only versions it got from the device that made them (rr-1dj9); storage-only replica targets are designed but not built (ADR-0006, docs/research/composable-encrypted-remote-backup.md). Questions for later: (1) running Plaza behind an HTTP or SOCKS proxy, and what transport that needs given QUIC over UDP; (2) self-hosted and community relays, and choosing among them; (3) caching nodes that hold encrypted blocks for others, close to readers, without read access (relation to the store grant); (4) caching for on-demand folders (REQ-RMT-001) and WebDAV reads; (5) what each adds to the metadata a relay or cache can see (pf-3zq6).

## Acceptance Criteria

A plan names the proxy, relay and cache roles Plaza supports, what each can see, and the requirements they add

