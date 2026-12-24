<!-- SPDX-License-Identifier: CC-BY-4.0 -->
---
type: Decision
title: "ADR-0004: Privacy: the codex CLI boundary"
description: "What may and may not be routed through the codex CLI, and why it is reserved for public, non-sensitive work."
tags: [decision, adr, privacy, agents]
status: stable
generated: { by: opencode/qwen3.8-27b, at: "2026-12-14T21:30:00Z" }
---

# ADR-0004: Privacy: the `codex` CLI boundary

Status: accepted. Date: 2026-12-14. Decision-makers: project owner (stated in the
founding request, not yet re-reviewed).

## Context and problem

The `codex` CLI is available and useful, but it routes prompts and files to OpenAI
models. Plaza FS is a privacy-sensitive product by purpose (it stores people's files),
and its working context can include personal data, credentials, or sensitive project
context that must not leave the machine.

## Decision drivers

* No personal data, credentials, or sensitive project context may be sent to a third
  party model.
* The rule must be simple enough to apply under time pressure: a clear boundary, not a
  case-by-case judgment.
* The other harnesses (opencode, local models) are permitted to see the full context, so
  the boundary is specific to the `codex` CLI.

## Considered options

* Ban the `codex` CLI entirely
* Allow it only for public, non-sensitive work
* Allow it for everything, with a human review of what is sent

## Decision outcome

Chosen option: the `codex` CLI is reserved for public, non-sensitive work (for example,
reviewing the structure of a public repo, or summarizing material that is already
public). Sensitive research and any work touching personal data or credentials is done
in-session with local tools. The rule is stated in `AGENTS.md` as a hard rule.

## Consequences

* Agents must classify the work before delegating it to `codex`; when in doubt, do not
  delegate.
* The final review pass of this bootstrap is framed on non-sensitive content only.
* The rule is easy to audit: anything that reached a third party model should be
  public-safe on its face.
* Cost: some work that `codex` could do is done by other means; that cost is accepted.
