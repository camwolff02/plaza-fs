# Plaza UI

Plaza UI is a local Tauri v2 and Svelte 5 control shell. It calls the public Rust
`plaza_fs::mvp` facade; it does not own sync state, transport, authority, or unrestricted
filesystem access.

## Development

```sh
pnpm install
pnpm check
pnpm build
pnpm tauri dev
```

The first UI creates a bounded demo root in the app-data directory. It displays device identity,
folder status, explicit peer pairing, and one-shot synchronization. It does not yet offer native
folder selection, a QR scanner, activity persistence, background serving, or production sharing.

Desktop Tauri development on Linux requires the system WebKitGTK and GLib development packages.
Android and macOS builds require their respective native toolchains. The root research note
records the platform boundary and security policy.
