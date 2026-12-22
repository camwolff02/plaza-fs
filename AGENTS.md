# Plaza FS: start here

Plaza FS is a decentralized, self-hosted file storage and sync system: Syncthing-inspired
device-to-device sync, with a Google-Drive-like experience (folder trees, versions, sharing).
Platform tiers: Linux first-class, macOS and Android second, Windows and iOS third. Rust core,
written for any agent or harness: opencode, codex, claude, or a human with a text editor.

Read this file first. It is the canonical agent guide; `CLAUDE.md` only points back to it.

## Where things live

| You need | Go to |
|---|---|
| What is being worked on, what is next, what is done | tickets: `scripts/board`, `scripts/tk ready`, `scripts/tk show <id>` |
| How to build, run and try it | [README.md](README.md) |
| Docs index (an OKF v0.3 bundle) | [docs/index.md](docs/index.md) |
| Requirements (IEEE 830 structure) | [docs/requirements/srs.md](docs/requirements/srs.md) |
| Design decisions (ADRs) | [docs/decisions/index.md](docs/decisions/index.md) |
| Research plan and findings (grounded-research outputs) | [docs/research/plan.md](docs/research/plan.md) |
| How to write and maintain docs (OKF v0.3) | [docs/okf-conventions.md](docs/okf-conventions.md) |
| Ticket conventions | [docs/tickets.md](docs/tickets.md) |
| Repeat actions as step lists | `skills/*/SKILL.md` (plain markdown; follow them by hand if your tool has no skill support) |
| Improve this repo's agent harness or permissions | [skills/improve-harness/SKILL.md](skills/improve-harness/SKILL.md) |

Split of duties: **tickets hold work** (planned, in progress, done). **Docs hold durable
facts** (what is known, what is decided, and why). Neither repeats the other.

## Rules

- The gate is `scripts/check` (OKF validation + fmt + clippy + tests). Run it before saying
  anything is done and report its output; say which steps could not run and why.
- Run all project builds, checks, tests, and package commands inside `devenv shell -- ...`
  (or from an already-active `devenv shell`). Do not invoke Cargo, pnpm, or `scripts/check`
  directly for project verification outside devenv. If devenv is unavailable, report the blocker
  and do not substitute a host toolchain.
- On every request, before editing: search the tickets (`scripts/tk ls | grep -i <word>`,
  `scripts/board`) and name the ones that cover the work in your reply. Work no ticket covers
  gets a new ticket first (one per change, `scripts/tk create`); a request spanning several
  changes gets several tickets. Never do untracked work.
- One ticket per change. An adjacent defect becomes a ticket and a `TODO(pf-xxxx)` comment,
  never a drive-by fix.
- Start a ticket before editing, close it in the commit that finishes the work.
- Lints are strict: no `unwrap`/`expect`, indexing, `as` casts or unchecked arithmetic outside
  tests.
- A change to commands, prerequisites, architecture or behaviour updates the doc that states
  it in the same change (skill: `update-docs`). `docs/` is an OKF v0.3 bundle: new and edited
  concepts need full frontmatter, sources and footnotes, and `scripts/check` must pass.
- Research findings go through the `grounded-research` skill: knowledge base first, web when
  uncached, findings recorded as cited concepts. Never record an unsourced claim as fact.
- No em dashes in code, comments or docs; use a plain ` - ` or split the sentence.
- Privacy hard rule: the `codex` CLI routes prompts and files to OpenAI models. Never send
  personal data, credentials, or sensitive project context through it. Do sensitive research
  in-session with local tools; use codex only for public, non-sensitive work.
- For every change, create a focused branch and separate Git worktree before creating or
  editing its ticket or implementation. Base it on the intended target and preserve any
  existing unmerged work. Never develop on or push directly to `main`.
- Run the gate in the worktree, close the ticket in the finishing commit, and push the
  topic branch. Open a pull request targeting `main`. Have an agent other than the author
  review the PR and have an agent resolve review findings. Re-run relevant checks after
  changes, then merge the reviewed PR and verify it landed on `origin/main`. Close the PR
  through the merge workflow; ticket closure reaches `main` with that merge. Do not claim
  completion if review, checks,
  push or merge is blocked; report the blocker and leave the work ready to resume.
- Use the `gh` CLI for GitHub issues, pull requests, reviews, workflow runs, and merges. Do not use the ChatGPT GitHub connector.
- The repository owner authorizes agents to push non-main branches, create and review PRs,
  and merge reviewed PRs into `main` without asking again. Respect harness permissions and
  branch protection; repository instructions cannot override external access controls.

## What is next

**Top priority: research phase (epic pf-vru5). Check progress with
`scripts/tk dep tree pf-vru5`; design work starts only after the research tickets
are closed. Do not start design ahead of it.**

Run `scripts/board` for the full picture and `scripts/tk ready` for unblocked work. Lower
priority number means more urgent. Tickets tagged `idea` are unscheduled; do not start one
without being asked.
