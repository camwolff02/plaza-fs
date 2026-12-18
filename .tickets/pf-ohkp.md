---
id: pf-ohkp
status: closed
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

**2026-12-18T08:13:53Z**

On Linux, the installed plaza-dev binary fetched and applied a signed combined update from a Docker network host (172.17.0.2), and the replaced Plaza binary ran init and status. A corrupted bundle was rejected and both active artifacts remained unchanged. Desktop agent verified installed CLI reload and restart against a running desktop at /tmp/plaza-cli-desktop-e2e/com.plaza.fs/dev-channel; PID changed from 172577 to 172825 and stayed alive for five seconds. Network reproduction: /tmp/plaza-fresh-test.sh.
