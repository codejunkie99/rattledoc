# syntax=docker/dockerfile:1
# Ultra-light RattleDoc v2.3.0 REST API Container (~25 MB vs ~1.2 GB Gotenberg/Chromium!)
# Usage:
#   docker build -t rattledoc:2.3.0 .
#   docker run -p 18420:18420 -e RATTLEDOC_RATE_LIMIT=0 rattledoc:2.3.0

FROM rust:1.85-bookworm AS builder
WORKDIR /src
COPY assets ./assets
COPY rust-engine ./rust-engine
RUN cargo build --release --manifest-path rust-engine/Cargo.toml

FROM debian:bookworm-slim AS runtime
RUN apt-get update -qq && \
    apt-get install -y --no-install-recommends ca-certificates fonts-noto-core && \
    rm -rf /var/lib/apt/lists/*
COPY --from=builder /src/rust-engine/target/release/rattledoc /usr/local/bin/rattledoc
ENV HOST=0.0.0.0 \
    PORT=18420 \
    RATTLEDOC_RATE_LIMIT=0
EXPOSE 18420
ENTRYPOINT ["/usr/local/bin/rattledoc", "serve"]
