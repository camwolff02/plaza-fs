#!/usr/bin/env bash
# Build and install the current Plaza demonstration without system package installation.
set -euo pipefail

readonly plaza_repo_url="${PLAZA_REPO_URL:-https://github.com/camwolff02/plaza-fs.git}"
readonly plaza_ref="${PLAZA_REF:-main}"
readonly plaza_root="${PLAZA_INSTALL_ROOT:-${XDG_DATA_HOME:-$HOME/.local/share}/plaza-fs}"
readonly plaza_bin_dir="${XDG_BIN_HOME:-$HOME/.local/bin}"
readonly plaza_system="$(uname -s)"

if ! command -v devenv >/dev/null 2>&1; then
  printf '%s\n' "devenv is required. Install Nix and devenv first:" >&2
  printf '\033]8;;https://devenv.sh/getting-started/\033\\%s\033]8;;\033\\\n' \
    "https://devenv.sh/getting-started/" >&2
  exit 1
fi
if command -v df >/dev/null 2>&1; then
  available_kb="$(df -Pk "${NIX_STORE:-/nix/store}" 2>/dev/null | awk 'NR == 2 { print $4 }')"
  if [ -n "$available_kb" ] && [ "$available_kb" -lt 5242880 ]; then
    printf 'Less than 5 GiB is available for the Nix store; free space before building Plaza.\n' >&2
    df -h "${NIX_STORE:-/nix/store}" >&2 || true
    exit 1
  fi
fi

if ! command -v git >/dev/null 2>&1; then
  printf '%s\n' "git is required to build Plaza from source." >&2
  exit 1
fi

if [ -e "$plaza_root" ] && [ ! -d "$plaza_root/.git" ]; then
  printf 'Install path exists but is not a Plaza Git checkout: %s\n' "$plaza_root" >&2
  exit 1
fi

if [ -d "$plaza_root/.git" ]; then
  if [ -n "$(git -C "$plaza_root" status --porcelain)" ]; then
    printf 'Plaza checkout has local changes; refusing to replace it: %s\n' "$plaza_root" >&2
    exit 1
  fi
  plaza_origin="$(git -C "$plaza_root" remote get-url origin)"
  if [ "$plaza_origin" != "$plaza_repo_url" ]; then
    printf 'Install path belongs to a different repository: %s\n' "$plaza_root" >&2
    exit 1
  fi
  git -C "$plaza_root" fetch --depth 1 origin "$plaza_ref"
  git -C "$plaza_root" checkout --detach FETCH_HEAD
else
  git clone --depth 1 --branch "$plaza_ref" "$plaza_repo_url" "$plaza_root"
fi

(
  cd "$plaza_root"
  devenv shell -- plaza-setup
  devenv shell -- pnpm --dir apps/plaza-ui build
  if [ "$plaza_system" = "Darwin" ]; then
    devenv shell -- pnpm --dir apps/plaza-ui tauri build --bundles app
  else
    devenv shell -- pnpm --dir apps/plaza-ui tauri build --no-bundle
  fi
)

if [ "$plaza_system" = "Darwin" ]; then
  plaza_launch_target="$plaza_root/apps/plaza-ui/src-tauri/target/release/bundle/macos/Plaza.app"
else
  plaza_launch_target="$plaza_root/apps/plaza-ui/src-tauri/target/release/plaza-ui"
fi
if [ ! -e "$plaza_launch_target" ]; then
  printf '%s\n' "The Plaza native application was not produced." >&2
  exit 1
fi

mkdir -p "$plaza_bin_dir"
plaza_launcher_tmp="$plaza_bin_dir/.plaza.tmp.$$"
{
  printf '%s\n' '#!/bin/sh'
  printf '%s\n' 'set -eu'
  if [ "$plaza_system" = "Darwin" ]; then
    printf 'plaza_app=%s\n' "$(printf '%s' "$plaza_launch_target" | sed "s/'/'\\\\''/g; s/^/'/; s/$/'/")"
    printf '%s\n' 'exec open "$plaza_app" --args "$@"'
  else
    printf 'plaza_root=%s\n' "$(printf '%s' "$plaza_root" | sed "s/'/'\\\\''/g; s/^/'/; s/$/'/")"
    printf '%s\n' 'cd "$plaza_root"'
    printf '%s\n' 'exec devenv shell -- "$plaza_root/apps/plaza-ui/src-tauri/target/release/plaza-ui" "$@"'
  fi
} > "$plaza_launcher_tmp"
chmod 0755 "$plaza_launcher_tmp"
mv -f "$plaza_launcher_tmp" "$plaza_bin_dir/plaza"
printf 'Installed Plaza to %s\n' "$plaza_bin_dir/plaza"
printf '%s\n' "Add $plaza_bin_dir to PATH, then run: plaza"
