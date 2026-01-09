# Quickstart: Build & Run maslvs MVP

## Prerequisites

- **Rust**: Stable (1.75+)
- **Linux**: Kernel 5.4+ (Netfilter/Raw Socket support)
- **Root Privileges**: Required for Raw Socket access.

## Build

```bash
cargo build --release
```

## Configuration

Create a `config.yaml` file:

```yaml
log_level: "info"
services:
  - name: "http-service"
    protocol: "tcp"
    address: "10.0.0.100" # VIP
    port: 80
    scheduler: "rr"
    real_servers:
      - address: "192.168.1.10"
        port: 80
      - address: "192.168.1.11"
        port: 80
```

## Running

```bash
# Must run as root to access raw sockets/network capabilities
sudo ./target/release/maslvs --config config.yaml
```

## Verification

### 1. Setup Environment

Ensure the machine has the VIP alias added to loopback or dummy interface so it accepts packets for `10.0.0.100`:

```bash
sudo ip addr add 10.0.0.100/32 dev lo
```

### 2. Test Client

Send requests to the VIP:

```bash
curl http://10.0.0.100
```
