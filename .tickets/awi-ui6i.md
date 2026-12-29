---
id: awi-ui6i
status: in_progress
deps: []
links: []
created: 2026-12-29T03:41:15Z
type: task
priority: 2
assignee: cam
parent: ppw-gfu9
---
# Require nested worktrees for agent development

Reserve the primary checkout for the user and give every agent development task an isolated nested worktree using a safe Claude-style bootstrap.

## Acceptance Criteria

Agents enter or create a nested worktree before repository mutations; helper refuses unsafe paths and branch collisions; instructions cover supported harnesses and preserve the main checkout.


## Notes

**2026-12-29T03:41:48Z**

## Decisions
Use the documented Claude-style .claude/worktrees directory and worktree- branch prefix for new agent worktrees; accept any registered worktree physically nested under the main checkout, including existing .worktrees paths. The shared AGENTS.md is the harness-neutral instruction. Preserve the primary checkout and never remove or reuse a worktree or branch automatically. No product requirement applies to development harness isolation.

**2026-12-29T03:50:24Z**

## Evidence
- Claude Code documentation describes opt-in worktrees at .claude/worktrees/<name> and notes that its checks are not a complete filesystem sandbox: https://code.claude.com/docs/en/worktrees
- Oh My Pi documents AGENTS.md context discovery and task-subagent limitations: https://github.com/can1357/oh-my-pi/blob/main/docs/context-files.md
- devenv shell -- scripts/test-agent-worktree: passed creation, launch, user branch inspection, main/external rejection, collision, unsafe-name, invalid-base and symlink checks in disposable repositories.
- Installed Codex, OpenCode and Oh My Pi CLI help confirms working-directory options. Claude is not installed here, so its launch behavior is based on documentation, not a local session.
- No product requirement applies to agent harness isolation. Independent review and CI remain pending.

**2026-12-29T03:51:08Z**

## Evidence
- devenv shell -- plaza-check: all fast steps passed, including worktree isolation tests and the desktop compile.
- devenv shell -- scripts/trace --check: 43 requirements, 0 problems.
- The worktree helper test verifies nested creation, launcher cwd, primary and external checkout rejection, existing branch and path refusal, invalid names and refs, symlink refusal, and user branch inspection without disturbing user data.
- Source research was delegated to a sub-agent. Claude launch was not executed because Claude Code is not installed in this environment.
- Repository guidance and the helper do not prevent an unrestricted process from writing to another directory; enforcement needs harness or OS sandbox controls. Independent review and CI remain pending.
