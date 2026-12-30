---
id: fdo-ljfk
status: open
deps: []
links: []
created: 2026-12-30T00:40:31Z
type: bug
priority: 3
assignee: Cameron Wolff
tags: [control-api, desktop]
reqs: [REQ-API-002]
---
# Send CORS headers on Control API 401 and 403 responses

A 401 or 403 from the Control API carries no Access-Control-Allow-Origin, so the desktop UI sees a token error as a network failure and shows 'Plaza is not reachable'. Responses also send no Vary: Origin. Found by the fdo-gf6x review, 2026-12-29.

## Acceptance Criteria

A rejected request from an allowed origin returns its status with Access-Control-Allow-Origin and Vary: Origin, and the UI shows the real error; a test covers it

