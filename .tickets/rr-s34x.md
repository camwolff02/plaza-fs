---
id: rr-s34x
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
# Validate URLs in config and bound stored address hints

config.rs accepts loosely formed relay and discovery URLs; store_hints address lists grow without bound; local discovery can still run after Net::close. Source: fix round after the independent review, 2026-12-22.

