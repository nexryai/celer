# Build against the Debian 12 glibc and GTK ABI for the published packages.
FROM rust:1.100.1-bookworm AS toolchain
RUN apt-get update \
    && apt-get install -y --no-install-recommends pkgconf libgtk-3-dev libgtk-layer-shell-dev \
    && rm -rf /var/lib/apt/lists/* \
    && rustup component add rustfmt clippy
ENV CARGO_BUILD_JOBS=2
WORKDIR /src

FROM toolchain AS build
COPY Cargo.toml Cargo.lock ./
COPY src/ src/
COPY assets/ assets/
# A cached Cargo target may be newer than source timestamps preserved by COPY.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target,sharing=locked \
    find src assets -type f -exec touch {} + \
    && touch Cargo.toml Cargo.lock \
    && cargo fmt --check \
    && cargo clippy --locked --all-targets -- -D warnings \
    && cargo test --locked \
    && cargo build --release --locked \
    && install -Dm755 target/release/celer /out/celer

FROM scratch AS artifact
COPY --from=build /out/celer /celer
