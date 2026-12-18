#!/usr/bin/env bash
# Install the development CLI tools into an isolated prefix.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
prefix="${1:?usage: scripts/install-dev.sh INSTALL_PREFIX}"
mkdir -p "$prefix/bin" "$prefix/state"
cd "$root"
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_STRIP=symbols cargo build --locked --features dev-channel,otel-export --bin plaza-dev --bin plaza
if [ "$(wc -c < "$root/target/debug/plaza")" -gt 134217728 ]; then
  echo "development executable exceeds the 128 MiB update limit" >&2
  exit 1
fi
install -m 0755 "$root/target/debug/plaza-dev" "$prefix/bin/plaza-dev"
install -m 0755 "$root/target/debug/plaza" "$prefix/bin/plaza"
printf 'Installed development CLI to %s/bin; channel state: %s/state\n' "$prefix" "$prefix"
