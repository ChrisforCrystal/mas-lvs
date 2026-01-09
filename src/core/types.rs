use pnet::util::MacAddr;
use serde::Deserialize;
use std::net::IpAddr;
use std::time::Instant;

#[derive(Debug, Clone, Deserialize)]
pub struct VirtualServer {
    pub name: String,
    pub address: IpAddr,
    pub port: u16,
    pub protocol: String,  // "tcp" or "udp"
    pub scheduler: String, // "rr", "lc"
    pub real_servers: Vec<RealServer>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RealServer {
    pub address: IpAddr,
    pub port: u16,
    pub mac: String, // e.g. "02:42:AC:14:00:0A"
    #[serde(default = "default_weight")]
    pub weight: u32,
}

fn default_weight() -> u32 {
    1
}

// Session Key for 5-tuple lookup
#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub struct SessionKey {
    pub src_ip: IpAddr,
    pub src_port: u16,
    pub dst_ip: IpAddr,
    pub dst_port: u16,
    pub proto: u8, // 6=TCP, 17=UDP
}

#[derive(Debug, Clone)]
pub struct Session {
    pub backend: RealServer,
    pub client_mac: MacAddr, // Added: Store Client's MAC for return path
    pub last_seen: Instant,
    // For MVP, simple state tracking could be boolean or enum
    pub established: bool,
}
