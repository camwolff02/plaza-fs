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
