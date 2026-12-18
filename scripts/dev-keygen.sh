#!/usr/bin/env bash
# Create a fresh ed25519 signing key for the temporary development channel.
#
# The seed is written to ~/.config/plaza/dev-channel.key (0600) and never
# committed. The matching public key is printed; pin it in dev installs.
set -euo pipefail

key="${PLAZA_DEV_KEY:-$HOME/.config/plaza/dev-channel.key}"
if [ -f "$key" ]; then
  echo "refusing to overwrite existing key: $key" >&2
  exit 1
fi
mkdir -p "$(dirname "$key")"
head -c 32 /dev/urandom | od -An -tx1 -v | tr -d ' \n' > "$key"
chmod 600 "$key"
echo "seed written to $key (0600)"
if command -v cargo >/dev/null 2>&1; then
  cargo run --quiet --locked --features dev-channel --bin plaza-dev -- public-key "$key"
else
  devenv shell -- cargo run --quiet --locked --features dev-channel --bin plaza-dev -- public-key "$key"
fi
