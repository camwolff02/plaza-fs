<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Skills

Each skill is a folder with one `SKILL.md`: plain markdown with `name` and `description`
front matter, numbered steps and what done looks like. Any harness, or a human, can follow it
by hand. The source of truth is this folder. `.claude/skills/`, `.opencode/skills/` and
`.agents/skills/` hold relative symlinks to each folder, so every harness finds the same text.

| Skill | Use it to |
|---|---|
| [implement-change](implement-change/SKILL.md) | Take a ticket to a merged change: trace, gate, monitor CI, evidence, close. |
| [review-change](review-change/SKILL.md) | Review a change with symmetric verdict tables. |
| [write-proof](write-proof/SKILL.md) | Write and check a Verus proof in `plaza-core`. |
| [run-cluster-tests](run-cluster-tests/SKILL.md) | Run loopback cluster tests and container scenarios. |
| [operate-fleet](operate-fleet/SKILL.md) | Run a dev cluster across machines and ship signed patches. |
| [tickets](tickets/SKILL.md) | Create, update and report on tickets. |
| [update-docs](update-docs/SKILL.md) | Keep each doc true after a change. |
| [grounded-research](grounded-research/SKILL.md) | Record cited findings in `docs/research`. |
| [improve-harness](improve-harness/SKILL.md) | Change how agents work in this repository. |

Agents use these skills for repository changes from a nested worktree, as required by
[AGENTS.md](../AGENTS.md).

To add a skill: make `skills/<name>/SKILL.md` (120 lines at most), add a row here, then
add a symlink in each discovery folder:

```sh
for d in .claude .opencode .agents; do ln -s ../../skills/<name> $d/skills/<name>; done
```
