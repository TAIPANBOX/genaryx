# The Genaryx console image (CLAUDE.md invariant 52): the console, its web UI,
# the four tools it EXECUTES rather than calls, and the two engines its proofs
# run. Published by .github/workflows/release.yml on a v* tag.
#
# The console reaches money, policy and identity over HTTP, but it reaches
# qryx, mockryx, verdryx and engram by spawning them: `engram-mcp` speaks MCP
# over stdio to a child process, and the other three are shelled out to. A
# sidecar cannot be another container's stdin, so these binaries are in this
# image or the Crypto, Drills, Quality and Memory tabs are empty.
#
# The four tools arrive as named build contexts, each at the commit the
# workflow's env block pins, so this repository is the build context and
# .dockerignore applies:
#
#   docker buildx build \
#     --build-context qryx=../qryx --build-context mockryx=../mockryx \
#     --build-context verdryx=../verdryx --build-context engram=../engram \
#     -t genaryx:dev .
#
# A build without the four contexts fails at the first COPY that names one,
# rather than producing a console with no tools.
#
# Until this file existed the image was composed by stack-k8s
# (images/console.Dockerfile there), under stack-k8s's own version.

# --- the console's own web assets -------------------------------------------
FROM node:22-slim@sha256:5ec23b7c622b00547753bc6ffd78085dd868a68aeb41c8e0a1418f033e13d96d AS web
WORKDIR /w
# The lockfile is the only source of versions, and pnpm itself is pinned by
# version and by the sha512 of its tarball (package.json `packageManager`), so
# corepack refuses another one.
COPY apps/web/package.json apps/web/pnpm-lock.yaml ./
RUN corepack enable \
 && corepack prepare "$(sed -n 's/.*"packageManager": "\(.*\)".*/\1/p' package.json)" --activate \
 && pnpm install --frozen-lockfile
COPY apps/web/ ./
# `--mode web` is which PRODUCT this bundle is: it loads .env.web, whose
# VITE_GENARYX_API=/api is what makes the bundle talk to genaryx-web. The demo
# build (`build:demo`, `--mode mock`) never reaches this image;
# scripts/release-publishes-only-on-a-tag.sh refuses either name here.
RUN pnpm exec tsc && pnpm exec vite build --mode web

# --- the console binary -----------------------------------------------------
FROM rust:1.100.1-slim@sha256:391b75c3f92c9be38199a8c5b93a4e05394f1b33e288aac99f327706f918a578 AS rust
WORKDIR /src
RUN apt-get update \
 && apt-get install -y --no-install-recommends pkg-config libssl-dev ca-certificates \
 && rm -rf /var/lib/apt/lists/*
COPY . ./
# The compiler in the image is the one rust-toolchain.toml names, and rustup
# is told to use the installed one, so it does not read the file and fetch the
# components it lists during a release build. A bump of one without the other
# stops here.
ENV RUSTUP_TOOLCHAIN=1.100.1
RUN want=$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml) \
 && rustc --version | grep -q "^rustc $want " \
 && cargo build --release --locked -p genaryx-web

# --- the Go tools the console shells out to ---------------------------------
FROM golang:1.27.5-alpine@sha256:373193bcdbf03ded14f4fce730caddd5fd877bebf719d7829c50a75589e45c8d AS gotools
# A digest outranks the tag beside it, so a bump that moved the tag alone would
# keep the old Go under the new name. This line stops that build.
RUN test "$(go env GOVERSION)" = go1.27.5
ENV GOTOOLCHAIN=auto
WORKDIR /src
COPY --from=qryx . ./qryx/
COPY --from=mockryx . ./mockryx/
RUN cd qryx    && CGO_ENABLED=0 go build -trimpath -ldflags="-s -w" -o /out/qryx    ./cmd/qryx \
 && cd ../mockryx && CGO_ENABLED=0 go build -trimpath -ldflags="-s -w" -o /out/mockryx ./cmd/mockryx

# --- the two engines the console's proofs run -------------------------------
# A proof is only as good as the engine behind it (invariants 40 and 41), so
# these are copied from the images the stack runs, by digest, and named in the
# labels below. When a stack moves either plane, this repository cuts a patch
# release with the new pin.
FROM ghcr.io/taipanbox/wardryx:v2.10.1@sha256:74d1eb337b97991b967e3eaaa2f479470b7e42059ce9e6f2507421c2239ef8c7 AS wardryx-engine
FROM ghcr.io/taipanbox/tokenfuse:v1.37.0@sha256:ce2f92c6f630f5673921a3bec2f4cd52615429cdb8ead29e10b5cce949d1978e AS tokenfuse-engine
# The Record tab (invariant 54) packs the store with `trailryx-node read
# --pack` and checks the pack with `trailryx-verify`, so both come from the
# trailryx release whose crates crates/api pins (scripts/record-pin-is-the-image.sh
# holds the two equal). They are statically linked (musl).
FROM ghcr.io/taipanbox/trailryx-node:v1.9.0@sha256:04232c404843939ec4475339dceb2314e7d6076b42cf9c546018fd0098ff2f59 AS trailryx-engine

# --- runtime ----------------------------------------------------------------
FROM python:3.14-slim@sha256:f184ac0582d6fbb935f7398493e0e2dc0a378afb0ee0ce9fe9cf42529e419f76
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates libssl3 \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --home /var/lib/stack stack \
 && mkdir -p /var/lib/stack /var/lib/stack/events \
 && chown -R stack:stack /var/lib/stack
LABEL org.opencontainers.image.title="genaryx"
# The source label links the package to this repository on its first push, as
# vouchryx's does, so a package created by this repository's workflow takes the
# repository's public visibility. `publish` still checks a stranger can pull it.
LABEL org.opencontainers.image.source="https://github.com/TAIPANBOX/genaryx"
LABEL org.opencontainers.image.licenses="Apache-2.0"
LABEL dev.taipanbox.engine.wardryx="v2.10.1@sha256:74d1eb337b97991b967e3eaaa2f479470b7e42059ce9e6f2507421c2239ef8c7"
LABEL dev.taipanbox.engine.tokenfuse="v1.37.0@sha256:ce2f92c6f630f5673921a3bec2f4cd52615429cdb8ead29e10b5cce949d1978e"
LABEL dev.taipanbox.engine.trailryx="v1.9.0@sha256:04232c404843939ec4475339dceb2314e7d6076b42cf9c546018fd0098ff2f59"

# The two Python tools, installed as real commands (`verdryx`, `engram-mcp`).
# `[traces]` is pyarrow: `verdryx slo` reads the gateway's Parquet traces.
# Pinned to the version verdryx's own lock tests.
COPY --from=verdryx . /opt/verdryx/
COPY --from=engram  . /opt/engram/
RUN pip install --no-cache-dir '/opt/verdryx[traces]' 'pyarrow==25.0.1' /opt/engram \
 && rm -rf /root/.cache

COPY --from=gotools /out/qryx    /usr/local/bin/qryx
COPY --from=gotools /out/mockryx /usr/local/bin/mockryx
COPY --from=wardryx-engine /usr/local/bin/service /usr/local/bin/wardryx
COPY --from=tokenfuse-engine /usr/local/bin/tokenfuse /usr/local/bin/tokenfuse
COPY --from=trailryx-engine /usr/local/bin/trailryx-node /usr/local/bin/trailryx-node
COPY --from=trailryx-engine /usr/local/bin/trailryx-verify /usr/local/bin/trailryx-verify
COPY --from=rust /src/target/release/genaryx-web /usr/local/bin/genaryx-web
COPY --from=web  /w/dist /srv/ui

# Where the console keeps its own state (operator record, passkeys) and where
# the shared event volume is mounted. Both are volumes: an image that carried
# either would be an image that carried a credential.
ENV HOME=/var/lib/stack
VOLUME ["/var/lib/stack"]
EXPOSE 7420
# Numeric, because runAsNonRoot cannot verify a user name.
USER 10001:10001
# Binds wide inside the container on purpose: the network around it keeps it
# off the internet, not a loopback bind that would also hide it from probes.
ENTRYPOINT ["/usr/local/bin/genaryx-web", "serve", "--bind", "0.0.0.0:7420", "--ui", "/srv/ui"]
