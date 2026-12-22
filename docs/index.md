<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# Plaza documentation

Start with [AGENTS.md](../AGENTS.md). This page is a map of `docs/`. The wire protocol is
in [spec/](../spec/README.md), not here.

```mermaid
flowchart LR
  R[requirements] --> D[design]
  R --> S[spec/]
  D --> X[decisions]
  RS[research] --> X
  D --> C[crates/]
```

| Folder or file | What it holds |
|---|---|
| [design/](design/architecture.md) | How the reference implementation is built: crates, layers, data flow. |
| [process/](process/lifecycle.md) | The lifecycle, [engineering rules](process/engineering-rules.md) and [review method](process/review.md). |
| [requirements/](requirements/index.md) | The living list of `REQ-` ids and the generated [trace matrix](requirements/trace.md). |
| [decisions/](decisions/index.md) | One ADR per decision, with status and the requirements it serves. |
| [research/](research/index.md) | Cited research findings. This is an OKF v0.3 bundle (see [okf-conventions.md](okf-conventions.md)). |
| [glossary.md](glossary.md) | The project vocabulary. |
| [tickets.md](tickets.md) | How work is tracked in `.tickets/`. |
| [development-environment.md](development-environment.md) | Toolchain, Verus, Node, Colima and the commands. |
| [log.md](log.md) | Dated history of major changes to the docs. |
