#!/usr/bin/env bash
# Build a signed development-channel update directory.
#
# This is part of the temporary development channel (tickets pf-oirg, pf-gz91).
# Run inside the devenv shell (or let the script re-enter it):
#   scripts/dev-publish.sh --version 0.2.0-dev.1 [--notes "..."] [--backend <path>]
#
# The signed output lands in dist/dev-channel/ (manifest.json, bundle.json and
# optionally backend.bin). Serve that directory with any static file server and
# point each dev install's endpoint at it.
set -euo pipefail

readonly root="$(cd "$(dirname "$0")/.." && pwd)"
version=""
notes=""
backend=""
out="$root/dist/dev-channel"
key="${PLAZA_DEV_KEY:-$HOME/.config/plaza/dev-channel.key}"

while [ $# -gt 0 ]; do
  case "$1" in
    --version) version="$2"; shift 2 ;;
    --notes) notes="$2"; shift 2 ;;
    --backend) backend="$2"; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    --key) key="$2"; shift 2 ;;
    *) echo "unknown argument: $1" >&2; exit 1 ;;
  esac
done

if [ -z "$version" ]; then
  echo "usage: scripts/dev-publish.sh --version <version> [--notes <text>] [--backend <path>] [--out <dir>]" >&2
  exit 1
fi
if [ ! -f "$key" ]; then
  echo "missing signing key at $key (generate one with scripts/dev-keygen.sh)" >&2
  exit 1
fi

run() {
  if command -v cargo >/dev/null 2>&1; then
    "$@"
  else
    devenv shell -- "$@"
  fi
}

cd "$root"
run pnpm --dir apps/plaza-ui build

cargo_args=(run --locked --features dev-channel --bin plaza-dev -- publish)
cargo_args+=(--version "$version" --frontend apps/plaza-ui/build --key "$key" --out "$out")
if [ -n "$notes" ]; then cargo_args+=(--notes "$notes"); fi
if [ -n "$backend" ]; then cargo_args+=(--backend "$backend"); fi
run cargo "${cargo_args[@]}"

echo "published: $out/manifest.json"
echo "serve it with: python3 -m http.server 8787 --directory $out"
