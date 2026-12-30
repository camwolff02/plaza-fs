---
id: fdo-lgf9
status: open
deps: []
links: []
created: 2026-12-30T00:40:32Z
type: chore
priority: 4
assignee: Cameron Wolff
tags: [control-api]
reqs: [REQ-API-002]
---
# Split crates/plaza-node/src/control.rs under 800 lines

control.rs is over 998 lines; engineering-rules.md asks for files under about 800. Found by the fdo-gf6x review, 2026-12-29.

## Acceptance Criteria

control.rs and any new modules are each under 800 lines; behaviour and tests unchanged

