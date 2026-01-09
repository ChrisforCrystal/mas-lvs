# Data Model: L4 LB MVP

**Status**: Draft
**Date**: 2026-01-08

## Core Entities

### 1. Configuration (LoadBalancerConfig)

The top-level configuration object loaded at startup.

| Field       | Type                  | Description                            |
| ----------- | --------------------- | -------------------------------------- |
| `services`  | `List<VirtualServer>` | List of defined virtual services       |
| `log_level` | `String`              | Logging verbosity (info, debug, trace) |

### 2. Virtual Service (VirtualServer)

Represents a Listener / VIP.

| Field          | Type                           | Description                               |
| -------------- | ------------------------------ | ----------------------------------------- |
| `name`         | `String`                       | Human-readable name (e.g., "web-cluster") |
| `protocol`     | `Enum (TCP, UDP)`              | L4 Protocol                               |
| `address`      | `IpAddress`                    | VIP (Virtual IP) to listen on             |
| `port`         | `u16`                          | Port to listen on                         |
| `scheduler`    | `Enum (RoundRobin, LeastConn)` | Load balancing algorithm                  |
| `real_servers` | `List<RealServer>`             | Backend pool                              |

### 3. Real Server (RealServer)

Represents a backend application server.

| Field     | Type        | Description                                 |
| --------- | ----------- | ------------------------------------------- |
| `address` | `IpAddress` | RIP (Real IP) of the backend                |
| `port`    | `u16`       | Port of the backend                         |
| `weight`  | `u32`       | Weight for weighted scheduling (default: 1) |

### 4. Session Table (Conntrack) / Session

Tracks active flows for NAT state maintenance.

| Field       | Type                                     | Description                    |
| ----------- | ---------------------------------------- | ------------------------------ |
| `key`       | `SessionKey`                             | 5-tuple lookup key             |
| `backend`   | `RealServer`                             | Selected backend for this flow |
| `state`     | `Enum (SynSent, Established, Closed...)` | TCP State (simplified for MVP) |
| `last_seen` | `Timestamp`                              | For timeout cleanup            |

### 5. Session Key (SessionKey)

Uniquely identifies a flow.

| Field      | Type        | Description                     |
| ---------- | ----------- | ------------------------------- |
| `src_ip`   | `IpAddress` | Client IP                       |
| `src_port` | `u16`       | Client Port                     |
| `dst_ip`   | `IpAddress` | VIP                             |
| `dst_port` | `u16`       | VIP Port                        |
| `proto`    | `u8`        | Protocol Number (TCP=6, UDP=17) |

## State Management

- **Session Table**: Implemented as a thread-safe `HashMap<SessionKey, Session>` (e.g., using `DashMap` or `RwLock<HashMap>`).
- **Flow**:
  1.  Packet In -> Extract Key.
  2.  Lookup Key in Table.
  3.  If Found -> Forward to `backend`.
  4.  If Not Found -> Run Scheduler -> Create Session -> Forward.
