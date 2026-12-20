---
id: po-imjx
status: closed
deps: []
links: []
created: 2026-12-20T09:02:50Z
type: bug
priority: 1
assignee: cam
tags: [dev, updates, security]
---
# Enforce development update size limits while streaming downloads

The development-channel download helper currently buffers the entire response before checking its size cap. Stream response chunks and stop as soon as the configured limit is exceeded, with a test for unknown-length responses.

## Acceptance Criteria

Oversized streamed responses are rejected before the full body is buffered; within-limit responses still succeed; the feature gate passes.


## Notes

**2026-12-20T09:55:00Z**

2026-12-20 final verification: streamed unknown-length oversized response test passes; all 54 dev-channel+otel-export tests and full repository gate pass.
