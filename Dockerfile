# syntax=docker/dockerfile:1

FROM rust:1.90-slim AS builder

WORKDIR /src
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates ./crates
COPY migrations ./migrations
COPY xtask ./xtask

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p neohub-server \
    && cp target/release/neohub-server /usr/local/bin/neohub-server

FROM gcr.io/distroless/cc-debian12:nonroot

COPY --from=builder /usr/local/bin/neohub-server /usr/local/bin/neohub-server

USER nonroot:nonroot
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/neohub-server"]
CMD ["serve"]
