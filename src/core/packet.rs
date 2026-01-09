use pnet::packet::ipv4::{Ipv4Packet, MutableIpv4Packet};
use pnet::packet::tcp::{ipv4_checksum, MutableTcpPacket, TcpPacket};
use pnet::packet::{MutablePacket, Packet};
use std::net::{IpAddr, Ipv4Addr};

// Re-export trait
pub trait L4Packet {
    fn source_ip(&self) -> IpAddr;
    fn dest_ip(&self) -> IpAddr;
    fn source_port(&self) -> u16;
    fn dest_port(&self) -> u16;
    fn protocol(&self) -> u8; // 6 or 17

    // Modification methods for NAT
    fn set_source_ip(&mut self, ip: IpAddr);
    fn set_dest_ip(&mut self, ip: IpAddr);
    fn set_source_port(&mut self, port: u16);
    fn set_dest_port(&mut self, port: u16);

    // Checksum recalculation
    fn update_checksums(&mut self);

    #[allow(dead_code)]
    fn payload(&self) -> &[u8];
}

// Concrete implementation for IPv4+TCP
pub struct TcpPacketWrapper<'a> {
    pub ipv4: MutableIpv4Packet<'a>,
}

impl<'a> L4Packet for TcpPacketWrapper<'a> {
    fn source_ip(&self) -> IpAddr {
        IpAddr::V4(self.ipv4.get_source())
    }

    fn dest_ip(&self) -> IpAddr {
        IpAddr::V4(self.ipv4.get_destination())
    }

    fn source_port(&self) -> u16 {
        if let Some(tcp) = TcpPacket::new(self.ipv4.payload()) {
            return tcp.get_source();
        }
        0 // Should not handle execution if fail?
    }

    fn dest_port(&self) -> u16 {
        if let Some(tcp) = TcpPacket::new(self.ipv4.payload()) {
            return tcp.get_destination();
        }
        0
    }

    fn protocol(&self) -> u8 {
        6
    }

    fn set_source_ip(&mut self, ip: IpAddr) {
        if let IpAddr::V4(addr) = ip {
            self.ipv4.set_source(addr);
        }
    }

    fn set_dest_ip(&mut self, ip: IpAddr) {
        if let IpAddr::V4(addr) = ip {
            self.ipv4.set_destination(addr);
        }
    }

    fn set_source_port(&mut self, port: u16) {
        if let Some(mut tcp) = MutableTcpPacket::new(self.ipv4.payload_mut()) {
            tcp.set_source(port);
        }
    }

    fn set_dest_port(&mut self, port: u16) {
        if let Some(mut tcp) = MutableTcpPacket::new(self.ipv4.payload_mut()) {
            tcp.set_destination(port);
        }
    }

    fn update_checksums(&mut self) {
        let src = self.ipv4.get_source();
        let dst = self.ipv4.get_destination();

        // 1. IP Checksum
        self.ipv4.set_checksum(0); // 必须先置零！
        self.ipv4
            .set_checksum(pnet::packet::ipv4::checksum(&self.ipv4.to_immutable()));

        // 2. TCP Checksum
        if let Some(mut tcp) = MutableTcpPacket::new(self.ipv4.payload_mut()) {
            tcp.set_checksum(0); // 必须先置零！
            let tcp_immut = tcp.to_immutable();
            tcp.set_checksum(ipv4_checksum(&tcp_immut, &src, &dst));
        }
    }

    fn payload(&self) -> &[u8] {
        self.ipv4.payload()
    }
}

// Helpers
pub fn update_tcp_checksum_raw(ipv4: &mut MutableIpv4Packet) {
    let src = ipv4.get_source();
    let dst = ipv4.get_destination();
    if let Some(mut tcp) = MutableTcpPacket::new(ipv4.payload_mut()) {
        tcp.set_checksum(ipv4_checksum(&tcp.to_immutable(), &src, &dst));
    }
}

pub fn update_ip_checksum_raw(ipv4: &mut MutableIpv4Packet) {
    ipv4.set_checksum(pnet::packet::ipv4::checksum(&ipv4.to_immutable()));
}

// Concrete implementation for IPv4+UDP
pub struct UdpPacketWrapper<'a> {
    pub ipv4: MutableIpv4Packet<'a>,
}

impl<'a> L4Packet for UdpPacketWrapper<'a> {
    fn source_ip(&self) -> IpAddr {
        IpAddr::V4(self.ipv4.get_source())
    }

    fn dest_ip(&self) -> IpAddr {
        IpAddr::V4(self.ipv4.get_destination())
    }

    fn source_port(&self) -> u16 {
        if let Some(udp) = pnet::packet::udp::UdpPacket::new(self.ipv4.payload()) {
            return udp.get_source();
        }
        0
    }

    fn dest_port(&self) -> u16 {
        if let Some(udp) = pnet::packet::udp::UdpPacket::new(self.ipv4.payload()) {
            return udp.get_destination();
        }
        0
    }

    fn protocol(&self) -> u8 {
        17
    }

    fn set_source_ip(&mut self, ip: IpAddr) {
        if let IpAddr::V4(addr) = ip {
            self.ipv4.set_source(addr);
        }
    }

    fn set_dest_ip(&mut self, ip: IpAddr) {
        if let IpAddr::V4(addr) = ip {
            self.ipv4.set_destination(addr);
        }
    }

    fn set_source_port(&mut self, port: u16) {
        if let Some(mut udp) = pnet::packet::udp::MutableUdpPacket::new(self.ipv4.payload_mut()) {
            udp.set_source(port);
        }
    }

    fn set_dest_port(&mut self, port: u16) {
        if let Some(mut udp) = pnet::packet::udp::MutableUdpPacket::new(self.ipv4.payload_mut()) {
            udp.set_destination(port);
        }
    }

    fn update_checksums(&mut self) {
        let src = self.ipv4.get_source();
        let dst = self.ipv4.get_destination();

        // 1. IP Checksum
        self.ipv4
            .set_checksum(pnet::packet::ipv4::checksum(&self.ipv4.to_immutable()));

        // 2. UDP Checksum
        if let Some(mut udp) = pnet::packet::udp::MutableUdpPacket::new(self.ipv4.payload_mut()) {
            udp.set_checksum(0); // 必须先置零！
            let udp_immut = udp.to_immutable();
            udp.set_checksum(pnet::packet::udp::ipv4_checksum(&udp_immut, &src, &dst));
        }
    }

    fn payload(&self) -> &[u8] {
        self.ipv4.payload()
    }
}
