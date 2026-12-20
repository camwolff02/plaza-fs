#!/usr/bin/env bash
# Exercise a headless install and signed update from a separate Docker network namespace.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
prefix="$(mktemp -d "${TMPDIR:-/tmp}/plaza-dev-channel-install.XXXXXX")"
fixture=""
server=""
image="${PLAZA_DEV_CHANNEL_TEST_IMAGE:-nousresearch/hermes-sandbox@sha256:c7d8607d076f26a64e0bd6828f74e1764af43fe3281368188459bb693bfa7567}"
server_started=false

cleanup() {
  if [ "$server_started" = true ]; then
    docker rm -f "$server" >/dev/null 2>&1 || true
  fi
  if [ -n "$fixture" ]; then
    rm -rf "$fixture"
  fi
  rm -rf "$prefix"
}
trap cleanup EXIT
fixture="$(mktemp -d "${TMPDIR:-/tmp}/plaza-dev-channel-fixture.XXXXXX")"
server="plaza-dev-channel-$(basename "$fixture")"

for command in cargo curl docker; do
  command -v "$command" >/dev/null || {
    printf 'required command not found: %s\n' "$command" >&2
    exit 1
  }
done
if ! docker info >/dev/null 2>&1; then
  echo 'Docker daemon access is required for the isolated update server' >&2
  exit 1
fi

mkdir -p "$fixture/ui" "$fixture/server" "$fixture/folder"
printf 'signed dev-channel update\n' > "$fixture/ui/index.html"
printf '%064d\n' 1 > "$fixture/signing-key"

invalid_prefix="$fixture/invalid-install"
if "$root/scripts/install-dev.sh" "$invalid_prefix" "$fixture/missing-desktop-dir" \
  >"$fixture/invalid-install.stdout" 2>"$fixture/invalid-install.stderr"; then
  echo 'installer accepted a missing desktop binary directory' >&2
  exit 1
fi
if [ -e "$invalid_prefix" ]; then
  echo 'installer modified the prefix before validating arguments' >&2
  exit 1
fi

"$root/scripts/install-dev.sh" "$prefix"
test "$("$prefix/bin/plaza-dev" supervisor-check)" = 'plaza-supervisor-v1'

# Build a distinct candidate with the same features and debug assertions as the installed CLI.
host_target="$(rustc -vV | sed -n 's/^host: //p')"
target_dir="$root/target/dev-channel"
(
  cd "$root"
  CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_DEBUG_ASSERTIONS=true CARGO_PROFILE_DEV_OPT_LEVEL=1 \
    CARGO_PROFILE_DEV_PANIC=unwind CARGO_PROFILE_DEV_STRIP=symbols \
    cargo build --locked --target "$host_target" --target-dir "$target_dir" \
      --features dev-channel,otel-export --bin plaza
)
cp "$target_dir/$host_target/debug/plaza" "$fixture/backend"
if cmp -s "$fixture/backend" "$prefix/bin/plaza"; then
  echo 'candidate backend is identical to the installed executable' >&2
  exit 1
fi

public_key="$("$prefix/bin/plaza-dev" public-key "$fixture/signing-key")"
"$prefix/bin/plaza-dev" publish \
  --version e2e-v1 \
  --frontend "$fixture/ui" \
  --backend "$fixture/backend" \
  --key "$fixture/signing-key" \
  --out "$fixture/server"

docker run --detach --rm --name "$server" --entrypoint python3 \
  --publish 127.0.0.1::18878 --volume "$fixture/server:/update:ro" "$image" \
  -m http.server 18878 --bind 0.0.0.0 --directory /update >/dev/null
server_started=true
port_mapping="$(docker port "$server" 18878/tcp | head -n 1)"
host_port="${port_mapping##*:}"
endpoint="http://127.0.0.1:${host_port}"

ready=false
for _ in $(seq 1 50); do
  if curl --noproxy '*' --fail --silent "$endpoint/manifest.json" >/dev/null; then
    ready=true
    break
  fi
  sleep 0.1
done
if [ "$ready" != true ]; then
  echo 'Docker-hosted update endpoint did not become ready' >&2
  exit 1
fi

state="$prefix/state"
app="$prefix/bin/plaza"
"$prefix/bin/plaza-dev" configure "$state" "$endpoint" "$public_key"
"$prefix/bin/plaza-dev" check "$state"
"$prefix/bin/plaza-dev" apply "$state" "$app" --cli-backend
cmp "$fixture/backend" "$app"
test "$("$app" --dev-health-check)" = 'plaza-dev-health-v1'
test "$(cat "$state/frontend/e2e-v1/index.html")" = 'signed dev-channel update'
"$app" init "$prefix/app-state" demo "$fixture/folder"
"$app" status "$prefix/app-state" >/dev/null

cp "$app" "$fixture/applied-backend"
cp "$state/frontend/current" "$fixture/applied-frontend-pointer"
printf 'corrupted artifact' >> "$fixture/server/bundle.json"
if "$prefix/bin/plaza-dev" apply "$state" "$app" --cli-backend \
  >"$fixture/corrupt.stdout" 2>"$fixture/corrupt.stderr"; then
  echo 'corrupted update was unexpectedly applied' >&2
  exit 1
fi
if ! grep -Fq 'artifact size does not match the manifest' "$fixture/corrupt.stderr"; then
  echo 'corrupted update failed for an unexpected reason' >&2
  cat "$fixture/corrupt.stderr" >&2
  exit 1
fi
cmp "$fixture/applied-backend" "$app"
cmp "$fixture/applied-frontend-pointer" "$state/frontend/current"

echo 'headless signed flash and corrupt-artifact rejection passed'
