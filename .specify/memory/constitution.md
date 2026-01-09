<!-- Sync Impact Report
Version Change: 0.0.0 -> 0.1.0
Modified Principles: Established Initial Principles (Translated to Chinese)
Added Sections: Performance, Simplicity, Safety, Observability
Templates Requiring Updates:
- .specify/templates/spec-template.md (⚠ pending spec creation)
- .specify/templates/plan-template.md (⚠ pending plan creation)
Follow-up:
- Create specification (spec.md) based on this constitution.
- Create implementation tasks (tasks.md).
-->

# maslvs 章程 (Constitution)

<!-- maslvs 高性能 4 层负载均衡项目的战略方针 -->

## 核心原则 (Core Principles)

### I. 性能优先 (Performance First)

首要目标是高吞吐量和低延迟。利用 Rust 的零成本抽象和内存安全性，实现与业界领先者（如 DPVS）相当的性能水平。关键数据路径必须针对速度和效率进行极致优化。

### II. 极简与 MVP 聚焦 (Simplicity & MVP Focus)

从最小可行性产品 (MVP) 开始。避免过早优化或过度设计。首先专注于核心的 4 层负载均衡逻辑（调度、转发）。任何复杂性都必须有充分的性能或需求理由支撑。“把一件事做到极致。”

### III. 可靠性与安全性 (Reliability & Safety)

利用 Rust 的类型系统和所有权模型来确保内存安全和可靠性。除非为了关键路径的性能优化，否则尽量避免使用 `unsafe` 代码块，并必须对其进行详尽的文档说明。系统必须在负载下保持稳定。

### IV. 可观测性 (Observability)

系统必须是透明的。必须具备全面的指标（连接数、包量、错误数）、结构化日志和追踪能力，以便理解运行时行为并有效诊断问题。

### V. 测试驱动验证 (Test-Driven Verification)

所有功能和修复都必须经过验证。核心逻辑（调度器、状态机）的单元测试和网络流量流的集成测试是强制性的。破坏性变更需要进行彻底的回归测试。

## 范围与约束 (Scope & Constraints)

### 功能范围 (MVP)

- **核心功能**: 第 4 层 (Transport Layer) 负载均衡。
- **协议**: 支持 TCP 和 UDP。
- **转发模式**: MVP 阶段以 NAT (网络地址转换) 模式为主；DR (直接路由) 或隧道模式作为未来考虑。
- **调度**: 基础算法 (轮询 Round Robin, 最小连接 Least Connection)。

### 技术约束

- **语言**: Rust (Stable channel)。
- **环境**: Linux 系统。
- **依赖**: 保持最小的外部依赖，以减少臃肿和攻击面。

## 开发工作流 (Development Workflow)

### 标准

- 代码必须通过 `cargo fmt` 和 `cargo clippy` 检查。
- 所有公共模块和核心函数必须有文档说明。
- Pull Request 必须经过代码审查并通过测试。

## 治理 (Governance)

本章程定义了 maslvs 项目的核心理念。它取代其他流程文档。
对这些原则的修改需要仔细审查并达成共识。
所有贡献都必须强制遵守这些原则。

**版本**: 0.1.0 | **批准日期**: 2026-01-08 | **最后修订**: 2026-01-08
