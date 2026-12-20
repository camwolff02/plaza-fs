#!/usr/bin/env bash
# Install the development CLI tools into an isolated prefix.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
prefix="${1:?usage: scripts/install-dev.sh INSTALL_PREFIX [DESKTOP_BIN_DIRECTORY]}"
case "$prefix" in
  /*) ;;
  *) prefix="$PWD/$prefix" ;;
esac
if [ "$#" -gt 2 ]; then
  echo "usage: scripts/install-dev.sh INSTALL_PREFIX [DESKTOP_BIN_DIRECTORY]" >&2
  exit 2
fi
desktop_bin_dir=""
if [ "$#" -eq 2 ]; then
  desktop_bin_dir="$2"
  test -d "$desktop_bin_dir" || {
    echo "desktop binary directory does not exist: $desktop_bin_dir" >&2
    exit 1
  }
fi
mkdir -p "$prefix/bin" "$prefix/state"
cd "$root"
host_target="$(rustc -vV | sed -n 's/^host: //p')"
target_dir="$root/target/dev-channel"
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_DEBUG_ASSERTIONS=true CARGO_PROFILE_DEV_OPT_LEVEL=0 \
  CARGO_PROFILE_DEV_PANIC=unwind CARGO_PROFILE_DEV_STRIP=symbols \
  cargo build --locked --target "$host_target" --target-dir "$target_dir" \
    --features dev-channel,otel-export --bin plaza-dev --bin plaza
plaza_binary="$target_dir/$host_target/debug/plaza"
plaza_dev_binary="$target_dir/$host_target/debug/plaza-dev"
if [ "$(wc -c < "$plaza_binary")" -gt 134217728 ]; then
  echo "development executable exceeds the 128 MiB update limit" >&2
  exit 1
fi
install -m 0755 "$plaza_dev_binary" "$prefix/bin/plaza-dev"
install -m 0755 "$plaza_binary" "$prefix/bin/plaza"
if [ -n "$desktop_bin_dir" ]; then
  install -m 0755 "$plaza_dev_binary" "$desktop_bin_dir/plaza-dev"
fi
printf 'Installed development CLI to %s/bin; channel state: %s/state\n' "$prefix" "$prefix"
