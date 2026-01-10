#![no_std]

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionKey {
    pub src_ip: u32,
    pub dst_ip: u32,
    pub src_port: u16,
    pub dst_port: u16,
    pub proto: u8,
    pub _padding: [u8; 3], // Ensure alignment to 4 bytes
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Session {
    pub target_ip: u32,
    pub target_port: u16,
    pub target_mac: [u8; 6],
    pub src_mac: [u8; 6],      // MAC of the source (Client or Backend)
    pub rewrite_src_port: u16, // New Source Port for SNAT (0 if unchanged)
    pub _padding: [u8; 4],     // Align to 8 bytes (20 bytes + 4 = 24)
    pub last_seen: u64,        // For timeout
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VipKey {
    pub ip: u32,
    pub port: u16,
    pub proto: u8,
    pub _padding: [u8; 5],
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VipMeta {
    pub backend_count: u16,
    pub vip_id: u16,
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct EthHdr {
    pub dst_addr: [u8; 6],
    pub src_addr: [u8; 6],
    pub ether_type: u16,
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct Ipv4Hdr {
    pub ver_ihl: u8,
    pub tos: u8,
    pub tot_len: u16,
    pub id: u16,
    pub frag_off: u16,
    pub ttl: u8,
    pub proto: u8,
    pub check: u16,
    pub src_addr: u32,
    pub dst_addr: u32,
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct TcpHdr {
    pub src_port: u16,
    pub dst_port: u16,
    pub seq: u32,
    pub ack_seq: u32,
    pub doff_res: u8,
    pub flags: u8,
    pub window: u16,
    pub check: u16,
    pub urg_ptr: u16,
}

#[repr(C, packed)]
#[derive(Debug, Clone, Copy)]
pub struct UdpHdr {
    pub src_port: u16,
    pub dst_port: u16,
    pub len: u16,
    pub check: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RealServer {
    pub ip: u32,
    pub port: u16,
    pub mac: [u8; 6],
    pub _padding: [u8; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct BackendKey {
    pub vip_id: u16,
    pub index: u16,
}

#[cfg(feature = "user")]
unsafe impl aya::Pod for SessionKey {}
#[cfg(feature = "user")]
unsafe impl aya::Pod for Session {}
#[cfg(feature = "user")]
unsafe impl aya::Pod for VipKey {}
#[cfg(feature = "user")]
unsafe impl aya::Pod for VipMeta {}
#[cfg(feature = "user")]
unsafe impl aya::Pod for BackendKey {}
#[cfg(feature = "user")]
unsafe impl aya::Pod for RealServer {}
