---
id: pf-41uh
status: open
deps: []
links: []
created: 2026-12-15T05:43:17Z
type: bug
priority: 1
assignee: cam
tags: [opencode, lmstudio, compaction]
---
# Diagnose and correct OpenCode LM Studio compaction limits

Compare the LM Studio served context window with OpenCode limits, diagnose repeated compaction, and configure safe matching limits once the server is reachable.

## Acceptance Criteria

The documented comparison identifies actual server and client limits; OpenCode is configured to match the served limit; the gate passes.

