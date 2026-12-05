FROM rust:1.93-bookworm@sha256:7c4ae649a84014c467d79319bbf17ce2632ae8b8be123ac2fb2ea5be46823f31 AS build
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked

FROM debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e
RUN apt-get update \
    && apt-get install -y --no-install-recommends git python3 \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /build/target/release/agentowners /usr/local/bin/agentowners
COPY tests/replay.py /usr/local/share/agentowners/replay.py
ENTRYPOINT ["python3", "/usr/local/share/agentowners/replay.py", "/usr/local/bin/agentowners"]
