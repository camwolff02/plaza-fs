---
id: pf-ohkp
status: in_progress
deps: []
links: []
created: 2026-12-18T07:57:03Z
type: feature
priority: 2
assignee: cam
tags: [dev, cli, updates]
---
# Control development channel updates from the CLI

Provide agent-operable commands to configure, check, apply and reload development channel updates without the graphical desktop, and verify an isolated installation end to end.


## Notes

**2026-12-18T08:02:09Z**

Signed frontend update verified over local HTTP with configure, check, apply and status. Remaining: live desktop reload IPC, shared mixed-artifact transaction integration and remote-host verification.

**2026-12-18T08:10:45Z**

CLI uses shared transaction and supports reload and restart acknowledgments. Verified combined signed update over local Docker network; real stripped Plaza binary ran after flash and corrupt artifact was rejected. Desktop reload and installer size fix remain under verification.
