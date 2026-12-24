<!-- SPDX-License-Identifier: AGPL-3.0-only -->
# Plaza desktop

A small desktop app for Plaza in the macOS design language. It lets a non-technical person
create a shared folder, invite people at a role (Can view, Can edit, Can manage) to a whole
folder or one file, join from an invitation after a consent screen, browse files with sync
status, see who is editing a file and ask to edit, manage devices with a link code, and read
recent activity in plain words. Device ids, hashes and paths appear only under "Advanced".
Serves REQ-UI-001.

## Design

- UI: Svelte 5 (runes) and TypeScript on plain Vite (no SvelteKit; one window, no routing).
  No CSS framework or component library. Run time dependencies: `@tauri-apps/api` and
  `qrcode-generator` (MIT, draws the invitation QR code).
- The UI talks only to the Plaza Control API (`spec/control-v1.md`) through `src/lib/api.ts`.
- `src-tauri` is a thin shell and its own cargo workspace. It starts the node with
  `plaza_node::embedded::start`, and exposes three commands: `connection` (url and token),
  `reveal(path)` and `pick_folder()`.
- The webview CSP allows `connect-src` only to `http://127.0.0.1:*` plus Tauri's own IPC.
  The node must therefore answer CORS preflight requests (with `Authorization`) for the
  Tauri origins (`tauri://localhost`, `http://tauri.localhost`).

## Run against a dev node (browser)

```sh
plazad ...            # note its <state>/control-url and <state>/control-token
cd apps/plaza-desktop
npm ci
VITE_PLAZA_URL=$(cat <state>/control-url) VITE_PLAZA_TOKEN=$(cat <state>/control-token) npm run dev
```

Open http://localhost:1420. Vite proxies `/__plaza` to the node, so no CORS setup is needed.
Optional: `VITE_PLAZA_ROOT` sets the default folder location (default `~/Plaza`). The token
ends up in the dev bundle: use it for development nodes only.

## Run and build the app

```sh
npm ci
npm run tauri dev       # needs a Rust toolchain and the Tauri prerequisites
npm run tauri build
```

The macOS window uses native sidebar vibrancy; other systems get a solid sidebar.
Icons come from `icon.svg`: `npm run tauri icon icon.svg`.

## Checks

```sh
npm run check   # svelte-check, no errors or warnings
npm test        # vitest: api client, plain-language text, ShareSheet
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
```
