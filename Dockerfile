# syntax=docker/dockerfile:1
# FashionablyQuick: sync relay + web app in one small, distroless image.
#
#   docker build -t fashionablyquick .
#
# Stages: the WebAssembly core and the web app build once on the build machine; the server is
# cross-compiled for each target platform (linux/amd64, linux/arm64); the final image is
# distroless (no shell, no package manager) and runs as uid 1000, which also matches the
# 0.1.0 image's `node` user, so an existing `closet` volume stays readable.

ARG RUST_VERSION=1
ARG WASM_BINDGEN_VERSION=0.2.130

# ---- WebAssembly core (platform independent) ----
FROM --platform=$BUILDPLATFORM rust:${RUST_VERSION}-slim-bookworm AS wasm
ARG WASM_BINDGEN_VERSION
RUN apt-get update && apt-get install -y --no-install-recommends clang && rm -rf /var/lib/apt/lists/* \
 && rustup target add wasm32-unknown-unknown \
 && cargo install --locked wasm-bindgen-cli --version ${WASM_BINDGEN_VERSION}
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY server ./server
COPY i18n ./i18n
# Workspace member (not built here; cargo needs it to resolve the workspace).
COPY native/Cargo.toml native/build.rs ./native/
COPY native/src ./native/src
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    cargo build --locked -p fq-wasm --profile wasm --target wasm32-unknown-unknown \
 && wasm-bindgen --target web --out-dir /pkg --out-name fq target/wasm32-unknown-unknown/wasm/fq_wasm.wasm

# ---- Web app (platform independent) ----
FROM --platform=$BUILDPLATFORM node:24-bookworm-slim AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY web ./
# The translation catalogs (web/src/i18n.ts imports ../../i18n/en/*.ftl).
COPY i18n /i18n
COPY --from=wasm /pkg ./src/core/pkg
# Fetches the background-removal model and checks its pinned SHA-256.
RUN node scripts/prepare-assets.mjs && npm run build

# ---- Server, cross-compiled for the target platform ----
FROM --platform=$BUILDPLATFORM rust:${RUST_VERSION}-slim-bookworm AS server
ARG TARGETARCH
RUN case "$TARGETARCH" in \
      amd64) echo x86_64-unknown-linux-gnu > /target; gcc=gcc-x86-64-linux-gnu; libc=libc6-dev-amd64-cross ;; \
      arm64) echo aarch64-unknown-linux-gnu > /target; gcc=gcc-aarch64-linux-gnu; libc=libc6-dev-arm64-cross ;; \
      *) echo "unsupported architecture $TARGETARCH" && exit 1 ;; \
    esac \
 && apt-get update && apt-get install -y --no-install-recommends $gcc $libc && rm -rf /var/lib/apt/lists/* \
 && rustup target add "$(cat /target)"
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY server ./server
COPY i18n ./i18n
# Workspace member (not built here; cargo needs it to resolve the workspace).
COPY native/Cargo.toml native/build.rs ./native/
COPY native/src ./native/src
ENV CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc \
    CC_x86_64_unknown_linux_gnu=x86_64-linux-gnu-gcc \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
    CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    cargo build --locked --release -p fq-server --target "$(cat /target)" \
 && cp "target/$(cat /target)/release/fashionablyquick-server" /fashionablyquick-server \
 && mkdir /empty-data

# ---- Runtime ----
FROM gcr.io/distroless/cc-debian12
LABEL org.opencontainers.image.title="FashionablyQuick" \
      org.opencontainers.image.description="Private wardrobe app: end-to-end encrypted sync relay and web app" \
      org.opencontainers.image.source="https://github.com/Lin8x/FashionablyQuick" \
      org.opencontainers.image.licenses="Apache-2.0"
COPY --from=server /fashionablyquick-server /app/fashionablyquick-server
COPY --from=web /web/dist /app/web
# An empty /data owned by uid 1000, so a new named volume starts out writable.
COPY --from=server --chown=1000:1000 /empty-data /data
ENV HOST=0.0.0.0 PORT=3000 DATA_DIR=/data WEB_DIR=/app/web
USER 1000:1000
EXPOSE 3000
VOLUME ["/data"]
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 CMD ["/app/fashionablyquick-server", "healthcheck"]
ENTRYPOINT ["/app/fashionablyquick-server"]
