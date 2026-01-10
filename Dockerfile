FROM rust:latest as builder

# Switch to nightly for build-std (XDP requirement)
RUN rustup toolchain install nightly && \
    rustup default nightly && \
    rustup component add rust-src

# Install dependencies for BPF compilation (Cached layer)
RUN apt-get update && apt-get install -y llvm clang libelf-dev

# Install bpf-linker (Cached layer)
RUN cargo install bpf-linker

WORKDIR /usr/src/maslvs
COPY . .

# Build workspace (this triggers build.rs for XDP)
RUN cargo build --release

FROM debian:bookworm-slim

# Install net-tools for verification
# Install net-tools for verification
RUN apt-get update && apt-get install -y iproute2 net-tools inetutils-ping curl netcat-openbsd procps iptables ca-certificates ethtool && rm -rf /var/lib/apt/lists/*

COPY --from=builder /usr/src/maslvs/target/release/maslvs /usr/local/bin/maslvs

WORKDIR /app
ENV RUST_LOG=info

# Default to valid config path, manageable via docker-compose volume
CMD ["maslvs", "--config", "/app/config.yaml", "--mode", "xdp"]
