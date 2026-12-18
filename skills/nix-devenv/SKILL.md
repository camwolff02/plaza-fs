---
name: nix-devenv
description: Work on Plaza FS's Nix and devenv environment, including package additions, lockfile updates, shell failures, and reproducible native builds.
---

# Nix and devenv

Use this skill for changes to `devenv.nix`, `devenv.yaml`, `devenv.lock`, the development
environment guide, or failures while entering and using the Plaza development shell. It is not
a general instruction to change the user's NixOS, Home Manager, or global Nix configuration.

## Project contract

- `devenv.nix` is the declarative, cross-platform developer environment. Keep host-specific
  dependencies behind platform conditions.
- Commit `devenv.lock`. It pins the evaluated flake inputs. Do not hand-edit it.
- Ignore `.devenv/`. It is local evaluation state and may contain machine-specific paths.
- Use `nix profile add`, not the deprecated `nix profile install`, when documenting an
  imperative profile installation.
- Keep app dependencies in the project shell, not in Home Manager or the global user profile,
  unless the user specifically asks to administer those layers.

## Change and validate

1. Read `devenv.nix`, `devenv.yaml`, and `devenv.lock`, then identify the smallest missing
   package or language module. Prefer a language module for a language toolchain and `packages`
   for native libraries or standalone tools.
2. Enter the shell with `devenv shell -- <command>` before claiming a dependency is available.
   For this project, run `plaza-setup`, `plaza-check`, and, when native packaging changed,
   `plaza-package` inside that shell.
3. Inspect the changed lockfile. A lock update is expected only when inputs change or when a
   fresh environment creates the first lockfile. Record the tested host and any platform limits
   in `docs/development-environment.md`.
4. Run `scripts/check` as the repository gate. Native package results are an additional
   environment verification, not a replacement for it.

Read [diagnostics](references/diagnostics.md) when evaluation, fetching, package resolution,
or native linking fails.

## Boundaries

Do not silently add a distribution package-manager prerequisite just to make a Nix shell work.
Do not run global store garbage collection, change trusted substituters, change daemon settings,
or alter Home Manager configuration without first showing the evidence and obtaining explicit
approval. Those actions affect other projects or users.
