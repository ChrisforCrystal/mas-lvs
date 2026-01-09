# Research: Architecture for L4 LB MVP

**Status**: Research Complete
**Date**: 2026-01-08

## Decision: Userspace Packet Handling (via `pnet` or `socket2`)

For the MVP of `maslvs`, we will implement a **Userspace Packet Forwarding** engine using Raw Sockets (likely `libpnet` for convenience or `socket2` `AF_PACKET` on Linux).

### Rationale

1.  **Alignment with "LVS NAT"**: The requirement explicitly asks for NAT behavior (modifying IP/TCP headers). A standard TCP Proxy (Tokio `TcpStream`) terminates the connection and re-originates it, which is "L7 Proxying" acting at L4. While valid, it differs from the LVS/DPVS architecture.
2.  **Performance vs Complexity**:
    - **XDP/eBPF**: Best performance, but high complexity for an MVP (requires BPF verifier fights, kernel limits).
    - **DPDK**: Best performance, but very high complexity (userspace drivers, dedicated cores).
    - **Userspace Raw Sockets**: Good balance. Slower than Kernel, but fast enough for 10k concurrency and initial MVP. Allows using standard Rust verification tools.
3.  **Rust Ecosystem**: `libpnet` provides a safe wrapper for packet manipulation.

### Alternatives Considered

#### Option A: Tokio Async Proxy (TcpStream)

- **Pros**: Extremely simple, very safe, mature ecosystem.
- **Cons**: Hides Client IP (unless using Proxy Protocol, which RS must support). Not true "Network Layer" load balancing.
- **Verdict**: Rejected for "Core" MVP because it defeats the purpose of learning/building "LVS-like" logic.

#### Option B: XDP (eBPF) with Aya

- **Pros**: True kernel bypass speed.
- **Cons**: Complexity of implementation for a "Minimal MVP" is high. Debugging is harder.
- **Verdict**: Valid upgrade path, but maybe too much for step 1.

### Technical Implementation Details

- **Capture**: `AF_PACKET` (Linux) or Tun/Tap.
- **Packet Loop**: Reading raw bytes from wire.
- **Parsing**: Parse Ethernet -> IP -> TCP/UDP.
- **Lookup**: Session Table (HashMap/LRU) based on 5-tuple.
- **Modification**: Recalculate IP/TCP Checksums (Critical!).
- **Injection**: Write back to wire.
