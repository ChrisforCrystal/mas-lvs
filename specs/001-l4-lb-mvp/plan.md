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

> Added based on performance analysis and user feedback (2026-01-08).

### 1. Performance Analysis: The "Interrupt Storm" Bottleneck

The current MVP uses Userspace Packet Forwarding (`libpnet` / `AF_PACKET`). While simple, it suffers from the "Interrupt Storm" problem under high load (e.g., 10Gbps):

- **Mechanism**: Each packet triggers a hardware interrupt -> CPU pauses -> Context Switch to Kernel -> Copy data to Userspace -> Context Switch to User.
- **Consequence**: CPU spends most time saving/restoring context and polluting L1/L2 caches, rather than processing packets.
- **Result**: Low throughput (100k-500k PPS) and high latency jitter.

### 2. Evolution Path A: Cloud Native High Performance (Recommended)

**Technology**: **XDP (eXpress Data Path) & eBPF**

- **Architecture**:
  - **In-Driver Hook**: Run packet processing logic (NAT) directly in the network driver _before_ the OS allocates `sk_buff`.
  - **Cooperative Polling (NAPI)**: Leverages Linux NAPI to batch process packets in SoftIRQ context, reducing interrupt frequency.
  - **eBPF Maps**: Replace `DashMap` in userspace with `LRU_HASH` or `HASH` maps in kernel space for Session Table.
- **Pros**:
  - **Performance**: 5M-10M PPS (接近 DPDK).
  - **Safety**: Verified by kernel verifier.
  - **Coexistence**: Can run alongside standard Linux applications (does not exclusive lock NIC).
- **Next Step**: Migrate Data Plane (`src/core/lb.rs`) to `aya-rs` (Rust eBPF framework).

### 3. Evolution Path B: Telco-Grade Extreme Performance

**Technology**: **DPDK (Data Plane Development Kit)**

- **Architecture**:
  - **Kernel Bypass**: Map NIC registers directly to userspace memory.
  - **True Polling (PMD)**: Dedicated CPU core runs a `while(true)` loop, checking NIC ring buffers continuously.
  - **Zero Interrupts**: CPU is never interrupted; it proactively fetches data.
- **Pros**:
  - **Performance**: 14M+ PPS (Line Rate for 10G/40G).
- **Cons**:
  - **Complexity**: High development and debugging cost.
  - **Resource**: Requires dedicated CPU cores (100% usage even when idle).
