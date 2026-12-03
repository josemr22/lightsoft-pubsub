# Edition 2024 needs Rust 1.85+; the `1` tag tracks the latest stable release.
FROM rust:1-bookworm AS builder
WORKDIR /app

# Build dependencies against stub sources first so this layer is cached
# until Cargo.toml or Cargo.lock change.
COPY Cargo.toml Cargo.lock ./
RUN mkdir src \
    && echo "fn main() {}" > src/main.rs \
    && echo "" > src/lib.rs \
    && cargo build --release --locked \
    && rm -rf src

COPY src ./src
# Cargo compares mtimes; stubs written above may look newer than the real sources.
RUN touch src/main.rs src/lib.rs && cargo build --release --locked

FROM debian:bookworm-slim
RUN useradd --system --no-create-home --shell /usr/sbin/nologin pubsub
COPY --from=builder /app/target/release/lightsoft-pubsub /usr/local/bin/lightsoft-pubsub
USER pubsub
EXPOSE 8080
ENTRYPOINT ["lightsoft-pubsub"]
