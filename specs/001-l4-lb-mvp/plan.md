# Implementation Plan: 高性能 L4 负载均衡 MVP (maslvs)

**Branch**: `001-l4-lb-mvp` | **Date**: 2026-01-08 | **Spec**: [specs/001-l4-lb-mvp/spec.md](specs/001-l4-lb-mvp/spec.md)
**Input**: Feature specification from `specs/001-l4-lb-mvp/spec.md`

## Summary

实现一个基于 Rust 的高性能 Layer 4 负载均衡器 MVP。为了满足 "LVS NAT" 模式的需求，我们将采用 **Userspace Packet Forwarding** 架构 (基于 `libpnet` 或 `socket2/AF_PACKET`)。这种方式允许我们在用户空间直接操作 IP/TCP 报文头，实现真正的 DNAT/SNAT，同时利用 Rust 的安全性。虽然性能略逊于 Kernel Bypass (XDP)，但对于 MVP 阶段（10k 并发）足够，且大大降低了开发和部署复杂度。

## Technical Context

**Language/Version**: Rust 2021 (Stable 1.75+)
**Primary Dependencies**:

- `clap` (CLI)
- `libpnet` (Packet I/O & Parsing)
- `tokio` (Async Runtime for Control Plane / Signals - optional for Data Plane if polling)
- `config` / `serde` (Configuration)
  **Storage**: N/A (In-memory Session Table)
  **Testing**:
- `cargo test`: Unit tests for Scheduler, Session Table.
- `Root` Privileges Integration Test: Validating packet forwarding using `veth` pairs or dummy interfaces.
  **Target Platform**: Linux (Requires raw socket capabilities)
  **Project Type**: Single Systems Binary
  **Performance Goals**: MVP target is functionality correctness with reasonable PPS.
  **Constraints**:
- Requires `CAP_NET_RAW` or root.
- Linux only.

## Constitution Check

_GATE: Must pass before Phase 0 research. Re-check after Phase 1 design._

- [x] **I. Performance First**: Chosen Raw Sockets over proxying to ensure minimal overhead and correct L4 semantics.
- [x] **II. Simplicity & MVP**: Userspace is simpler than XDP/DPDK.
- [x] **III. Reliability & Safety**: Rust strong typing for packet parsing.
- [x] **IV. Observability**: Integrated basic metrics counters.
- [x] **V. Test-Driven**: Unit tests for core logic included.

## Project Structure

### Documentation (this feature)

```text
specs/001-l4-lb-mvp/
├── plan.md              # This file
├── research.md          # Architecture Decision (Userspace Packet Fwd)
├── data-model.md        # Core Entities (VS, RS, Session)
├── quickstart.md        # Run Guide
├── contracts/           # Config Schema
│   └── config-schema.yaml
└── tasks.md             # Pending creation
```

### Source Code (repository root)

```text
src/
├── main.rs              # Entry point
├── config.rs            # Config loading
├── core/                # Core Logic
│   ├── mod.rs
│   ├── lb.rs            # Load Balancer Engine (Packet Loop)
│   ├── packet.rs        # Packet Parsing/Modification wrappers
│   ├── scheduler.rs     # Scheduling Algos (RR, LC)
│   ├── session.rs       # Connection Tracking
│   └── types.rs         # VS, RS Definitions
└── utils/               # Helper utilities

tests/
├── common/              # Network test helpers
└── integration_test.rs  # End-to-end packet flow tests
```

**Structure Decision**: Single binary structure.

## Complexity Tracking

> **Fill ONLY if Constitution Check has violations that must be justified**

| Violation          | Why Needed                          | Simpler Alternative Rejected Because                     |
| ------------------ | ----------------------------------- | -------------------------------------------------------- |
| Raw Sockets / Root | NAT requires IP header modification | Standard Sockets cannot modify IP headers (only Payload) |

## Phase Next: High Performance Evolution (Roadmap)

> **Decision (2026-01-08)**: Proceed with **Path A (XDP & eBPF)** using `aya-rs`.

### 1. Selected Tech: XDP (eXpress Data Path)

We will migrate the Data Plane from Userspace (Raw Sockets) to Kernel Space (XDP).

- **Architecture**:
  - **Hook Point**: Network Driver (XDP_DRV) or Generic (XDP_GENERIC).
  - **Memory**: No `sk_buff` allocation. Direct access to packet data (`xdp_buff`).
  - **Action**: `XDP_TX` (Hairpin back) or `XDP_REDIRECT` (Forward to another NIC/CPU).
  - **User/Kernel Split**:
    - **Control Plane (User)**: Rust application manages specific Maps (Session Table, VIP Table).
    - **Data Plane (Kernel)**: eBPF program performs Lookup, NAT, and Forwarding.

### 2. Why XDP instead of TC (Traffic Control)?

While TC (Traffic Control) also supports eBPF (`classifier` / `action`), XDP is superior for our specific **L4 Load Balancing** use case:

| Feature           | XDP                                  | TC (Traffic Control)                     |
| :---------------- | :----------------------------------- | :--------------------------------------- |
| **Hook Position** | **Earliest Possible** (Driver Level) | Later (After `sk_buff` allocation)       |
| **Pkt Object**    | `xdp_md` (Raw Frames)                | `__sk_buff` (Kernel Metadata)            |
| **Allocation**    | **Zero Allocation** (No `sk_buff`)   | Requires `sk_buff` allocation (Heavy)    |
| **Performance**   | **10M - 20M PPS**                    | 2M - 5M PPS                              |
| **Write Access**  | Full Packet Modification             | Packet Modification supported            |
| **Use Case**      | **DDoS, LB, Firewall (Early Drop)**  | Container Networking, QoS, Observability |

**Key Rationale**:
The primary bottleneck in high-performance networking is **memory allocation** (creating the `sk_buff` metadata structure for every packet).

- **XDP** runs _before_ the kernel allocates `sk_buff`. If we modify and forward the packet here, we completely avoid the overhead of the Linux networking stack.
- **TC** runs _after_ the kernel has already allocated `sk_buff` and parsed basic metadata. For a pure "Packet In -> Packet Out" Load Balancer, this metadata overhead is unnecessary waste.

Therefore, **XDP is the optimal choice for an L4 Load Balancer** prioritizing raw throughput and low latency.
