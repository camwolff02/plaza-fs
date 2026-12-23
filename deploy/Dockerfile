# SPDX-License-Identifier: AGPL-3.0-only
# Builds plazad and plaza in one stage and copies them into a small runtime image.
# deploy/ca/ may hold extra *.crt roots for a build behind a TLS-inspecting proxy.
# That folder is gitignored apart from its .gitignore, so no certificate is ever committed.
FROM rust:1.100.1 AS build
COPY deploy/ca/ /usr/local/share/ca-certificates/
RUN update-ca-certificates
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p plaza-cli --bins

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/plazad /src/target/release/plaza /usr/local/bin/
COPY deploy/entrypoint.sh /usr/local/bin/plaza-entrypoint
ENV PLAZA_STATE=/state
VOLUME ["/state", "/data"]
ENTRYPOINT ["/usr/local/bin/plaza-entrypoint"]
