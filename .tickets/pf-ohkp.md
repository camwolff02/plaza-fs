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

**2026-12-19T06:03:55Z**

Reopened after recovery audit: supervisor and CLI integration are uncommitted and require process-level rollback verification and the full gate. Approval review currently cannot authorize the required tests or Git operations.

**2026-12-19T06:06:38Z**

Added explicit CLI backend health check and rollback; filesystem confirmation tests pass offline. Desktop restart now falls back to native restart when no backend update is pending and no supervisor is installed. Full supervisor process verification, desktop compile, gate and commit remain blocked by approval and Git metadata permissions.

**2026-12-19T06:18:00Z**

The stable supervisor passed process-level checks for both a failed candidate rollback and a healthy candidate startup. The rollback test is now in the Rust suite and verifies backend plus applied-version restoration. A fresh isolated CLI install configured and reported status, and its installed Plaza executable passed the development health probe. Re-running the Docker-hosted remote flash from this environment stopped at permission denied for `/var/run/docker.sock`. `scripts/check` cannot write its uv cache; equivalent cached OKF, fmt, check, clippy, and 42 non-socket tests pass. Three socket-binding tests are filtered because the sandbox denies binds. Tauri compilation cannot find sysprof-capture, PCRE2, zlib, and X11 development metadata. Changes remain uncommitted because shared `.git` metadata is read-only.

**2026-12-19T06:23:00Z**

Added `scripts/test-dev-channel.sh` as a repeatable headless install and signed flash smoke test. Its installer, candidate build, publish, and isolated fixture setup succeeded; it stopped when Docker denied access to its API socket. Shell syntax, OKF validation, formatting, Clippy, Cargo check, and 42 tests pass, with the three socket-binding tests excluded.

**2026-12-20T08:59:38Z**

2026-12-20 verification: scripts/check passes; dev-channel+otel-export fmt, check, clippy, and all 45 library tests pass. Tauri dev-channel backend compiles in devenv. scripts/test-dev-channel.sh installs into a temporary prefix, fetches a signed frontend/backend update from a Docker network namespace, verifies the replacement CLI health check and init/status, and confirms corrupt artifact rejection with backend/frontend unchanged. Existing live desktop reload/restart PID evidence is recorded above; the supervisor rollback process test passes.

**2026-12-20T09:55:00Z**

2026-12-20 final verification: feature fmt/check/clippy and 54 tests pass; Tauri dev-channel compile passes; scripts/check passes; scripts/test-dev-channel.sh installs to a temporary prefix, remotely fetches/applies the signed frontend/backend from a Docker-hosted endpoint, health-probes the replacement, runs init/status, and confirms corrupt artifact rejection leaves both artifacts unchanged. Existing desktop restart PID verification remains recorded above.
