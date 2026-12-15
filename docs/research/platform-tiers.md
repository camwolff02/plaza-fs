---
type: Research Finding
title: "Platform tiers: one core, platform-specific lifecycle adapters"
description: "Why a portable Rust core needs different filesystem and background-work adapters across desktop and mobile platforms."
tags: [research, platforms, linux, android, macos, windows, ios]
status: stable
generated: { by: codex/gpt-5, at: "2026-12-14T00:00:00Z" }
stale_after: "2027-06-14T00:00:00Z"
sources:
  - id: android-workmanager
    resource: https://developer.android.com/develop/background-work/background-tasks/persistent
    title: "Android persistent background work"
  - id: apple-file-provider
    resource: https://developer.apple.com/documentation/fileprovider
    title: "Apple File Provider"
  - id: apple-background
    resource: https://developer.apple.com/documentation/backgroundtasks/
    title: "Apple Background Tasks"
  - id: windows-cfapi
    resource: https://learn.microsoft.com/en-us/windows/win32/cfapi/build-a-cloud-file-sync-engine
    title: "Build a Cloud Sync Engine that Supports Placeholder Files"
---

# Summary

Android recommends WorkManager for persistent background work that must survive application
exit and device reboot, with execution constrained by device conditions.[^android-workmanager]
Apple provides File Provider extensions for files managed by an app and synced with remote
storage, and Background Tasks for limited background processing.[^apple-file-provider][^apple-background]
Windows Cloud Files provides sync-root registration and placeholder-file management for desktop
sync engines.[^windows-cfapi]

# Details

Android WorkManager supports immediate, long-running, and deferrable work, and can constrain
execution on network, battery, charging, idle, and storage conditions.[^android-workmanager]
Its scheduled work persists in a managed database and is rescheduled across device reboots.[^android-workmanager]
Apple's File Provider framework exposes documents and folders managed by an app to other apps;
its replicated extension is available on macOS 11 and later and iOS 16 and later.[^apple-file-provider]
Apple Background Tasks provides app-refresh and processing task classes for background work,
including work that takes minutes rather than continuous unrestricted execution.[^apple-background]

Windows Cloud Files has native APIs to create and manage placeholders and register a sync root
with the operating system.[^windows-cfapi]
It presents placeholder, hydrated, and user-pinned full-file states, while the sync engine
retains responsibility for hydration and merge handling.[^windows-cfapi]

# Implications for Plaza FS

Analysis: Adapt a Rust core with a narrow, durable API for metadata, transfer scheduling, and
conflict handling. Linux Tier 1 should host a continuously available daemon and native filesystem
integration. macOS and Windows adapters should integrate with their provider/placeholder models
only after the core stabilizes. Android and iOS adapters must treat syncing as resumable,
constraint-aware work with a user-visible foreground path for large or urgent transfers. This
evidence does not establish a cross-platform virtual-filesystem API, so FUSE and provider
integration remain design-stage choices.

# Verdict

Verdict: **adapt** a portable core plus lifecycle and filesystem adapters; **defer** filesystem
integration choices until platform-specific prototypes validate their guarantees.

# See also

* [Networking and NAT traversal](networking-nat-traversal.md) - mobile connectivity changes.

[^android-workmanager]: Android persistent background work, <https://developer.android.com/develop/background-work/background-tasks/persistent>
[^apple-file-provider]: Apple File Provider, <https://developer.apple.com/documentation/fileprovider>
[^apple-background]: Apple Background Tasks, <https://developer.apple.com/documentation/backgroundtasks/>
[^windows-cfapi]: Build a Cloud Sync Engine that Supports Placeholder Files, <https://learn.microsoft.com/en-us/windows/win32/cfapi/build-a-cloud-file-sync-engine>
