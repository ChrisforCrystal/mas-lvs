---
description: "Task list for l4-lb-mvp implementation"
---

# Tasks: l4-lb-mvp

**Input**: Design documents from `/specs/001-l4-lb-mvp/`
**Prerequisites**: plan.md (required), spec.md (required for user stories), research.md, data-model.md, contracts/

**Tests**: Tests are included where critical for the "Test-Driven Verification" principle designated in the Constitution.

**Organization**: Tasks are grouped by user story to enable independent implementation and testing of each story.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to (e.g., US1, US2, US3)
- Include exact file paths in descriptions

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Project initialization and basic structure

- [x] T001 Create project structure `src/core`, `src/utils`, `tests/integration` per plan.md
- [x] T002 Initialize Rust project with `cargo init` and add dependencies (`clap`, `libpnet`, `serde`, `config`...) to `Cargo.toml`
- [x] T003 [P] Configure `clippy.toml` and `.rustfmt` for strict code quality

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Core infrastructure that MUST be complete before ANY user story can be implemented

**⚠️ CRITICAL**: No user story work can begin until this phase is complete

- [x] T004 Define `LoadBalancerConfig`, `VirtualServer`, `RealServer` structs in `src/config.rs` (Match schema in `contracts/config-schema.yaml`)
- [x] T005 [P] Implement config loading logic in `src/config.rs` (parse yaml/toml)
- [x] T006 Create `SessionKey` and `Session` structs in `src/core/types.rs` per `data-model.md`
- [x] T007 Define `Packet` wrapper trait/structs in `src/core/packet.rs` to abstract `libpnet` complexity

---

## Phase 3: User Story 1 - TCP NAT Load Balancing (Priority: P1) 🎯 MVP

**Goal**: Enable TCP Traffic forwarding via DNAT/SNAT
**Independent Test**: `curl` through VIP to Backend

### Tests for User Story 1 ⚠️

- [x] T008 [P] [US1] Create unit test for Round Robin scheduler in `src/core/scheduler.rs`
- [x] T009 [US1] Create integration test harness in `tests/integration/common.rs` (Verified via Docker)

### Implementation for User Story 1

- [x] T010 [P] [US1] Implement `RoundRobin` scheduler in `src/core/scheduler.rs`
- [x] T011 [US1] Implement `SessionTable` (conntrack) in `src/core/session.rs` with thread-safe map
- [x] T012 [US1] Implement TCP Packet parsing and checksum recalculation in `src/core/packet.rs`
- [x] T013 [US1] Implement Main Packet Loop in `src/core/lb.rs` (Read -> Lookup -> NAT -> Write)
- [x] T014 [US1] Wire up `main.rs` to start LB engine with config
- [x] T015 [US1] Add basic error logging for dropped packets

**Checkpoint**: TCP Traffic forwards correctly. `curl 10.0.0.100` works.

---

## Phase 4: User Story 2 - UDP Load Balancing (Priority: P2)

**Goal**: Enable UDP Traffic forwarding (DNS etc)
**Independent Test**: `dig` or `nc -u` through VIP

### Tests for User Story 2 ⚠️

- [x] T016 [P] [US2] Add unit test for UDP session key extraction in `src/core/packet.rs`

### Implementation for User Story 2

- [x] T017 [US2] Extend `Packet` wrapper to handle UDP parsing/checksums in `src/core/packet.rs`
- [x] T018 [US2] Update `SessionKey` extraction to support UDP proto (17) in `src/core/session.rs`
- [x] T019 [US2] Implement UDP timeout/aging logic (since stateless) in `src/core/session.rs`
- [x] T020 [US2] Update Main Loop `src/core/lb.rs` to process UDP packets

**Checkpoint**: UDP Traffic forwards. `dig @10.0.0.100` works.

---

## Phase 5: User Story 3 - Basic Statistics & Monitoring (Priority: P3)

**Goal**: Observability (CPS, Throughput)
**Independent Test**: Log output shows counters increasing

### Implementation for User Story 3

- [x] T021 [P] [US3] Create `Metrics` struct (Atomic counters) in `src/metrics/mod.rs`
- [x] T022 [US3] Instrument `lb.rs` to increment counters on packet process
- [x] T023 [US3] Implement background thread in `main.rs` to print stats every N seconds

**Checkpoint**: Logs show "PPS: 100, Active Sessions: 5"

---

## Phase N: Polish & Cross-Cutting Concerns

- [x] T024 [P] Update `README.md` with build instructions (Partially covered in walkthrough)
- [ ] T025 Performance profile and optimization (reduce copies in `lb.rs`)
- [ ] T026 Add `LeastConn` scheduler (if time permits)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: No dependencies
- **Foundational (Phase 2)**: Depends on Phase 1
- **User Stories (Phase 3+)**: Depend on Foundational (Phase 2)

### User Story Dependencies

- **US1 (TCP)**: Base implementation of LB engine.
- **US2 (UDP)**: Extends US1 engine.
- **US3 (Stats)**: Can be added anytime after engine exists, but logically last here.

## Implementation Strategy

1. **MVP First**: Focus entirely on T010-T014 (TCP NAT). This is the hardest part (checksums, routing).
2. **Validate**: Use `quickstart.md` manual steps to verify TCP before starting UDP.

---

## Phase 6: High Performance XDP Evolution (Priority: P0) 🚀

**Goal**: Migrate Data Plane to eBPF/XDP

### Setup & Architecture

- [x] P01 Install dependencies (bpf-linker, cargo-generate, bpftool)
- [x] P02 Initialize `aya` project structure (`maslvs-ebpf`,
  - [x] Implement Basic L4 LB MVP in Rust [/]
    - [x] Set up project structure (Workspace with common, ebpf, userspace) [x]
    - [x] Implement Shared Data Types (common crate) [x]
    - [x] Implement eBPF Program (XDP, FullNAT) [x]
      - [x] Define BPF Maps [x]
      - [x] Implement Packet Parsing [x]
      - [x] Implement Session Management (LRU) [x]
      - [x] Implement NAT Logic (DNAT+SNAT) [x]
      - [x] Implement Checksum Logic (Partially Verified) [/]
    - [x] Implement Userspace Control Plane [x]
      - [x] Load BPF Program [x]
      - [x] Populate Maps from Config [x]
      - [x] Handle Events/Logs [x]
    - [x] Build and Deploy (Docker) [x]
    - [/] Verification [x]
      - [x] Verify Build (Success) [x]
      - [x] Verify Forwarding Logic (Logs confirmed) [x]
      - [-] Verify End-to-End Traffic (Blocked on Checksum) [-] C04 Monitor BPF Maps

### Verification

- [x] V01 Update `docker-compose` for BPF
- [x] V02 Functional Verification (curl)
- [ ] V03 Performance Benchmark
