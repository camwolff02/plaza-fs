---
name: tickets
description: Add, report on, update, or list project tickets and the kanban board. Use when the user asks to add a ticket, track an idea, plan a feature, ask for the status of a ticket, update, start, close, or reprioritise one, or see what is open.
---
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

Tickets are `tk` markdown files in `.tickets/`, driven through `scripts/tk` and `scripts/board`
(see [docs/tickets.md](../../docs/tickets.md); lifecycle in [docs/process/lifecycle.md](../../docs/process/lifecycle.md)). Run everything from the repo root. Ids look
like `pf-x14i`; partial ids work.

## Every request

This applies to any request in this repo, not only ticket-flavoured ones. Before acting,
search for tickets that cover it (`scripts/tk ls | grep -i <word>`, `scripts/board`) and name
them in your reply. Create a ticket for any part of the work none covers (one per change). Do
not do untracked work.

## Add a ticket

Ask for nothing you can infer. Pick the kind from what the user said:

- **Plan to implement now** ("add a ticket for X and do it", "plan X"): create it, then
  `scripts/tk start <id>`, then do the work.
  `scripts/tk create "Title" -t feature|bug|task|chore|research -p 2 --tags a,b -d "detail" --acceptance "done when"`
  Name the requirements it serves in a `reqs:` front-matter line, for example
  `reqs: [REQ-SYN-002]`, or write in the body why none applies.
- **Unplanned idea** ("track this idea", "remember to look at X"): create it with
  `-p 4 --tags idea`, do NOT start it, do not begin the work.
- Multi-ticket work: create an `-t epic`, children with `--parent <epic>`, ordering with
  `scripts/tk dep <id> <depends-on-id>`.
- Search first (`scripts/tk ls | grep -i <word>`) so you do not create a duplicate. If one
  exists, update it instead.

## Report status

`scripts/tk show <id>` (status, priority, tags, dependencies, notes). If the user gives a
title or topic, find the id with `scripts/tk ls` (lists every status) and grep. Answer in a
sentence or two: column, blockers (`scripts/tk blocked`), latest note. For "what is open /
what's next" use `scripts/board` and `scripts/tk ready`, and summarise rather than pasting
everything.

## Update

- Column moves: `scripts/tk start|close|reopen <id>`.
- Progress or findings: `scripts/tk add-note <id> "text"`.
- Priority, tags, title, type: edit the ticket's frontmatter in `.tickets/<id>.md` directly
  (do not use `tk edit`, it needs an interactive editor). Keep the frontmatter valid YAML.
- A code follow-up you will not do now gets a ticket and a `TODO(pf-xxxx)` comment.

## Reqs, decisions and evidence

A ticket body has `## Summary`, `## Acceptance`, `## Decisions` and `## Evidence`
(see [docs/tickets.md](../../docs/tickets.md)).

- Evidence row per requirement: `| REQ-ID | command or reviewer | result | commit | who, grade |`.
  Add it with `scripts/tk add-note <id> "..."`.
- A check you could not run: `NOT VERIFIED: REQ-ID: <reason>`.
- Decisions: one row per choice nobody asked for, or `NO AGENT DECISIONS: <why>`.
- Close a ticket with `scripts/tk close <id>`. A closed ticket is never hand-edited. To
  retire a ticket, add a note with the reason, then close it.

## Syncing

Tickets sync through git. After changing tickets, tell the user which `.tickets/` files
changed. Follow the working loop in `AGENTS.md` and [implement-change](../implement-change/SKILL.md).
