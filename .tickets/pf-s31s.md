---
id: pf-s31s
status: closed
deps: []
links: []
created: 2026-12-18T08:04:38Z
type: feature
priority: 2
assignee: cam
tags: [dev, install, cli]
---
# Install a development channel instance without a GUI

Provide a reproducible installation workflow for an isolated development instance that supports CLI-driven signed updates and verification.


## Notes

**2026-12-18T08:13:12Z**

Fresh install via scripts/install-dev.sh /tmp/plaza-fresh-e2e produced a 41 MiB executable. Installed plaza-dev configured, checked, and applied a signed frontend and independently compiled Plaza backend from a Docker-hosted HTTP server at 172.17.0.2. Installed binary initialized and reported status; corrupt bundle was rejected with existing binary and frontend unchanged. Reproduction script: /tmp/plaza-fresh-test.sh.

**2026-12-19T06:03:58Z**

Reopened for supervisor launcher installation; final installation and rollback verification require restored approval access.

**2026-12-19T06:18:00Z**

Fresh installation from the current branch succeeded under `/tmp/plaza-install-pf-x0ra-final`; its CLI configured an isolated state directory and reported status without a GUI. The installed executable passed the health check. The install script's Docker-hosted remote flash rerun is blocked by denied access to `/var/run/docker.sock`. Changes remain uncommitted because shared `.git` metadata is read-only.

**2026-12-19T06:23:00Z**

Added `scripts/test-dev-channel.sh` to automate temporary CLI installation, remote signed flash, health probe, and corrupt-artifact rejection without launching the GUI. The script reached Docker startup after a successful install and publish, then stopped because the Docker API denied access.

**2026-12-20T08:59:38Z**

2026-12-20 verification: scripts/test-dev-channel.sh installs into a temporary prefix without a GUI, fetches and applies a signed frontend/backend update from a Docker network namespace, verifies replacement CLI health and init/status, and confirms corrupt artifact rejection preserves installed backend and frontend. Repository gate and feature-specific tests pass.

**2026-12-20T09:55:00Z**

2026-12-20 final verification: isolated headless installer and signed remote flash workflow pass from a temporary directory; replacement backend health probe, init/status, and corrupt artifact preservation pass.
