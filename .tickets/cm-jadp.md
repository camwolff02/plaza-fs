---
id: cm-jadp
status: in_progress
deps: []
links: []
created: 2026-12-29T02:58:34Z
type: task
priority: 2
assignee: cam
---
# Keep agent pull requests under CI observation

Agents must monitor the current pull request head after pushing, surface successful CI in the session, and diagnose and address failed or stuck Actions jobs until completion or a real external blocker.

## Acceptance Criteria

Document and provide a repeatable polling workflow that identifies the current head, passing, failing and stalled jobs, informs the user, drives fixes and retries, and preserves independent review and branch protection.


## Notes

**2026-12-29T02:59:39Z**

## Decisions
Use the existing authenticated GitHub CLI and repository workflow instructions for head-specific CI polling and diagnosis. No new dependency or product requirement applies: this ticket changes agent process. Keep the author responsible for session notifications, retries, fixes, and review instead of requiring a background daemon or unattended merge.
## Evidence
Live verification uses PR 15, which has passing Linux checks and a retried macOS runner-capacity failure. GitHub CLI required-check JSON returned status buckets and headRefOid as documented.

**2026-12-29T03:01:15Z**

## Evidence
- devenv shell -- plaza-check: all fast gate steps passed.
- devenv shell -- scripts/trace and scripts/trace --check: 43 requirements, 0 problems.
- Live gh pr checks --required --json: PR 14 returned seven passes; PR 15 returned five passes, one pending, and one cancelled, with a runner-capacity annotation. gh pr view returned the current head and blocked merge state.
- The implement-change skill resolves through Codex, Claude and OpenCode discovery links.
- Independent review and CI of this change remain pending.
