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


## Notes

**2026-12-15T05:48:39Z**

2026-12-14 diagnosis: OpenCode 2.5.1 config declares no limit.context, limit.input, or limit.output for qwen/qwen3.8-27b. OpenCode docs state explicit limits should match server values, and compaction uses the input limit capped by context. Log records a background compaction attempt that failed with compaction.unavailable/Nothing to compact yet. The configured LM Studio endpoint http://192.168.4.74:1234/v1 was unreachable, so its actual context_length and a safe config value remain unverified; do not change configuration until it is reachable.
