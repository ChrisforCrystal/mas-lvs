use crate::config::LoadBalancerConfig;
use crate::core::packet::{L4Packet, TcpPacketWrapper};
use crate::core::scheduler::StatelessRoundRobin;
use crate::core::session::SessionTable;
use crate::core::types::{Session, SessionKey, VirtualServer};
use crate::metrics::Metrics;
use dashmap::DashMap;
use log::{debug, info, warn};
use pnet::datalink::{self, Channel};
use pnet::packet::ethernet::{EtherTypes, MutableEthernetPacket};
use pnet::packet::ipv4::MutableIpv4Packet;
use pnet::packet::{MutablePacket, Packet};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// 核心负载均衡器结构体
///
/// 负责初始化配置、维护会话表、监听网络接口，并运行主数据包处理循环。
pub struct LoadBalancer {
    config: Arc<LoadBalancerConfig>,
    sessions: Arc<SessionTable>,
    vip_map: Arc<HashMap<IpAddr, VirtualServer>>,
    // RR counters per VS name
    rr_counters: Arc<DashMap<String, AtomicUsize>>,
    pub metrics: Arc<Metrics>,
}

impl LoadBalancer {
    /// Example Config (config.yaml):
    /// ```yaml
    /// log_level: "info"
    /// services:
    ///   - name: "web-service"
    ///     address: "10.0.0.100"
    ///     port: 80
    ///     protocol: "tcp"
    ///     scheduler: "rr"
    ///     real_servers:
    ///       - address: "192.168.1.10"
    ///         port: 8080
    ///         weight: 1
    ///       - address: "192.168.1.11"
    ///         port: 8080
    ///         weight: 1
    /// ```
    pub fn new(config: LoadBalancerConfig) -> Self {
        let mut vip_map = HashMap::new();
        for vs in &config.services {
            vip_map.insert(vs.address, vs.clone());
        }

        Self {
            config: Arc::new(config),
            sessions: Arc::new(SessionTable::new()),
            vip_map: Arc::new(vip_map),
            rr_counters: Arc::new(DashMap::new()),
            metrics: Arc::new(Metrics::new()),
        }
    }

    /// 启动负载均衡器的主循环 (Main Event Loop)
    ///
    /// # 逻辑流程
    /// 1. **选择接口**: 自动寻找第一个非 Loopback、状态 Up 且有 IP 的网卡接口。
    /// 2. **建立通道**: 使用 `libpnet` 创建数据链路层通道 (Layer 2 Raw Socket)，直接操作以太网帧。
    /// 3. **死循环 (Loop)**:
    ///    - **Rx (Receive)**: 阻塞式地从网卡读取下一个数据包。
    ///    - **Copy (Zero-Copy 妥协)**: 为了修改数据包(NAT)，我们需要创建一个可变的 Buffer 并拷贝数据。
    ///      (注: 在 MVP 中这是必须的，因为 `rx` 给的是不可变引用；生产环境可用 Zero-Copy 技术优化)
    ///    - **Parse (解析)**: 解析 Ethernet 头 -> IPv4 头 -> L4 (TCP/UDP)。
    ///    - **Process (处理)**: 调用 `process_packet` 执行 NAT 和会话逻辑。
    ///    - **Tx (Transmit)**: 如果包被修改且需要转发 (`forward` 为 true)，直接从网卡发回。
    pub fn run(&self) {
        let interfaces = datalink::interfaces();
        // 1. 选择监听接口：找到第一个活跃且非回环的网卡（MVP）
        let interface = interfaces
            .into_iter()
            .find(|iface| !iface.is_loopback() && iface.is_up() && !iface.ips.is_empty())
            .expect("No suitable network interface found");

        info!("Listening on interface: {}", interface.name);

        // 2. 创建 Layer 2 数据通道 (Raw Socket)
        // tx: 发送端 (Transmit)
        // rx: 接收端 (Receive)
        let (mut tx, mut rx) = match datalink::channel(&interface, Default::default()) {
            Ok(Channel::Ethernet(tx, rx)) => (tx, rx),
            Ok(_) => panic!("Unhandled channel type"),
            Err(e) => panic!("Failed to create datalink channel: {}", e),
        };

        loop {
            // 3.1 从 Rx 通道读取下一个数据包 (Rx)
            match rx.next() {
                Ok(packet) => {
                    // 3.2 必须创建一个拥有所有权的 Buffer 来进行修改 (Zero-Copy 妥协)
                    // 因为原始 packet 是不可变引用，而我们需要修改 IP 头 (NAT)
                    let mut buffer = vec![0u8; packet.len()];
                    buffer.copy_from_slice(packet);

                    // 3.3 解析以太网头 (L2)
                    if let Some(mut eth) = MutableEthernetPacket::new(&mut buffer) {
                        // 只处理 IPv4 协议
                        if eth.get_ethertype() == EtherTypes::Ipv4 {
                            // 单独的作用域，用于 payload 的可变借用
                            let forward = {
                                // 3.4 解析 IPv4 头 (L3)
                                if let Some(mut ip) = MutableIpv4Packet::new(eth.payload_mut()) {
                                    self.metrics.inc_packets();
                                    // 3.5 核心逻辑：调用 process_packet 进行 NAT 处理
                                    self.process_packet(&mut ip)
                                } else {
                                    false
                                }
                            };

                            // 3.6 发送 (Tx)：如果数据包被修改过，则发送出去
                            if forward {
                                let _ = tx.send_to(eth.packet(), None);
                            }
                        }
                    }
                }
                Err(e) => warn!("Rx error: {}", e),
            }
        }
    }

    /// 处理 IPv4 数据包
    ///
    /// 识别 L4 协议 (TCP/UDP) 并将其包装成统一的 `L4Packet` 接口，
    /// 然后传递给通用处理逻辑 `handle_l4`。
    fn process_packet(&self, ip: &mut MutableIpv4Packet) -> bool {
        let proto = ip.get_next_level_protocol().0;

        // MVP: 仅支持 TCP (6) 和 UDP (17)
        if proto == 6 {
            let mut pkt = TcpPacketWrapper {
                ipv4: MutableIpv4Packet::new(ip.packet_mut()).unwrap(),
            };
            return self.handle_l4(&mut pkt);
        } else if proto == 17 {
            let mut pkt = crate::core::packet::UdpPacketWrapper {
                ipv4: MutableIpv4Packet::new(ip.packet_mut()).unwrap(),
            };
            return self.handle_l4(&mut pkt);
        }

        false
    }

    /// 核心 L4 转换逻辑 (NAT)
    ///
    /// 这里实现了具体的负载均衡算法：
    /// 1. **Inbound (Client -> VIP)**:
    ///    - 查找是否是 VIP 流量。
    ///    - 查找 Session 表：
    ///       - **命中**: 直接 DNAT 转发给对应的 Backend。
    ///       - **未命中**: 触发调度器 (Round Robin) 选一个新的 Backend，建立 Session，然后 DNAT。
    ///
    /// 2. **Outbound (Backend -> Client)**:
    ///    - 这是回包流量。
    ///    - 查找 Reverse Session 表。
    ///    - **SNAT**: 将源 IP 从 Backend IP 修改回 VIP，否则 Client 会丢弃包 (因为 Client 请求的是 VIP)。
    fn handle_l4(&self, pkt: &mut dyn L4Packet) -> bool {
        // 提取 5 元组信息 (SrcIP, DstIP, SrcPort, DstPort, Protocol)
        let src = pkt.source_ip();
        let dst = pkt.dest_ip();
        let src_port = pkt.source_port();
        let dst_port = pkt.dest_port();
        let proto = pkt.protocol();

        // ---------------------------------------------------------
        // 场景 1: 入站流量 (INBOUND) - Client 请求 VIP
        // ---------------------------------------------------------

        // 检查目的 IP 是否是我们配置的某个 VIP (虚拟服务)
        if let Some(vs) = self.vip_map.get(&dst) {
            // 构建查找会话的 Key (Client -> VIP)
            let key = SessionKey {
                src_ip: src,
                src_port,
                dst_ip: dst,
                dst_port,
                proto,
            };

            // 查找 Session 表：是否已经确定的转发关系？
            if let Some(session) = self.sessions.get(&key) {
                // [Case A: 会话命中] - 这是一个已建立连接的后续数据包
                // 动作：直接进行 DNAT (Dest NAT)，转发给记录中的 Backend (RS)
                debug!("Existing session: {:?} -> {:?}", key, session.backend);

                // 修改目标 IP 为后端真实 IP
                pkt.set_dest_ip(session.backend.address);
                // 修改目标 Port 为后端监听端口
                pkt.set_dest_port(session.backend.port);

                // [FullNAT]: SNAT: Src -> VIP (为了让 RS 回包给 LB)
                pkt.set_source_ip(dst);

                // 关键：修改了 IP/Port 必须重算 Checksum，否则包会被丢弃
                pkt.update_checksums();

                // 返回 true 表示包已被修改，需要网卡发送出去
                return true;
            } else {
                // [Case B: 新会话] - 这是一个新的连接请求 (如 TCP SYN)
                // 动作：需要调度算法选出一个 Backend

                // 获取当前 VIP 的原子计数器 (用于 Round Robin)
                let counter_ref = self
                    .rr_counters
                    .entry(vs.name.clone())
                    .or_insert(AtomicUsize::new(0));

                // 原子递增计数器，获取当前序号 (无锁高并发)
                let val = counter_ref.fetch_add(1, Ordering::Relaxed);

                // 调用无状态轮询调度器，选出下一个 Real Server
                if let Some(rs) = StatelessRoundRobin::next(vs, val) {
                    info!("New session: {:?} -> {:?}", key, rs);

                    // 创建新会话对象
                    let session = Session {
                        backend: rs.clone(),                  // 记录选中的 RS
                        last_seen: std::time::Instant::now(), // 用于超时淘汰(MVP未实现)
                        established: false,                   // TCP 状态标记(MVP简化)
                    };

                    // 写入 Session 表 (DashMap 线程安全)
                    // 同时建立 "正向" 和 "反向" 索引
                    self.sessions.insert(key, session);

                    // 更新监控指标 (活跃会话数 +1)
                    self.metrics.inc_sessions();

                    // 执行 DNAT：修改目标地址指向选中的 RS
                    pkt.set_dest_ip(rs.address);
                    pkt.set_dest_port(rs.port);

                    // [FullNAT]: SNAT: Src -> VIP
                    pkt.set_source_ip(dst);

                    pkt.update_checksums();
                    return true;
                }
            }
        }

        // 此时数据包方向：Src=RS_IP, Dst=VIP (LB)

        // 构建用于反向查找的 Key
        // 注意：Dst 已经是 VIP (因为 FullNAT)
        let reverse_lookup_key = SessionKey {
            src_ip: src, // RS IP
            src_port,    // RS Port
            dst_ip: dst, // VIP
            dst_port,    // Client Port
            proto,
        };

        // 在 Session 表中查找对应的原始会话 Key
        if let Some(orig_key) = self.sessions.get_original_key(&reverse_lookup_key) {
            // [Case C: 找到反向映射]

            debug!(
                "Outbound reply: {:?} -> Client {:?}",
                reverse_lookup_key, orig_key.src_ip
            );

            // SNAT: 把源 IP (RS) 改回 VIP
            pkt.set_source_ip(orig_key.dst_ip);
            pkt.set_source_port(orig_key.dst_port);

            // [FullNAT]: DNAT: 把目标 IP (VIP) 改回 Client IP
            pkt.set_dest_ip(orig_key.src_ip);

            // 重算 Checksum
            pkt.update_checksums();

            return true;
        }

        false
    }
}
