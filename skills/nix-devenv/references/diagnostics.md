# Nix and devenv diagnostics

Use the shortest diagnostic that separates a project problem from a host problem.

## Shell cannot evaluate

Start with `devenv shell -- true`. The last error is usually decisive:

- A missing attribute or failed module assertion points to `devenv.nix` or its pinned inputs.
  Check the package name using `nix search nixpkgs <term>` before changing configuration.
- Fetcher-cache permission errors are execution-environment restrictions, not an invalid flake.
  Retry only in an approved environment that can write the normal Nix cache.
- `No space left on device` during a derivation build is a host-capacity issue. Measure with
  `df -h /nix` and inspect candidate cleanup with a dry run where the installed Nix version
  supports one. Do not delete global store paths until the user approves the exact cleanup.
- A lockfile conflict or stale input should be resolved with the relevant Nix/devenv update
  command, then the resulting `devenv.lock` should be reviewed and committed. Never edit
  lock hashes or revisions manually.

Use `-L` and `--show-trace`, where the command accepts them, only after the smallest command
identifies the stage that failed. Do not make a failure disappear with `--impure`, `--refresh`,
or `--repair`: each changes the evaluation or fetch conditions.

## A native build fails after the shell evaluates

Confirm the tool and headers are actually visible inside the shell:

```sh
devenv shell -- sh -c 'command -v cargo; command -v pnpm; pkg-config --version'
```

For a linker or pkg-config failure, identify the missing library from the error and add the
smallest matching nixpkgs package to the platform-specific `packages` list. Re-enter the shell
and rerun the failing package command. Keep macOS framework and Android SDK setup separate from
Linux system-library dependencies; those vendor SDKs are not made portable merely by adding a
Linux package.

## Nix layers

- The Nix daemon/store and user profile are machine administration layers.
- A flake input plus `devenv.lock` pins this repository's dependency graph.
- The devenv module system merges `devenv.nix` options into a development shell. It should own
  project tooling.
- Home Manager owns a person's persistent shell/editor configuration. It is out of scope for a
  repository shell unless the user asks for an integration.

This separation prevents a local development fix from becoming an undeclared requirement for
test machines or installers.

## Authoritative references

- [Nix flakes](https://nix.dev/concepts/flakes.html)
- [Nix search](https://nix.dev/manual/nix/stable/command-ref/new-cli/nix3-search)
- [devenv getting started](https://devenv.sh/getting-started/)
- [devenv packages](https://devenv.sh/packages/)
- [Home Manager manual](https://nix-community.github.io/home-manager/)
