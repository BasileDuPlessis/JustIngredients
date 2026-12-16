# syntax=docker/dockerfile:1.6

# Builder and runtime use the same Debian release so the binary links against the
# exact library versions installed at runtime. Bump both together, and keep the Rust
# version in sync with rust-toolchain.toml.
FROM rust:1.99-slim-trixie AS builder

WORKDIR /app

# A C compiler for ring (TLS is rustls only: no OpenSSL to link, IMP-034)
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
       build-essential \
    && rm -rf /var/lib/apt/lists/*

# Built from the repository root (`docker build -f server/deploy/Dockerfile .`): the server
# uses the shared business rules of ../domain by path. Same layout as the repository.
COPY server/Cargo.toml server/Cargo.lock ./server/
COPY domain/Cargo.toml ./domain/
WORKDIR /app/server

# Dependencies first, against placeholder sources: this layer is reused (CI layer cache) as long
# as the manifests and Cargo.lock do not change, so a code change only rebuilds our crates.
RUN mkdir -p src ../domain/src \
    && echo 'fn main() {}' > src/main.rs \
    && touch src/lib.rs ../domain/src/lib.rs \
    && cargo build --release \
    && rm -rf src ../domain/src

COPY domain/src ../domain/src
COPY server/src ./src
COPY server/build.rs ./
# The schema migrations are embedded into the binary (sqlx::migrate!)
COPY server/migrations ./migrations
# The extraction prompt and schema are compiled into the binary (include_str!)
COPY server/config ./config
COPY server/locales ./locales
COPY server/.sqlx ./.sqlx

# COPY keeps the files' times, which can be older than the placeholder build: touch them so
# cargo rebuilds the crates.
RUN touch src/main.rs src/lib.rs ../domain/src/*.rs \
    && cargo build --release \
    && strip --strip-unneeded target/release/just-ingredients

FROM debian:trixie-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
       ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=builder /app/server/target/release/just-ingredients /usr/local/bin/just-ingredients

# Fail the build instead of shipping an image whose binary cannot start.
RUN ! ldd /usr/local/bin/just-ingredients | grep 'not found'

ENV RUST_LOG=info,sqlx=warn

CMD ["just-ingredients"]
