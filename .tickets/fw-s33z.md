---
id: fw-s33z
status: open
deps: []
links: []
created: 2026-12-30T00:59:23Z
type: chore
priority: 3
assignee: Cameron Wolff
tags: [ci, devenv]
---
# Add shellcheck to devenv so CI's actionlint checks run blocks

actionlint checks workflow run: blocks only when shellcheck is on PATH. The devenv shell has no shellcheck, so CI's 'devenv shell -- actionlint' skips those checks. A local run with shellcheck found SC2251 in release.yml (fdo-hsqu). Found by the fdo-hsqu review, 2026-12-29.

## Acceptance Criteria

devenv.nix provides shellcheck and CI's workflow lint reports shellcheck findings


## Notes

**2026-12-30T00:59:33Z**

No requirement covers workflow linting; this is CI hygiene.
