# maslvs: Rust L4 Load Balancer MVP

High-performance Layer 4 (TCP/UDP) Load Balancer in Rust using Userspace Packet Forwarding.

## Features (MVP)

- **Protocols**: TCP & UDP NAT Forwarding
- **Scheduler**: Weighted Round Robin (Stateless/Atomic)
- **Performance**: Zero-copy packet mutation (where possible), Multithreaded via OS/NIC queues (single thread MVP loop)
- **Observability**: Basic packet/session counters

## Build & Run

### Prerequisites

- Rust (Stable)
- Linux (for valid network interfaces, though compiles on Mac)
- Root/sudo privileges (for Raw Sockets)

### Build

```bash
cargo build --release
```

### Config

Create `config.yaml`:

```yaml
log_level: "info"
services:
  - name: "web-service"
    address: "10.0.0.100"
    port: 80
    protocol: "tcp"
    scheduler: "rr"
    real_servers:
      - address: "192.168.1.10"
        port: 8080
        weight: 1
      - address: "192.168.1.11"
        port: 8080
        weight: 1
```

### Run

```bash
sudo ./target/release/maslvs --config config.yaml
```

## Architecture

- `src/core/packet.rs`: Abstraction over pnet (TCP/UDP)
- `src/core/lb.rs`: Main Event Loop
- `src/core/session.rs`: Connection Tracking (Conntrack)

## Verification

Run tests:

```bash
cargo test
```
