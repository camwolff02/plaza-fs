---
id: fdo-f3iu
status: open
deps: [fdo-5mq8, fdo-hsqu, fdo-gf6x]
links: []
created: 2026-12-30T00:11:15Z
type: feature
priority: 1
assignee: Cameron Wolff
parent: fdo-yx96
tags: [devex, docs, devenv]
---
# Developer path through devenv with one help command and next steps

Project owner, 2026-12-29: before 'What it does', the README says exactly how to install as a developer and as a user. Development always runs in devenv. One command lists every option (devenv scripts and plaza CLI), and every developer command prints what to do next.

## Acceptance Criteria

README opens with developer and user install sections; plaza-help lists every devenv command and the plaza and plazad subcommands; each devenv command and plazad init print a next step; docs/development-environment.md agrees with the README

