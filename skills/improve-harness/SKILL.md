---
name: improve-harness
description: Improve Plaza's repository-specific agent harness, including agent instructions, skills, workflow automation, and Codex or other harness permissions and sandbox configuration. Use when asked to change how agents work in this repository or diagnose a harness-specific obstacle.
---

# Improve the Plaza agent harness

Use this skill when a user asks to change agent behavior or remove friction in Plaza's agent
workflow. Work from the requested outcome, including the named harnesses and the scope of the
authorization. Follow `AGENTS.md` for tickets, worktrees, checks, and delivery.

1. Inspect the relevant current instructions, skills, scripts, configuration, and existing
   tickets. Identify the actual execution surface (for example Codex CLI, app, cloud, or another
   harness), its active project and user configuration, and any managed policy where observable.
   Do not assume settings for one harness or environment apply to another.
2. Separate behavior guidance from enforcement and access: `AGENTS.md` and skills communicate
   instructions; harness settings, sandbox and network policy, credentials, and remote service
   rules control what can actually run. Trace a reported denial to the layer and action that
   caused it before proposing a fix. Check current primary documentation for harness-specific
   configuration and precedence; do not guess configuration keys or claim a setting works
   without testing it.
3. Choose the narrowest repository-scoped changes that achieve the requested behavior. Preserve
   the user's explicit authorization and existing settings. Do not silently widen global,
   organization, host, or account permissions; make the repository changes that are authorized,
   and explain separately any remaining settings that only the user or an administrator can
   change. A repository instruction or an approval policy cannot override a sandbox, managed
   policy, credential scope, or remote branch rule. Disabling prompts alone does not grant access.
4. Make the workflow discoverable to the harnesses in scope, using the shared `skills/` source
   of truth and existing adapters where appropriate. Keep instructions actionable and avoid
   duplicating durable rules across files. Update the affected docs when required.
5. Verify the actual requested path where feasible, including permitted operations and relevant
   boundaries, using isolated test resources. Check both that intended actions succeed and that
   a restriction remains effective when the request includes one. Do not execute a forbidden
   action against a live target to test it. Run `scripts/check` and any harness-specific
   validation. Report the tested environment, outcomes, remaining blockers, and exact steps for
   any settings outside the repository; do not claim that untested harnesses are configured.
