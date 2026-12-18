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

The first UI creates and displays `Documents/Plaza`; **Choose folder** opens a native folder
picker and persists the selected root. It starts a receiver while the app is open, displays a
copyable pairing address, retains paired addresses locally, and performs an explicit bounded
sync with a selected paired device. Both devices must add each other's address.

The current MVP has no QR scanner, activity history, background service, automatic sync, or
production sharing. It transfers regular files only, up to 256 KiB per file and 1 MiB per sync
request or response. It retains concurrent changes as `.plaza-conflict-...` files.

Desktop Tauri development on Linux requires the system WebKitGTK and GLib development packages.
Android and macOS builds require their respective native toolchains. The root research note
records the platform boundary and security policy.
