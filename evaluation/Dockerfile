# Build from the repository root: docker build -f evaluation/Dockerfile -t agentowners-eval .
FROM rust:1.93-bookworm@sha256:7c4ae649a84014c467d79319bbf17ce2632ae8b8be123ac2fb2ea5be46823f31 AS build
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked

FROM node:22-bookworm-slim@sha256:be979e5523c76fa4d5ca4ebd3099078f220aa47ec39c48ad5b5df9314debd6eb
RUN npm install --global @earendil-works/pi-coding-agent@1.8.0 \
    && pi --version
COPY --from=build /build/target/release/agentowners /usr/local/bin/agentowners
ENV HOME=/tmp/agent-home \
    PI_CODING_AGENT_DIR=/tmp/pi-config \
    PI_CODING_AGENT_SESSION_DIR=/tmp/pi-sessions \
    PI_OFFLINE=1
WORKDIR /opt/eval
COPY evaluation/pi_smoke.mjs evaluation/delivery.mjs evaluation/cases.json ./
COPY evaluation/skills ./skills
COPY evaluation/repo ./repo
COPY evaluation/opaque ./opaque
USER node
ENTRYPOINT ["node"]
CMD ["/opt/eval/pi_smoke.mjs"]
