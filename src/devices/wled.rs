//! Native WLED network lighting discovery and real-time UDP DDP driver.
//! Zero external dependencies: uses stdlib UDP sockets for mDNS discovery (`_wled._tcp.local`)
//! and Distributed Display Protocol (DDP, UDP port 4048) for low-latency frame streaming.

use super::{ColourOrder, DeviceCapabilities, DeviceKind, Effect, RgbDevice, Speed, Transport, Zone};
use crate::color::Rgb;
use anyhow::{anyhow, Result};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::time::{Duration, Instant};

pub const DEFAULT_DDP_PORT: u16 = 4048;

#[derive(Clone, Debug)]
pub struct DiscoveredWled {
    pub host: String,
    pub name: String,
    pub leds: usize,
    #[allow(dead_code)]
    pub version: String,
}

/// Build a standard DDP (Distributed Display Protocol) packet for a slice of LEDs.
pub fn build_ddp_packet(
    colors: &[Rgb],
    order: ColourOrder,
    led_offset: usize,
    push: bool,
    seq: u8,
) -> Vec<u8> {
    let count = colors.len().min(480);
    let data_len = (count * 3) as u16;
    let byte_offset = (led_offset * 3) as u32;
    let flags: u8 = 0x40 | if push { 0x01 } else { 0x00 }; // version 1 + optional push
    let mut pkt = Vec::with_capacity(10 + data_len as usize);
    pkt.push(flags);
    pkt.push(seq & 0x0F);
    pkt.push(0x01); // RGB 8-bit data type
    pkt.push(0x01); // default output ID
    pkt.extend_from_slice(&byte_offset.to_be_bytes());
    pkt.extend_from_slice(&data_len.to_be_bytes());
    for c in colors.iter().take(count) {
        pkt.extend_from_slice(&order.bytes(*c));
    }
    pkt
}

/// Query `http://<host>/json/info` over raw HTTP/1.1 to inspect a WLED controller.
pub fn probe_host(host: &str, timeout: Duration) -> Result<DiscoveredWled> {
    let addr = format!("{host}:80");
    let sock_addr: SocketAddr = addr
        .parse()
        .or_else(|_| {
            std::net::ToSocketAddrs::to_socket_addrs(&addr.as_str())?
                .next()
                .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "unresolved"))
        })?;
    let mut stream = TcpStream::connect_timeout(&sock_addr, timeout)?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    let req = format!(
        "GET /json/info HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nUser-Agent: RGBit\r\n\r\n"
    );
    stream.write_all(req.as_bytes())?;
    let mut resp = Vec::new();
    let _ = stream.read_to_end(&mut resp);
    let text = String::from_utf8_lossy(&resp);
    let body = text
        .split_once("\r\n\r\n")
        .map(|(_, b)| b)
        .unwrap_or(&text);
    let v: serde_json::Value = serde_json::from_str(body.trim())
        .map_err(|e| anyhow!("not a WLED JSON response: {e}"))?;
    let name = v
        .get("name")
        .and_then(|x| x.as_str())
        .unwrap_or("WLED")
        .to_string();
    let leds = v
        .get("leds")
        .and_then(|x| x.get("count"))
        .and_then(|x| x.as_u64())
        .unwrap_or(30)
        .clamp(1, 2048) as usize;
    let version = v
        .get("ver")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    Ok(DiscoveredWled {
        host: host.to_string(),
        name,
        leds,
        version,
    })
}

/// Broadcast an mDNS PTR query for `_wled._tcp.local` and probe responding hosts.
pub fn discover(timeout: Duration) -> Vec<DiscoveredWled> {
    // Minimal DNS query packet for PTR _wled._tcp.local (unicast response bit set).
    #[rustfmt::skip]
    const MDNS_QUERY: &[u8] = &[
        0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x05, b'_', b'w', b'l', b'e', b'd',
        0x04, b'_', b't', b'c', b'p',
        0x05, b'l', b'o', b'c', b'a', b'l',
        0x00,
        0x00, 0x0C, // PTR
        0x80, 0x01, // IN + QU (request unicast reply)
    ];

    let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else {
        return Vec::new();
    };
    let _ = sock.set_read_timeout(Some(Duration::from_millis(120)));
    let target = SocketAddr::from((Ipv4Addr::new(224, 0, 0, 251), 5353));
    let _ = sock.send_to(MDNS_QUERY, target);

    let mut ips = std::collections::BTreeSet::new();
    let start = Instant::now();
    let mut buf = [0u8; 1500];
    while start.elapsed() < timeout {
        match sock.recv_from(&mut buf) {
            Ok((n, src)) if n > 12 => {
                if let SocketAddr::V4(v4) = src {
                    // Confirm packet mentions "wled" before probing.
                    let lower = String::from_utf8_lossy(&buf[..n]).to_ascii_lowercase();
                    if lower.contains("wled") {
                        ips.insert(v4.ip().to_string());
                    }
                }
            }
            _ => {}
        }
    }

    let mut found = Vec::new();
    for ip in ips {
        if let Ok(info) = probe_host(&ip, Duration::from_millis(700)) {
            found.push(info);
        }
    }
    found
}

pub struct WledDevice {
    id: String,
    name: String,
    brand: String,
    kind: DeviceKind,
    host: String,
    port: u16,
    leds: usize,
    order: ColourOrder,
    sock: Option<UdpSocket>,
    seq: u8,
}

impl WledDevice {
    pub fn new(
        id: String,
        name: String,
        brand: String,
        kind: DeviceKind,
        host: String,
        port: u16,
        leds: usize,
        order: ColourOrder,
    ) -> Self {
        let sock = UdpSocket::bind("0.0.0.0:0").ok();
        Self {
            id,
            name,
            brand,
            kind,
            host,
            port: if port == 0 { DEFAULT_DDP_PORT } else { port },
            leds: leds.clamp(1, 2048),
            order,
            sock,
            seq: 1,
        }
    }

    fn send_ddp(&mut self, colors: &[Rgb]) -> Result<()> {
        if self.sock.is_none() {
            self.sock = Some(UdpSocket::bind("0.0.0.0:0")?);
        }
        let target = format!("{}:{}", self.host, self.port);
        let sock = self.sock.as_ref().unwrap();
        let mut padded = colors.to_vec();
        padded.resize(self.leds, colors.last().copied().unwrap_or(Rgb::BLACK));
        let chunks: Vec<&[Rgb]> = padded.chunks(480).collect();
        let last = chunks.len().saturating_sub(1);
        for (i, chunk) in chunks.iter().enumerate() {
            let pkt = build_ddp_packet(chunk, self.order, i * 480, i == last, self.seq);
            sock.send_to(&pkt, &target)?;
            self.seq = (self.seq % 15) + 1;
        }
        Ok(())
    }
}

impl RgbDevice for WledDevice {
    fn id(&self) -> String {
        self.id.clone()
    }
    fn name(&self) -> String {
        self.name.clone()
    }
    fn brand(&self) -> String {
        self.brand.clone()
    }
    fn transport(&self) -> Transport {
        Transport::Lan
    }
    fn kind(&self) -> DeviceKind {
        self.kind
    }
    fn capabilities(&self) -> DeviceCapabilities {
        DeviceCapabilities {
            direct_rgb: true,
            colour_order: true,
            custom_wired: true,
            identify_blink: true,
            ..Default::default()
        }
    }
    fn zones(&self) -> Vec<Zone> {
        vec![Zone {
            name: "WLED Strip".into(),
            leds: self.leds,
        }]
    }
    fn supports_colour_order(&self) -> bool {
        true
    }
    fn set_colour_order(&mut self, order: ColourOrder) {
        self.order = order;
    }
    fn set_leds(&mut self, colors: &[Rgb]) -> Result<()> {
        self.send_ddp(colors)
    }
    fn set_effect(&mut self, effect: Effect, speed: Speed) -> Result<()> {
        let colors = crate::engine::frame(effect, speed, 0.0, &self.led_positions());
        self.send_ddp(&colors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ddp_packet_encodes_header_push_flag_and_colour_order() {
        let pkt = build_ddp_packet(&[Rgb::new(10, 20, 30)], ColourOrder::Grb, 0, true, 3);
        assert_eq!(pkt.len(), 13);
        assert_eq!(pkt[0], 0x41); // v1 + push
        assert_eq!(pkt[1], 3);
        assert_eq!(&pkt[8..10], &[0, 3]); // 3 bytes payload
        assert_eq!(&pkt[10..13], &[20, 10, 30]); // GRB
    }
}
