# Implementation Plan: High Performance XDP Evolution (Phase 2)

**Goal**: Migrate `maslvs` data plane to eBPF/XDP using `aya-rs` to achieve high throughput and low latency.

## 1. Prerequisites (Setup)

- [ ] **P01**: Install dependencies
  - `bpf-linker` (Rust eBPF linker)
  - `cargo-generate` (for aya template)
  - `bpftool` (Kernel BPF introspection)
- [ ] **P02**: Initialize `aya` project structure
  - Creates separate crates: `maslvs-ebpf` (Kernel code) and `maslvs-common` (Shared types).

## 2. Architecture Migration

Refactor current logic into Control Plane (User) and Data Plane (Kernel).

### A. Shared Types (`maslvs-common`)

- [ ] **A01**: Define shared structs (`Vip`, `RealServer`, `SessionKey`) with `#[repr(C)]` for ABI compatibility between User/Kernel.

### B. Data Plane (`maslvs-ebpf`) - Runs in Kernel

- [ ] **B01**: Implement `xdp_firewall`: Basic pass/drop logic.
- [ ] **B02**: Define BPF Maps:
  - `VIP_MAP`: `HashMap<VipIp, VirtualServer>`
  - `SESSION_MAP`: `LRUHashMap<SessionKey, Session>` (Using LRU to handle eviction automatically)
- [ ] **B03**: Implement `lb_ingress`:
  - Extract Packet Headers (Eth/IP/TCP).
  - Lookup Session -> NAT -> Forward (XDP_TX).
  - Lookup VIP -> Schedule (RR) -> Create Session -> Forward.

### C. Control Plane (`maslvs`) - Runs in Userspace

- [ ] **C01**: Integrate `aya` runtime to load XDP program.
- [ ] **C02**: Attach XDP program to network interface (`eth0`).
- [ ] **C03**: Populate `VIP_MAP` from config file.
- [ ] **C04**: (Optional) Monitor BPF Maps for stats (replace atomic counters).

## 3. Verification & Testing

- [ ] **V01**: Update `docker-compose` to support BPF (Mount `/sys/fs/bpf`).
- [ ] **V02**: Functional Verification: `curl` test (Same as Phase 1).
- [ ] **V03**: Performance Benchmark: Compare `wrk` results between Phase 1 (Userspace) and Phase 2 (XDP).
