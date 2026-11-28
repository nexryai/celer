FROM fedora:44 AS toolchain
RUN dnf -y install cargo rustfmt clippy gcc pkgconf-pkg-config gtk3-devel gtk-layer-shell-devel \
    && dnf clean all
ENV CARGO_BUILD_JOBS=2
WORKDIR /src

FROM toolchain AS build
COPY Cargo.toml Cargo.lock ./
COPY src/ src/
COPY assets/ assets/
# A cached Cargo target may be newer than source timestamps preserved by COPY.
RUN --mount=type=cache,target=/root/.cargo/registry \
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
