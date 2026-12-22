---
name: improve-harness
description: Improve Plaza's repository-specific agent harness, including agent instructions, skills, workflow automation, and Codex or other harness permissions and sandbox configuration. Use when asked to change how agents work in this repository or diagnose a harness-specific obstacle.
---
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Improve the Plaza agent harness

Use this skill when a user asks to change agent behavior or remove friction in Plaza's agent
workflow. Work from the requested outcome, including the named harnesses and the scope of the
authorization. Follow `AGENTS.md` and [implement-change](../implement-change/SKILL.md) for tickets, checks and delivery.

1. Inspect the relevant current instructions, skills, scripts, configuration, available tools,
   and existing tickets. Identify the actual execution surface (for example Codex CLI, app,
   cloud, or another harness), its active project and user configuration, and any managed policy
   where observable. Do not assume settings for one harness or environment apply to another.
2. Verify the route you can actually use before relying on it. A plugin appearing in a catalog or
   a connected account appearing in settings does not prove the connector is callable or enabled.
   If a connector reports that it is disabled by policy or requires an unavailable reconnect,
   stop retrying it and use an available authenticated CLI or another supported route. For
   GitHub, use `gh` when installed and authenticated; run it in an execution context with the
   network access the operation needs. Check authentication without exposing credentials, then
   verify that the requested operation succeeded through the same route.
3. Separate behavior guidance from enforcement and access: `AGENTS.md` and skills communicate
   instructions; harness settings, sandbox and network policy, credentials, and remote service
   rules control what can actually run. Trace a reported denial to the layer and action that
   caused it before proposing a fix. Check current primary documentation for harness-specific
   configuration and precedence; do not guess configuration keys or claim a setting works
   without testing it.
4. Choose the narrowest repository-scoped changes that achieve the requested behavior. Preserve
   the user's explicit authorization and existing settings. Do not silently widen global,
   organization, host, or account permissions; make the repository changes that are authorized,
   and explain separately any remaining settings that only the user or an administrator can
   change. A repository instruction or an approval policy cannot override a sandbox, managed
   policy, credential scope, or remote branch rule. Disabling prompts alone does not grant access.
5. Make the workflow discoverable to the harnesses in scope. `skills/` is the source of truth;
   `.claude/skills/`, `.opencode/skills/` and `.agents/skills/` hold relative symlinks to each
   skill folder, and `CLAUDE.md` is a pointer to `AGENTS.md`. Update `skills/README.md`. Keep instructions actionable and avoid
   duplicating durable rules across files. Update the affected docs when required.
6. Verify the actual requested path where feasible, including permitted operations and relevant
   boundaries, using isolated test resources. Check both that intended actions succeed and that
   a restriction remains effective when the request includes one. Do not execute a forbidden
   action against a live target to test it. Run `scripts/check` and any harness-specific
   validation. Report the tested environment, outcomes, remaining blockers, and exact steps for
   any settings outside the repository; do not claim that untested harnesses are configured.
