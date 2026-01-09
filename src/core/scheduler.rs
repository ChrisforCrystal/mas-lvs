use crate::core::types::{RealServer, VirtualServer};
use std::sync::atomic::{AtomicUsize, Ordering};

pub trait Scheduler {
    fn next<'a>(&self, vs: &'a VirtualServer) -> Option<&'a RealServer>;
}

pub struct RoundRobin {
    // Simple global counter for demo. In prod, this should be per-VS.
    // For MVP, we'll assume stateless and just pick by index % len.
    // To do it properly per VS, we need internal state.
    // Let's use a simplified approach: we assume VS has the state or we pass it.
    // For MVP, let's use a global map or just purely stateless random/hash if RR is hard without state.
    // ACTUALLY: RR needs state.
    // Let's implement a simple Atomic Counter per VS?
    // VirtualServer is config (immutable).
    // Usage: LB logic maintains the runtime state.
    // OK for MVP: We will implement "Weighted Round Robin" but purely stateless if possible? No.
    // Let's use a simplified Random/Hash for "Stateless LB" or just keep it simple: index logic in LB.
    // Wait, Scheduler trait usually takes state.
    // Let's assume the LB passes a "counter" reference.
}

pub struct StatelessRoundRobin;

impl StatelessRoundRobin {
    /// 执行无状态轮询调度
    ///
    /// # 算法原理
    /// 使用取模运算 `counter % N` 来决定下一个服务器。
    /// 因为 `counter` 是原子递增的，所以能保证均匀分发。
    ///
    /// # 生命周期说明 `<'a>`
    /// - `vs: &'a VirtualServer`: 输入参数 `vs` 的引用，生命周期标记为 `'a`。
    /// - `-> Option<&'a RealServer>`: 返回值是一个 `RealServer` 的引用，其生命周期也是 `'a`。
    ///
    /// **这意味着什么？**
    /// 返回的 Backend (RealServer) 实际上是借用自输入的 `vs` 对象内部。
    /// 只要 `vs` 对象还活着（在内存中有效），返回的 `RealServer` 引用就有效。
    /// Rust 编译器会强制保证：你不能在 `vs` 被销毁后，还持有着这个 `RealServer` 的引用。
    /// 这就是 Rust "零拷贝" 安全性的体现：我们不需要 Clone 一个新的 RealServer，直接把指针指过去就行。
    pub fn next<'a>(vs: &'a VirtualServer, counter: usize) -> Option<&'a RealServer> {
        if vs.real_servers.is_empty() {
            return None;
        }
        let idx = counter % vs.real_servers.len();
        Some(&vs.real_servers[idx])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    #[test]
    fn test_rr_selection() {
        let rs1 = RealServer {
            address: IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)),
            port: 8080,
            weight: 1,
        };
        let rs2 = RealServer {
            address: IpAddr::V4(Ipv4Addr::new(127, 0, 0, 2)),
            port: 8080,
            weight: 1,
        };
        let vs = VirtualServer {
            name: "test".into(),
            address: IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)),
            port: 80,
            protocol: "tcp".into(),
            scheduler: "rr".into(),
            real_servers: vec![rs1, rs2],
        };

        let picked1 = StatelessRoundRobin::next(&vs, 0).unwrap();
        assert_eq!(picked1.address, IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)));

        let picked2 = StatelessRoundRobin::next(&vs, 1).unwrap();
        assert_eq!(picked2.address, IpAddr::V4(Ipv4Addr::new(127, 0, 0, 2)));

        let picked3 = StatelessRoundRobin::next(&vs, 2).unwrap();
        assert_eq!(picked3.address, IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)));
    }
}
