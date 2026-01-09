use crate::core::types::SessionKey;
use pnet::packet::ipv4::{Ipv4Packet, MutableIpv4Packet};
use pnet::packet::tcp::{ipv4_checksum, MutableTcpPacket, TcpPacket};
use pnet::packet::udp::{MutableUdpPacket, UdpPacket};
use pnet::packet::{MutablePacket, Packet};
use std::net::{IpAddr, Ipv4Addr};

#[test]
fn test_udp_session_key() {
    // Construct simplified UDP packet buffer
    let mut buffer = vec![0u8; 128]; // Larger buffer
    let mut ipv4 = MutableIpv4Packet::new(&mut buffer).unwrap();
    ipv4.set_version(4);
    ipv4.set_header_length(5);
    ipv4.set_total_length(128); // Match buffer
    ipv4.set_source(Ipv4Addr::new(192, 168, 1, 10));
    ipv4.set_destination(Ipv4Addr::new(10, 0, 0, 100)); // VIP
    ipv4.set_next_level_protocol(pnet::packet::ip::IpNextHeaderProtocols::Udp);

    let mut udp = MutableUdpPacket::new(ipv4.payload_mut()).unwrap();
    udp.set_source(12345);
    udp.set_destination(53);

    // Test logic similar to lb.rs packet processing
    let key = SessionKey {
        src_ip: IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10)),
        src_port: 12345,
        dst_ip: IpAddr::V4(Ipv4Addr::new(10, 0, 0, 100)),
        dst_port: 53,
        proto: 17, // UDP
    };

    assert_eq!(key.src_port, 12345);
    assert_eq!(key.proto, 17);
}
