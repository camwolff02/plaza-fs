---
id: pf-rpx4
status: closed
deps: []
links: []
created: 2026-12-15T07:26:40Z
type: feature
priority: 1
assignee: cam
tags: [prototype, rust, linux]
---
# Prototype Linux Rust core and local API

Replace the placeholder library with a tested Linux-first core prototype that models repositories, file versions, permissions, and local API operations.

## Acceptance Criteria

The crate exposes documented core APIs with error handling and tested repository/version/authorization behavior.


## Notes

**2026-12-15T07:35:19Z**

Replaced placeholder with tested frontend-independent Rust core model: repositories, immutable versions and heads, owner/viewer invitations and authorization, copy reads, and backup snapshots. Gate passed with four tests.
