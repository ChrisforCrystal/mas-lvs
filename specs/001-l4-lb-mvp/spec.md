# Feature Specification: 高性能 L4 负载均衡 MVP (maslvs)

**Feature Branch**: `001-l4-lb-mvp`
**Created**: 2026-01-08
**Status**: Draft
**Input**: User description: "利用 Rust 写一个差不多的高性能 4 层负载均衡, 根据业界玩法，先实现一个最小的 mvp 版本"

## User Scenarios & Testing _(mandatory)_

### User Story 1 - TCP NAT 负载均衡 (Priority: P1)

作为一名基础设施工程师，我希望能够将到达 VIP (Virtual IP) 的 TCP 流量分发到后端的 RS (Real Server)，以便实现服务的水平扩展和高可用。

**Why this priority**: TCP 是最基础和广泛使用的协议，NAT 模式是最通用的部署模式 (只需要改目标 IP)，是 MVP 的核心价值。

**Independent Test**: 这里不依赖 UDP 或复杂的管理 API。可以通过配置固定的 VIP 和 RS 列表启动程序，使用 curl 或 tcp 客户端验证连通性。

**Acceptance Scenarios**:

1. **Given** maslvs 配置了 VIP 10.0.0.100:80 和两个 RS (192.168.1.2:80, 192.168.1.3:80), **When** 客户端向 VIP 发送 TCP SYN 包, **Then** 系统选择一个 RS，修改目的 IP 为 RS IP 并转发。
2. **Given** 建立了 TCP 连接 (已有 Session), **When** 客户端发送后续数据包, **Then** 系统必须将数据包转发到**同一个** RS。
3. **Given** RS 响应数据包回到 maslvs, **When** maslvs 收到响应, **Then** 修改源 IP 为 VIP（原样返回给客户端）并转发给客户端。

---

### User Story 2 - UDP 负载均衡 (Priority: P2)

作为一名基础设施工程师，我希望 maslvs 也能支持 UDP 协议的负载均衡，以支持 DNS 等 UDP 服务。

**Why this priority**: 完善 L4 负载均衡的能力，UDP 相对 TCP 无连接，状态管理稍有不同（基于超时），是主要 L4 LB 的标配。

**Independent Test**: 独立于 TCP 功能配置 VIP 用于 UDP 服务。使用 `dig` 或 `nc -u` 测试。

**Acceptance Scenarios**:

1. **Given** maslvs 配置了 UDP VIP 10.0.0.100:53, **When** 客户端发送 UDP 数据包, **Then** 能够成功转发到后端 RS 并收到响应。
2. **Given** 多个客户端发送 UDP 包, **When** 使用轮询算法, **Then** 请求应被均匀分发到不同 RS。

---

### User Story 3 - 基础统计与监控 (Priority: P3)

作为运维人员，我需要通过日志或简单的接口查看当前的连接数和转发统计，以便确认系统是否正常工作。

**Why this priority**: 没有可观测性的系统无法用于生产，甚至难以调试开发。

**Independent Test**: 运行负载测试，检查输出的日志或 metric 接口。

**Acceptance Scenarios**:

1. **Given** 系统正在处理流量, **When** 查看日志/控制台, **Then** 应能看到当前的 CPS (Connections Per Second)、并发连接数、吞吐量 (pps/bps)。

## Requirements _(mandatory)_

### Functional Requirements

- **FR-001**: 系统必须支持 TCP 协议的 NAT 转发模式 (DNAT 请求, SNAT 响应)。
- **FR-002**: 系统必须支持 UDP 协议的 NAT 转发模式。
- **FR-003**: 系统必须实现连接追踪 (Connection Tracking/Session table)，确保同一流 (Flow) 的包转发到同一 RS。
- **FR-004**: 系统必须支持至少一种调度算法 (如 Round Robin 轮询)。 (MVP 即使只有 RR 也是这一类)。
- **FR-005**:系统必须利用 Rust 的多线程/异步特性 (如 Tokio 或通过 CPU 亲和性绑定) 实现高性能转发路径。
- **FR-006**: 系统必须支持通过配置文件加载 VIP 和 RS 列表 (MVP 不需要动态 API)。
- **FR-007**: 系统必须在 RS 无响应时（简单的超时机制）避免无限等待或资源泄漏。

### Key Entities _(include if feature involves data)_

- **VirtualServer (VS)**: 定义 VIP、端口、协议、调度算法。
- **RealServer (RS)**: 定义后端服务器 IP、端口、权重。
- **Session/Connection**: 记录 5 元组 (Source IP/Port, Dest IP/Port, Proto) 到选定 RS 的映射及状态。

## Success Criteria _(mandatory)_

### Measurable Outcomes

- **SC-001**: **功能完备性**: 通过 `curl` (TCP) 和 `dig` (UDP) 对后端 Nginx/DNS 的访问测试成功率为 100%。
- **SC-002**: **吞吐量基准**: 在同等硬件/虚拟机环境下，简单的转发性能 (PPS) 至少达到 Linux Kernel IPVS (LVS) 的 50% (作为 MVP 起点，未来目标是超越)。
- **SC-003**: **并发能力**: 能够稳定维持 10,000 个并发连接不崩溃 (Panic-free)。
- **SC-004**: **延迟**: 在空载情况下，引入的转发延迟 (Latency overhead) 不超过 1ms。
