#!/usr/bin/env bash
# Build and install the current Plaza demonstration without system package installation.
set -euo pipefail

readonly plaza_repo_url="https://github.com/camwolff02/plaza-fs.git"
readonly plaza_ref="${PLAZA_REF:-main}"
readonly plaza_root="${PLAZA_INSTALL_ROOT:-${XDG_DATA_HOME:-$HOME/.local/share}/plaza-fs}"
readonly plaza_bin_dir="${XDG_BIN_HOME:-$HOME/.local/bin}"

if ! command -v devenv >/dev/null 2>&1; then
  printf '%s\n' "devenv is required. Install Nix and devenv first: https://devenv.sh/getting-started/" >&2
  exit 1
fi
if ! command -v git >/dev/null 2>&1; then
  printf '%s\n' "git is required to build Plaza from source." >&2
  exit 1
fi

if [ -d "$plaza_root/.git" ]; then
  git -C "$plaza_root" fetch --depth 1 origin "$plaza_ref"
  git -C "$plaza_root" checkout --detach FETCH_HEAD
else
  git clone --depth 1 --branch "$plaza_ref" "$plaza_repo_url" "$plaza_root"
fi

(
  cd "$plaza_root"
  devenv shell -- plaza-setup
  devenv shell -- plaza-package
)

plaza_appimage="$(find "$plaza_root/apps/plaza-ui/src-tauri/target/release/bundle" -type f -name '*.AppImage' -print -quit)"
if [ -z "$plaza_appimage" ]; then
  printf '%s\n' "No AppImage was produced. See the project build output for supported bundle formats." >&2
  exit 1
fi

mkdir -p "$plaza_bin_dir"
install -m 0755 "$plaza_appimage" "$plaza_bin_dir/plaza"
printf 'Installed Plaza to %s\n' "$plaza_bin_dir/plaza"
printf '%s\n' "Add $plaza_bin_dir to PATH, then run: plaza"
