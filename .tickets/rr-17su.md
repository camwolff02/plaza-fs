---
id: rr-17su
status: open
deps: []
links: []
created: 2026-12-23T05:07:56Z
type: bug
priority: 2
assignee: Cameron Wolff
parent: rr-mtaw
tags: [node]
---
# Persist supervisor probation across a supervisor kill

If the supervisor itself is killed (SIGKILL) during the health probation, the probation state is lost and the unproven release stays installed. Source: fix round after the independent review, 2026-12-22.

