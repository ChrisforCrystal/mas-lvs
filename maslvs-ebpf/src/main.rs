#![no_std] // eBPF 程序运行在内核核心态，没有标准库 (no std lib)
#![no_main] // 没有标准的 main 入口，通过 #[xdp] 宏指定入口点

use aya_ebpf::{
    bindings::xdp_action,
    helpers::{bpf_csum_diff, bpf_get_prandom_u32},
    macros::{map, xdp},
    maps::{HashMap, LruHashMap},
    programs::XdpContext,
};
use aya_log_ebpf::info;
use core::mem;
use maslvs_common::{
    BackendKey, EthHdr, Ipv4Hdr, RealServer, Session, SessionKey, VipKey, VipMeta,
};

#[inline(always)]
fn csum_fold(mut sum: u64) -> u16 {
    // Fold 64-bit sum to 16-bit
    for _ in 0..4 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    !sum as u16
}

#[inline(always)]
unsafe fn update_csum(check: u16, old: u32, new: u32) -> u16 {
    // Note: bpf_csum_diff computes checksum of (to - from) + seed.
    // It handles endianness if we pass data as memory buffers.
    // u32 in Rust (on LE) holds IP address in Network Order (BE).
    // So writing [old] to stack writes bytes: [IP_LO, IP_... IP_HI].
    // This is correct order for checksumming over packet bytes.
    let mut from = [old];
    let mut to = [new];
    let seed = (!check) as u32; // Unfolded complement of old checksum

    let ret = bpf_csum_diff(
        from.as_mut_ptr() as *mut u32,
        4,
        to.as_mut_ptr() as *mut u32,
        4,
        seed,
    );

    if ret < 0 {
        return 0; // Error
    }

    csum_fold(ret as u64)
}

// ✅ BPF Maps Definition

// 1. VIP Configuration Map: Key=VIP+Port+Proto -> Value=VipMeta (Backend Count)
#[map]
static VIP_MAP: HashMap<VipKey, VipMeta> = HashMap::with_max_entries(1024, 0);

// 2. Backend Pool Map: Key=(VipID, Index) -> Value=RealServer
#[map]
static BACKEND_MAP: HashMap<BackendKey, RealServer> = HashMap::with_max_entries(4096, 0);

// 3. Session Table (Conntrack): Key=5-Tuple -> Value=Session
// Uses LRU (Least Recently Used) to automatically evict old sessions when full
#[map]
static SESSION_MAP: LruHashMap<SessionKey, Session> = LruHashMap::with_max_entries(65535, 0);

// ✅ 1. XDP 程序入口点
// 当网卡收到数据包时，内核通过 hook 机制调用此函数
// ctx: 包含了数据包的内存地址指针 (data_start, data_end)
#[xdp]
pub fn maslvs_xdp(ctx: XdpContext) -> u32 {
    match lb_ingress(ctx) {
        Ok(ret) => ret,
        Err(_) => xdp_action::XDP_ABORTED, // 如果处理出错，中断处理
    }
}

// 辅助函数：安全地根据偏移量获取结构体可变指针
// eBPF 验证器 (Verifier) 要求所有的内存访问必须经过边界检查
#[inline(always)]
unsafe fn ptr_at_mut<T>(ctx: &XdpContext, offset: usize) -> Result<*mut T, ()> {
    let start = ctx.data();
    let end = ctx.data_end();
    let len = mem::size_of::<T>();

    // 严的边界检查：如果读取超过了数据包结尾，必须报错
    if start + offset + len > end {
        return Err(());
    }

    Ok((start + offset) as *mut T)
}

fn lb_ingress(ctx: XdpContext) -> Result<u32, u32> {
    // 1. 解析 L2 (以太网头)
    let eth: *mut EthHdr = unsafe { ptr_at_mut(&ctx, 0).map_err(|_| xdp_action::XDP_PASS)? };
    let eth_type = unsafe { u16::from_be((*eth).ether_type) };
    if eth_type != 0x0800 {
        return Ok(xdp_action::XDP_PASS); // 只处理 IPv4
    }

    let ip: *mut Ipv4Hdr =
        unsafe { ptr_at_mut(&ctx, mem::size_of::<EthHdr>()).map_err(|_| xdp_action::XDP_DROP)? };

    let src_addr = unsafe { u32::from_be((*ip).src_addr) };
    let dst_addr = unsafe { u32::from_be((*ip).dst_addr) };
    let proto = unsafe { (*ip).proto };

    // 获取 端口信息 (仅限 TCP/UDP)
    let (src_port, dst_port) = match proto {
        6 => {
            // TCP
            let tcp = unsafe {
                ptr_at_mut::<maslvs_common::TcpHdr>(
                    &ctx,
                    mem::size_of::<EthHdr>() + mem::size_of::<Ipv4Hdr>(),
                )
                .map_err(|_| xdp_action::XDP_DROP)?
            };
            unsafe { (u16::from_be((*tcp).src_port), u16::from_be((*tcp).dst_port)) }
        }
        17 => {
            // UDP
            let udp = unsafe {
                ptr_at_mut::<maslvs_common::UdpHdr>(
                    &ctx,
                    mem::size_of::<EthHdr>() + mem::size_of::<Ipv4Hdr>(),
                )
                .map_err(|_| xdp_action::XDP_DROP)?
            };
            unsafe { (u16::from_be((*udp).src_port), u16::from_be((*udp).dst_port)) }
        }
        _ => return Ok(xdp_action::XDP_PASS),
    };

    // 3. 构建 5-tuple key 用于会话查找
    // 注意：这里的 Key 总是 (Src, Dst, SrcPort, DstPort)
    let session_key = SessionKey {
        src_ip: src_addr,
        dst_ip: dst_addr,
        src_port,
        dst_port,
        proto,
        _padding: [0u8; 3],
    };

    // 4. 查找现有会话
    let session = unsafe { SESSION_MAP.get(&session_key) };

    if let Some(sess) = session {
        // [HIT] 命中现有会话，直接转发
        unsafe {
            let old_src = (*ip).src_addr;
            let old_dst = (*ip).dst_addr;
            let new_src = u32::to_be(dst_addr); // SNAT to VIP
            let new_dst = u32::to_be(sess.target_ip); // DNAT to Target

            (*ip).src_addr = new_src;
            (*ip).dst_addr = new_dst;

            // Update IP Checksum
            (*ip).check = update_csum((*ip).check, old_src, new_src);
            (*ip).check = update_csum((*ip).check, old_dst, new_dst);

            // Update L4 Checksum (Pseudo-Header)
            let l4_offset = mem::size_of::<EthHdr>() + mem::size_of::<Ipv4Hdr>();
            if proto == 6 {
                if let Ok(tcp) = ptr_at_mut::<maslvs_common::TcpHdr>(&ctx, l4_offset) {
                    let old_sp = (*tcp).src_port;
                    let old_dp = (*tcp).dst_port;
                    let new_dp = u16::to_be(sess.target_port);
                    let new_sp = if sess.rewrite_src_port > 0 {
                        u16::to_be(sess.rewrite_src_port)
                    } else {
                        old_sp
                    };

                    (*tcp).src_port = new_sp;
                    (*tcp).dst_port = new_dp;

                    // Pseudo-header IP checksum update
                    (*tcp).check = update_csum((*tcp).check, old_src, new_src);
                    (*tcp).check = update_csum((*tcp).check, old_dst, new_dst);
                    // Port checksum update
                    (*tcp).check = update_csum((*tcp).check, old_sp as u32, new_sp as u32);
                    (*tcp).check = update_csum((*tcp).check, old_dp as u32, new_dp as u32);
                }
            } else if proto == 17 {
                if let Ok(udp) = ptr_at_mut::<maslvs_common::UdpHdr>(&ctx, l4_offset) {
                    let old_sp = (*udp).src_port;
                    let old_dp = (*udp).dst_port;
                    let new_dp = u16::to_be(sess.target_port);
                    let new_sp = if sess.rewrite_src_port > 0 {
                        u16::to_be(sess.rewrite_src_port)
                    } else {
                        old_sp
                    };

                    (*udp).src_port = new_sp;
                    (*udp).dst_port = new_dp;

                    // Pseudo-header IP checksum update
                    (*udp).check = update_csum((*udp).check, old_src, new_src);
                    (*udp).check = update_csum((*udp).check, old_dst, new_dst);
                    // Port checksum update
                    (*udp).check = update_csum((*udp).check, old_sp as u32, new_sp as u32);
                    (*udp).check = update_csum((*udp).check, old_dp as u32, new_dp as u32);
                }
            }

            (*eth).src_addr = (*eth).dst_addr; // Rewrite SrcMAC to LB MAC (which was DstMAC)
            (*eth).dst_addr = sess.target_mac; // MAC Rewrite

            info!(
                &ctx,
                "SESSION HIT: {:x}:{} -> {:x}:{}",
                src_addr,
                src_port,
                sess.target_ip,
                sess.target_port
            );
        }

        return Ok(xdp_action::XDP_TX);
    }

    // [MISS] 没有会话，处理新连接 (仅限 Client -> VIP)
    // 构造 VIP Key
    let vip_key = VipKey {
        ip: dst_addr,
        port: dst_port,
        proto,
        _padding: [0; 5],
    };

    let vip_meta = unsafe { VIP_MAP.get(&vip_key) };
    if vip_meta.is_none() {
        return Ok(xdp_action::XDP_PASS);
    }
    let vip_meta = vip_meta.unwrap();

    // 5. 调度 Backend
    // Random Scheduling (Stateless)
    let random_val = unsafe { bpf_get_prandom_u32() };
    let index = if vip_meta.backend_count > 0 {
        random_val % (vip_meta.backend_count as u32)
    } else {
        0
    };

    let backend_key = BackendKey {
        vip_id: vip_meta.vip_id,
        index: index as u16,
    };

    let backend = unsafe { BACKEND_MAP.get(&backend_key) };
    if backend.is_none() {
        return Ok(xdp_action::XDP_DROP);
    }
    let backend = backend.unwrap();

    // 6. 建立双向会话
    // FWD: Client -> VIP
    let fwd_val = Session {
        target_ip: backend.ip,
        target_port: backend.port,
        target_mac: backend.mac,
        src_mac: [0u8; 6],
        rewrite_src_port: 0, // No Source Port NAT for Client->Backend
        _padding: [0u8; 4],
        last_seen: 0u64,
    };

    // Aya map insert is safe
    SESSION_MAP
        .insert(&session_key, &fwd_val, 0)
        .map_err(|_| xdp_action::XDP_ABORTED)?;

    // REV: Backend -> VIP
    let client_mac = unsafe { (*eth).src_addr };

    let rev_key = SessionKey {
        src_ip: backend.ip,
        dst_ip: dst_addr, // VIP
        src_port: backend.port,
        dst_port: src_port, // Client Port
        proto,
        _padding: [0u8; 3],
    };

    let rev_val = Session {
        target_ip: src_addr,    // Client IP
        target_port: src_port,  // Client Port
        target_mac: client_mac, // Client MAC
        src_mac: [0u8; 6],
        rewrite_src_port: dst_port, // Rewrite SrcPort to VIP Port (80) for Backend->Client
        _padding: [0u8; 4],
        last_seen: 0u64,
    };

    SESSION_MAP
        .insert(&rev_key, &rev_val, 0)
        .map_err(|_| xdp_action::XDP_ABORTED)?;

    // 7. 执行转发 (同 Hit 逻辑)
    unsafe {
        let old_src = (*ip).src_addr;
        let old_dst = (*ip).dst_addr;
        let new_src = u32::to_be(dst_addr); // SNAT to VIP
        let new_dst = u32::to_be(backend.ip); // DNAT to Backend

        (*ip).src_addr = new_src;
        (*ip).dst_addr = new_dst;

        // Update IP Checksum
        (*ip).check = update_csum((*ip).check, old_src, new_src);
        (*ip).check = update_csum((*ip).check, old_dst, new_dst);

        // Update L4 Checksum (Pseudo-Header)
        let l4_offset = mem::size_of::<EthHdr>() + mem::size_of::<Ipv4Hdr>();
        if proto == 6 {
            if let Ok(tcp) = ptr_at_mut::<maslvs_common::TcpHdr>(&ctx, l4_offset) {
                // New Session: Fwd Path.
                // SrcPort: ClientPort (Unchanged).
                // DstPort: BackendPort (Changed).
                let old_dp = (*tcp).dst_port;
                let new_dp = u16::to_be(backend.port);

                (*tcp).dst_port = new_dp;

                // IP Pseudo Checksum
                (*tcp).check = update_csum((*tcp).check, old_src, new_src);
                (*tcp).check = update_csum((*tcp).check, old_dst, new_dst);
                // Port Checksum
                (*tcp).check = update_csum((*tcp).check, old_dp as u32, new_dp as u32);
            }
        } else if proto == 17 {
            if let Ok(udp) = ptr_at_mut::<maslvs_common::UdpHdr>(&ctx, l4_offset) {
                // New Session: Fwd Path.
                let old_dp = (*udp).dst_port;
                let new_dp = u16::to_be(backend.port);

                (*udp).dst_port = new_dp;

                // IP Pseudo Checksum
                (*udp).check = update_csum((*udp).check, old_src, new_src);
                (*udp).check = update_csum((*udp).check, old_dst, new_dst);
                // Port Checksum
                (*udp).check = update_csum((*udp).check, old_dp as u32, new_dp as u32);
            }
        }

        (*eth).src_addr = (*eth).dst_addr; // Rewrite SrcMAC to LB MAC (which was DstMAC)
        (*eth).dst_addr = backend.mac; // Rewrite DstMAC to Backend MAC

        info!(
            &ctx,
            "NEW SESSION: {:x}:{} -> {:x}:{}", src_addr, src_port, backend.ip, backend.port
        );
    }

    Ok(xdp_action::XDP_TX)
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}
