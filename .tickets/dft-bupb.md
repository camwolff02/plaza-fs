---
id: dft-bupb
status: open
deps: []
links: []
created: 2026-12-30T00:29:19Z
type: bug
priority: 2
assignee: Cameron Wolff
tags: [network, relay, privacy, docs]
reqs: [REQ-NET-002, REQ-FLT-004]
---
# Reconcile the built-in default relays with ADR-0021 and REQ-FLT-004

The default config sets relay = "default" (crates/plaza-node/src/config.rs RelaySetting::builtin), which maps to iroh RelayMode::Default (crates/plaza-net/src/net.rs), so a new node uses the public iroh relays. ADR-0021 says relays are visible in the config and can be disabled, and its Consequences say a user behind a hard NAT needs a relay the user configures; REQ-FLT-004 says a node contacts only the relays named in its config file; AGENTS.md says do not add default servers. The README already documents relay = "default". Decide which is intended and make the ADR, the requirement, AGENTS.md and the code agree. Found by the adversarial review of PR #18, 2026-12-29.

## Acceptance Criteria

ADR-0021, REQ-FLT-004, AGENTS.md, the README and the default config state the same relay default, and the existing config test pins the decided default

