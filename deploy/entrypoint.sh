#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# First start: make the node's state with a fixed port and no public relays, then run it.
set -eu
if [ ! -f "$PLAZA_STATE/config.toml" ]; then
  plazad init --state "$PLAZA_STATE" --name "${PLAZA_NAME:-plaza}"
  sed -i -e 's/^listen_port = 0$/listen_port = 22000/' \
         -e 's/^relay = "default"$/relay = "disabled"/' "$PLAZA_STATE/config.toml"
fi
mkdir -p /data
exec plazad daemon --state "$PLAZA_STATE"
