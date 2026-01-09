FROM rust:latest as builder

WORKDIR /usr/src/maslvs
COPY . .
RUN cargo build --release

FROM debian:bookworm-slim

# Install net-tools for ifconfig, iproute2 for ip, etc.
RUN apt-get update && apt-get install -y iproute2 net-tools inetutils-ping curl netcat-openbsd procps iptables && rm -rf /var/lib/apt/lists/*

COPY --from=builder /usr/src/maslvs/target/release/maslvs /usr/local/bin/maslvs

WORKDIR /app
ENV RUST_LOG=debug
# Auto-apply iptables rule to prevent Kernel Reset on port 80, then start LB
CMD ["/bin/bash", "-c", "iptables -A INPUT -p tcp --dport 80 -j DROP && maslvs --config /app/config.yaml"]
