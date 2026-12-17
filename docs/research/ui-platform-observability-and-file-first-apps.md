---
type: Research Finding
title: "Plaza shells, native files, observability, and file-first apps"
description: "Evidence and a bounded direction for Plaza's graphical shell, device integration, diagnostics, and application boundary."
tags: [research, ui, tauri, platforms, filesystem, observability, selfhosted]
status: stable
generated: { by: codex/gpt-5, at: "2026-12-17T05:33:21Z" }
stale_after: "2027-06-17T05:33:21Z"
sources:
  - { id: tauri, resource: https://v2.tauri.app/start/frontend/, title: "Frontend Configuration" }
  - { id: tauri-security, resource: https://v2.tauri.app/security/csp/, title: "Content Security Policy" }
  - { id: tauri-tests, resource: https://v2.tauri.app/develop/tests/, title: "Testing" }
  - { id: tauri-prerequisites, resource: https://v2.tauri.app/start/prerequisites/, title: "Prerequisites" }
  - { id: svelte, resource: https://svelte.dev/docs/svelte/faq, title: "Svelte FAQ" }
  - { id: dioxus, resource: https://dioxuslabs.com/learn/0.7/beyond/project_structure/, title: "Dioxus Project Structure" }
  - { id: apple-file-provider, resource: https://developer.apple.com/documentation/FileProvider/replicated-file-provider-extension, title: "Replicated File Provider Extension" }
  - { id: android-saf, resource: https://developer.android.com/training/data-storage/shared/documents-files, title: "Access documents and other files from shared storage" }
  - { id: android-work, resource: https://developer.android.com/develop/background-work/background-tasks/persistent, title: "Persistent work" }
  - { id: rfc-nfs, resource: https://datatracker.ietf.org/doc/html/rfc8881, title: "NFSv4.1 Protocol" }
  - { id: tracing, resource: https://docs.rs/tracing/latest/tracing/span/index.html, title: "tracing spans" }
  - { id: tracing-test, resource: https://docs.rs/tracing-subscriber/latest/tracing_subscriber/fmt/struct.TestWriter.html, title: "TestWriter" }
  - { id: otel, resource: https://opentelemetry.io/docs/concepts/signals/, title: "Signals" }
  - { id: otel-security, resource: https://opentelemetry.io/docs/security/handling-sensitive-data/, title: "Handling sensitive data" }
  - { id: jellyfin, resource: https://jellyfin.org/docs/general/administration/configuration/, title: "Jellyfin configuration" }
  - { id: plex, resource: https://support.plex.tv/articles/200289306-scanning-vs-refreshing-a-library/, title: "Scanning vs refreshing a library" }
  - { id: navidrome, resource: https://www.navidrome.org/docs/usage/admin/cli/scan/, title: "Navidrome scanner" }
  - { id: immich, resource: https://docs.immich.app/features/libraries/, title: "Immich external libraries" }
  - { id: supernote, resource: https://supernote.com/collections/all-1/products/supernote-nomad, title: "Supernote Nomad" }
---

# Summary

Tauri v2 supports a static frontend selected by the application and documents Vite-based SPA
frontends.[^tauri] It requires an explicit content-security policy to enable CSP protection and
documents native-adapter testing.[^tauri-security][^tauri-tests] Android builds require Android
tooling and Rust Android targets.[^tauri-prerequisites]

Svelte documents scoped component styling and unit, component, and end-to-end testing options.[^svelte]
Dioxus documents desktop and mobile renderers that use system WebViews, while its custom WGPU
renderer is experimental.[^dioxus]

Analysis: adopt Tauri v2 plus Svelte 5, Vite, pnpm, strict TypeScript, and a minimal custom CSS
system for the first Plaza shell. The webview only renders presentation state and invokes narrow
commands over `plaza_fs::mvp`; Rust remains responsible for identity, paths, authorization,
transport, synchronization, and persistence. This preserves CLI, software API, and UI parity.

# UI choice and first surface

Analysis: Vanilla TypeScript is the smallest throwaway proof but hand-managed state becomes
costly for pairing sheets, activity rows, errors, and conflict views. Tauri plus Dioxus adds
tooling without eliminating Tauri's WebView platform work. Standalone Dioxus is the most
Rust-centric option but is not the lowest-risk Android and macOS demo choice. Svelte is a
reversible presentation choice because it owns no durable state.

The first UI is a local control plane, not a file browser or editor:

* `Folders`: selected roots, status, conflict count, and sync-now.
* `Devices`: identity, manual QR or text pairing, and local peer list.
* `Activity`: bounded local operation outcomes and conflict explanations.

Analysis: use semantic HTML, keyboard navigation, visible focus, native file selection, restrained
typography, and small components (`Sidebar`, `FolderRow`, `DeviceRow`, `PairingSheet`,
`ConflictCard`, and `ActivityItem`). Do not load remote assets, grant arbitrary filesystem plugin
permissions, send analytics, or make the webview the authority boundary.

# Native filesystem and E-Ink boundary

Apple's replicated File Provider extension lets a system-managed replica enumerate items, report
remote changes, and upload local changes.[^apple-file-provider] Android's Storage Access Framework
gives apps access to user-selected files or trees without broad storage permission, and
WorkManager persists scheduled work over application restart and reboot.[^android-saf][^android-work]
NFSv4.1 is a stateful network filesystem protocol with sessions, recovery, and security
semantics.[^rfc-nfs]

Analysis: the demo synchronizes ordinary user-selected roots. It must not expose Plaza's peer
protocol as SMB/NFS or claim mount-like coherence. macOS File Provider and Android SAF or a later
DocumentsProvider are native platform adapters, not Tauri features. Android lifecycle must be
foreground or resumable and shell-owned.

Supernote specifies that Nomad runs an Android 11-based system, has Wi-Fi, 4 GB RAM, expandable
storage, and supports EPUB, PDF, TXT, CBZ, FB2, and other listed formats.[^supernote]

Analysis: treat Nomad as an E-Ink Android 11 manual e-book-transfer target until the owner's
hardware verifies APK installation and storage access. Its first UI should favor foreground sync,
large text, minimal animation, and a chosen EPUB/PDF inbox rather than continuous background sync.

# Observability

`tracing` spans represent periods of work with structured fields, and `TestWriter` integrates
subscriber output with libtest capture.[^tracing][^tracing-test] OpenTelemetry identifies traces,
metrics, and logs as distinct signals and assigns sensitive-data handling to implementers.[^otel][^otel-security]

Analysis: instrument the Rust boundary with local spans named `sync`, `connect`, `handshake`,
`snapshot`, `transfer`, `apply`, and `conflict`. Record operation, outcome, duration, aggregate
counts, byte totals, and bounded error category only. Never record paths, names, content, peer
identifiers, addresses, invitations, or user identifiers by default. Use `RUST_LOG` and scoped
test subscribers for diagnosis. OTLP is a future explicit opt-in, with user-visible destination
and redaction policy. The UI has no hosted telemetry.

# File-first app boundary

Jellyfin keeps server configuration and metadata separate from media libraries.[^jellyfin]
Plex distinguishes scanning from metadata refresh and warns that network mounts can make
filesystem notifications unreliable.[^plex] Navidrome supports incremental, full, and targeted
scans.[^navidrome] Immich external-library metadata may live outside the original file and its
watchers are not a correctness guarantee.[^immich]

Analysis: originals, immutable versions, and authorized heads remain Plaza truth. Search,
thumbnails, OCR, metadata, artwork, activity, vectors, transcodes, feeds, and media streaming are
app-owned rebuildable projections with explicit cache ownership. Watchers are accelerators, never
correctness proof. The Plaza shell stays a device, folder, access, transfer, and conflict app.

# Verdict

Verdict: **adopt** Tauri plus Svelte and private local tracing; **adapt** File Provider,
SAF, WorkManager, and E-Ink constraints; **inspire** from rebuildable self-hosted app projections;
**ignore** SMB/NFS serving for the MVP.

[^tauri]: [Frontend Configuration](https://v2.tauri.app/start/frontend/)
[^tauri-security]: [Content Security Policy](https://v2.tauri.app/security/csp/)
[^tauri-tests]: [Testing](https://v2.tauri.app/develop/tests/)
[^tauri-prerequisites]: [Prerequisites](https://v2.tauri.app/start/prerequisites/)
[^svelte]: [Svelte FAQ](https://svelte.dev/docs/svelte/faq)
[^dioxus]: [Dioxus Project Structure](https://dioxuslabs.com/learn/0.7/beyond/project_structure/)
[^apple-file-provider]: [Replicated File Provider Extension](https://developer.apple.com/documentation/FileProvider/replicated-file-provider-extension)
[^android-saf]: [Access documents and other files from shared storage](https://developer.android.com/training/data-storage/shared/documents-files)
[^android-work]: [Persistent work](https://developer.android.com/develop/background-work/background-tasks/persistent)
[^rfc-nfs]: [NFSv4.1 Protocol](https://datatracker.ietf.org/doc/html/rfc8881)
[^tracing]: [tracing spans](https://docs.rs/tracing/latest/tracing/span/index.html)
[^tracing-test]: [TestWriter](https://docs.rs/tracing-subscriber/latest/tracing_subscriber/fmt/struct.TestWriter.html)
[^otel]: [Signals](https://opentelemetry.io/docs/concepts/signals/)
[^otel-security]: [Handling sensitive data](https://opentelemetry.io/docs/security/handling-sensitive-data/)
[^jellyfin]: [Jellyfin configuration](https://jellyfin.org/docs/general/administration/configuration/)
[^plex]: [Scanning vs refreshing a library](https://support.plex.tv/articles/200289306-scanning-vs-refreshing-a-library/)
[^navidrome]: [Navidrome scanner](https://www.navidrome.org/docs/usage/admin/cli/scan/)
[^immich]: [Immich external libraries](https://docs.immich.app/features/libraries/)
[^supernote]: [Supernote Nomad](https://supernote.com/collections/all-1/products/supernote-nomad)
