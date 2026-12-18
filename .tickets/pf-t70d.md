---
id: pf-t70d
status: closed
deps: []
links: []
created: 2026-12-18T00:29:17Z
type: task
priority: 2
assignee: cam
tags: [tooling, nix, devenv]
---
# Add reusable Nix and devenv agent workflow

Create a repository-local skill and focused references for reproducible Nix/devenv setup, diagnosis, lockfile handling, and safe package selection. Validate the project environment and preserve only reproducible configuration.

## Acceptance Criteria

A validated repository-local skill guides Nix/devenv use and debugging; .devenv is ignored; devenv.lock is tracked; the development environment is exercised and results are recorded.


## Notes

**2026-12-18T00:32:26Z**

Added repository-local nix-devenv skill with diagnostics for module evaluation, package discovery, lockfiles, cache permissions, host capacity, and Nix/Home Manager scope. Research used Nix, devenv, and Home Manager primary documentation.
