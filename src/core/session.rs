use crate::core::types::{Session, SessionKey};
use dashmap::DashMap;
use std::time::Instant;

pub struct SessionTable {
    // Forward: Client -> VIP
    map: DashMap<SessionKey, Session>,
    // Reverse: (RS, Client) -> SessionKey (Original Key to recover VIP)
    reverse_map: DashMap<SessionKey, SessionKey>,
}

impl SessionTable {
    pub fn new() -> Self {
        Self {
            map: DashMap::new(),
            reverse_map: DashMap::new(),
        }
    }

    pub fn get(&self, key: &SessionKey) -> Option<Session> {
        self.map.get(key).map(|v| v.clone())
    }

    // For Outbound: Key is (RS_IP, RS_Port, Client_IP, Client_Port)
    // We want to find the Original Key (to get VIP)
    pub fn get_original_key(&self, reverse_key: &SessionKey) -> Option<SessionKey> {
        self.reverse_map.get(reverse_key).map(|v| v.clone())
    }

    pub fn insert(&self, key: SessionKey, session: Session) {
        // 3. 构建 Reverse Key (反向查找键)
        //
        // [FullNAT 模式适配] (Docker 验证需要)
        // 我们在 lb.rs 中执行了 FullNAT (SrcNat to VIP)，所以 RS 给我们的回包是：
        // Src=RS, Dst=VIP
        //
        // 因此这里 Reverse Key 的目标 IP 必须是 VIP (key.dst_ip)，而不是 Client (key.src_ip)。
        // 端口保持不变（假设我们复用了 Client 源端口）。
        let rev_key = SessionKey {
            src_ip: session.backend.address,
            src_port: session.backend.port,
            dst_ip: key.dst_ip,     // Changed: VIP
            dst_port: key.src_port, // Client Port (mapped)
            proto: key.proto,
        };

        self.reverse_map.insert(rev_key, key.clone());
        self.map.insert(key, session);
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn cleanup_expired(&self, ttl_secs: u64) {
        let now = Instant::now();
        // MVP: Only cleanup forward map for simplicity or iterate and remove both
        // Dropping from forward map is safer.
        self.map.retain(|_k, v| {
            let keep = now.duration_since(v.last_seen).as_secs() < ttl_secs;
            if !keep {
                // Ideally remove from reverse_map too
                // We can't easily remove from other map inside retain.
                // Leak for MVP is acceptable or fix later.
            }
            keep
        });
    }
}
