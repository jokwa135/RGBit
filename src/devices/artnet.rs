//! Pro DMX lighting streaming drivers: Art-Net 4 (UDP 6454) and sACN / ANSI E1.31 (UDP 5568).
//! Supports addressable LED controllers (QuinLED, Falcon, Advatek, ESPixelStick, ENTTEC, WLED DMX)
//! with automatic multi-universe splitting (>170 RGB LEDs per 512-channel universe) and `ColourOrder`.

use super::{
    ColourOrder, DeviceCapabilities, DeviceKind, Effect, RgbDevice, Speed, Transport, Zone,
};
use crate::color::Rgb;
use anyhow::{bail, Result};
use std::collections::BTreeSet;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

pub const ARTNET_PORT: u16 = 6454;
pub const SACN_PORT: u16 = 5568;

pub const ARTNET_HEADER: &[u8; 8] = b"Art-Net\0";
pub const ARTNET_OP_POLL: u16 = 0x2000;
pub const ARTNET_OP_POLL_REPLY: u16 = 0x2100;
pub const ARTNET_OP_DMX: u16 = 0x5000;
pub const ARTNET_PROT_VER: u16 = 14;

pub const SACN_HEADER_SIZE: usize = 126;
pub const SACN_ACN_PID: &[u8; 12] = b"ASC-E1.17\0\0\0";
pub const SACN_VECTOR_ROOT_DATA: u32 = 0x0000_0004;
pub const SACN_VECTOR_E131_DATA: u32 = 0x0000_0002;
pub const SACN_VECTOR_DMP_SET_PROPERTY: u8 = 0x02;
pub const SACN_DEFAULT_PRIORITY: u8 = 100;

/// Compute the standard ANSI E1.31 multicast IPv4 address `239.255.<hi>.<lo>` for a universe.
pub fn sacn_multicast_ip(universe: u16) -> Ipv4Addr {
    Ipv4Addr::new(239, 255, (universe >> 8) as u8, (universe & 0xFF) as u8)
}

/// Split an RGB LED strip across consecutive 512-channel DMX universes respecting `ColourOrder`
/// and 1-based `start_channel` (on the starting universe; subsequent universes start at channel 1).
pub fn split_dmx_universes(
    colors: &[Rgb],
    order: ColourOrder,
    start_universe: u16,
    start_channel: u16,
) -> Vec<(u16, Vec<u8>)> {
    if colors.is_empty() {
        return Vec::new();
    }
    let first_offset = (start_channel.clamp(1, 510) - 1) as usize;
    let mut frames = Vec::new();
    let mut idx = 0usize;
    let mut u_offset = 0u16;

    while idx < colors.len() {
        let offset = if u_offset == 0 { first_offset } else { 0 };
        let max_leds = (512 - offset) / 3;
        let take = (colors.len() - idx).min(max_leds);
        let mut dmx = Vec::with_capacity(offset + take * 3);
        dmx.resize(offset, 0u8);
        for c in &colors[idx..idx + take] {
            dmx.extend_from_slice(&order.bytes(*c));
        }
        let Some(universe) = start_universe.checked_add(u_offset) else {
            break;
        };
        frames.push((universe, dmx));
        idx += take;
        u_offset = u_offset.saturating_add(1);
    }
    frames
}

/// Build an Art-Net 4 `ArtDMX` (`OpCode 0x5000`) packet with exact 18-byte header and even DMX length (`2..=512`).
pub fn build_artdmx_packet(universe: u16, sequence: u8, dmx_data: &[u8]) -> Vec<u8> {
    let raw_len = dmx_data.len().min(512);
    let padded_len = if raw_len < 2 {
        2
    } else if raw_len % 2 == 1 {
        (raw_len + 1).min(512)
    } else {
        raw_len
    };
    let len_u16 = padded_len as u16;

    let mut pkt = Vec::with_capacity(18 + padded_len);
    pkt.extend_from_slice(ARTNET_HEADER); // 0..8
    pkt.extend_from_slice(&ARTNET_OP_DMX.to_le_bytes()); // 8..10
    pkt.extend_from_slice(&ARTNET_PROT_VER.to_be_bytes()); // 10..12
    pkt.push(sequence); // 12
    pkt.push(0); // 13 Physical
    pkt.extend_from_slice(&(universe & 0x7FFF).to_le_bytes()); // 14..16 Universe LE
    pkt.extend_from_slice(&len_u16.to_be_bytes()); // 16..18 Length BE
    pkt.extend_from_slice(&dmx_data[..raw_len]);
    pkt.resize(18 + padded_len, 0);
    pkt
}

/// Build an Art-Net 4 `ArtPoll` (`OpCode 0x2000`) discovery packet.
pub fn build_artpoll_packet() -> [u8; 14] {
    let mut pkt = [0u8; 14];
    pkt[0..8].copy_from_slice(ARTNET_HEADER);
    pkt[8..10].copy_from_slice(&ARTNET_OP_POLL.to_le_bytes());
    pkt[10..12].copy_from_slice(&ARTNET_PROT_VER.to_be_bytes());
    pkt[12] = 0x00; // Flags
    pkt[13] = 0x00; // DiagPriority
    pkt
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtNetDiscovery {
    pub host: String,
    pub short_name: String,
    pub long_name: String,
    pub universe: u16,
}

fn read_null_terminated(slice: &[u8]) -> String {
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).trim().to_string()
}

/// Parse an Art-Net `ArtPollReply` (`OpCode 0x2100`) packet.
pub fn parse_artpoll_reply(data: &[u8], fallback_ip: Option<Ipv4Addr>) -> Option<ArtNetDiscovery> {
    if data.len() < 194 || &data[0..8] != ARTNET_HEADER {
        return None;
    }
    let opcode = u16::from_le_bytes([data[8], data[9]]);
    if opcode != ARTNET_OP_POLL_REPLY {
        return None;
    }

    let raw_ip = Ipv4Addr::new(data[10], data[11], data[12], data[13]);
    let ip = if raw_ip.is_unspecified() {
        fallback_ip.unwrap_or(raw_ip)
    } else {
        raw_ip
    };

    let net_switch = (data[18] & 0x7F) as u16;
    let sub_switch = (data[19] & 0x0F) as u16;
    let sw_out_0 = (data[190] & 0x0F) as u16;
    let universe = (net_switch << 8) | (sub_switch << 4) | sw_out_0;

    let short_name = read_null_terminated(&data[26..44]);
    let long_name = read_null_terminated(&data[44..108]);

    Some(ArtNetDiscovery {
        host: ip.to_string(),
        short_name,
        long_name,
        universe,
    })
}

/// Broadcast an `ArtPoll` packet on UDP 6454 and collect `ArtPollReply` responses.
pub fn discover_artnet(timeout: Duration) -> Vec<ArtNetDiscovery> {
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else {
        return Vec::new();
    };
    let _ = sock.set_broadcast(true);
    let _ = sock.set_read_timeout(Some(Duration::from_millis(100)));

    let poll = build_artpoll_packet();
    let broadcast = SocketAddr::from((Ipv4Addr::BROADCAST, ARTNET_PORT));
    if sock.send_to(&poll, broadcast).is_err() {
        return Vec::new();
    }

    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    let mut buf = [0u8; 512];
    let start = Instant::now();

    while start.elapsed() < timeout {
        if let Ok((n, src)) = sock.recv_from(&mut buf) {
            let fallback = match src {
                SocketAddr::V4(v4) => Some(*v4.ip()),
                SocketAddr::V6(_) => None,
            };
            if let Some(node) = parse_artpoll_reply(&buf[..n], fallback) {
                if seen.insert((node.host.clone(), node.universe)) {
                    out.push(node);
                }
            }
        }
    }
    out
}

/// Build an ANSI E1.31 (sACN) data packet: exact 126-byte Root + Framing + DMP header + DMX slot payload.
pub fn build_sacn_packet(
    cid: &[u8; 16],
    source_name: &str,
    universe: u16,
    sequence: u8,
    priority: u8,
    dmx_data: &[u8],
) -> Vec<u8> {
    let dmx_len = dmx_data.len().min(512);
    let total_len = SACN_HEADER_SIZE + dmx_len;
    let root_fl: u16 = 0x7000 | ((total_len - 16) as u16 & 0x0FFF);
    let framing_fl: u16 = 0x7000 | ((total_len - 38) as u16 & 0x0FFF);
    let dmp_fl: u16 = 0x7000 | ((total_len - 115) as u16 & 0x0FFF);
    let prop_val_count: u16 = (1 + dmx_len) as u16; // start code + channel slots

    let mut pkt = Vec::with_capacity(total_len);
    // Root Layer (38 bytes, offsets 0..38)
    pkt.extend_from_slice(&0x0010u16.to_be_bytes()); // 0..2 Preamble Size
    pkt.extend_from_slice(&0x0000u16.to_be_bytes()); // 2..4 Post-amble Size
    pkt.extend_from_slice(SACN_ACN_PID); // 4..16 ACN Packet Identifier
    pkt.extend_from_slice(&root_fl.to_be_bytes()); // 16..18 Flags & Length
    pkt.extend_from_slice(&SACN_VECTOR_ROOT_DATA.to_be_bytes()); // 18..22 Vector
    pkt.extend_from_slice(cid); // 22..38 CID (16-byte UUID)

    // Framing Layer (77 bytes, offsets 38..115)
    pkt.extend_from_slice(&framing_fl.to_be_bytes()); // 38..40 Flags & Length
    pkt.extend_from_slice(&SACN_VECTOR_E131_DATA.to_be_bytes()); // 40..44 Vector
    let mut name_buf = [0u8; 64];
    let name_bytes = source_name.as_bytes();
    let copy_len = name_bytes.len().min(63);
    name_buf[..copy_len].copy_from_slice(&name_bytes[..copy_len]);
    pkt.extend_from_slice(&name_buf); // 44..108 Source Name (64 bytes, null-terminated)
    pkt.push(priority.min(200)); // 108 Priority
    pkt.extend_from_slice(&0u16.to_be_bytes()); // 109..111 Synchronization Address
    pkt.push(sequence); // 111 Sequence Number
    pkt.push(0x00); // 112 Options
    pkt.extend_from_slice(&universe.clamp(1, 63999).to_be_bytes()); // 113..115 Universe BE

    // DMP Layer (11 bytes header + DMX slots, offsets 115..126 + dmx_len)
    pkt.extend_from_slice(&dmp_fl.to_be_bytes()); // 115..117 Flags & Length
    pkt.push(SACN_VECTOR_DMP_SET_PROPERTY); // 117 Vector (0x02)
    pkt.push(0xA1); // 118 Address Type & Data Type
    pkt.extend_from_slice(&0x0000u16.to_be_bytes()); // 119..121 First Property Address
    pkt.extend_from_slice(&0x0001u16.to_be_bytes()); // 121..123 Address Increment
    pkt.extend_from_slice(&prop_val_count.to_be_bytes()); // 123..125 Property Value Count
    pkt.push(0x00); // 125 DMX512-A Start Code
    pkt.extend_from_slice(&dmx_data[..dmx_len]); // 126.. DMX channels
    pkt
}

/// Derive a stable 16-byte CID (UUID v4 format) from a device id string without external crates.
fn stable_cid(seed: &str) -> [u8; 16] {
    let mut h1: u64 = 0xcbf2_9ce4_8422_2325;
    let mut h2: u64 = 0x8422_2325_cbf2_9ce4;
    for &b in seed.as_bytes() {
        h1 ^= b as u64;
        h1 = h1.wrapping_mul(0x0000_0100_0000_01B3);
        h2 = h2.wrapping_mul(0x0000_0100_0000_01B3) ^ (b as u64).rotate_left(7);
    }
    let mut cid = [0u8; 16];
    cid[0..8].copy_from_slice(&h1.to_be_bytes());
    cid[8..16].copy_from_slice(&h2.to_be_bytes());
    cid[6] = (cid[6] & 0x0F) | 0x40; // version 4
    cid[8] = (cid[8] & 0x3F) | 0x80; // RFC 4122 variant
    cid
}

fn fit_colors(colors: &[Rgb], leds: usize) -> Vec<Rgb> {
    let mut padded = Vec::with_capacity(leds);
    let fill = colors.last().copied().unwrap_or(Rgb::BLACK);
    let copy_n = colors.len().min(leds);
    padded.extend_from_slice(&colors[..copy_n]);
    padded.resize(leds, fill);
    padded
}

pub struct ArtNetDevice {
    id: String,
    name: String,
    brand: String,
    kind: DeviceKind,
    host: String,
    port: u16,
    universe: u16,
    start_channel: u16,
    leds: usize,
    order: ColourOrder,
    sock: Option<UdpSocket>,
    seq: u8,
}

impl ArtNetDevice {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: String,
        name: String,
        brand: String,
        kind: DeviceKind,
        host: String,
        port: u16,
        universe: u16,
        start_channel: u16,
        leds: usize,
        order: ColourOrder,
    ) -> Result<Self> {
        let host = host.trim().to_string();
        if host.is_empty() {
            bail!("Art-Net host cannot be empty");
        }
        let sock = UdpSocket::bind("0.0.0.0:0").ok();
        if let Some(ref s) = sock {
            if host.ends_with(".255") {
                let _ = s.set_broadcast(true);
            }
        }
        Ok(Self {
            id,
            name,
            brand,
            kind,
            host,
            port: if port == 0 { ARTNET_PORT } else { port },
            universe: universe.min(32767),
            start_channel: if start_channel == 0 {
                1
            } else {
                start_channel.clamp(1, 510)
            },
            leds: leds.clamp(1, 4096),
            order,
            sock,
            seq: 1,
        })
    }

    fn send_frame(&mut self, colors: &[Rgb]) -> Result<()> {
        if self.sock.is_none() {
            let s = UdpSocket::bind("0.0.0.0:0")?;
            if self.host.ends_with(".255") {
                let _ = s.set_broadcast(true);
            }
            self.sock = Some(s);
        }
        let padded = fit_colors(colors, self.leds);
        let frames = split_dmx_universes(&padded, self.order, self.universe, self.start_channel);
        let seq = self.seq;
        self.seq = if self.seq == 255 { 1 } else { self.seq + 1 };

        let target = format!("{}:{}", self.host, self.port);
        let sock = self.sock.as_ref().unwrap();
        for (universe, dmx) in frames {
            let pkt = build_artdmx_packet(universe, seq, &dmx);
            sock.send_to(&pkt, &target)?;
        }
        Ok(())
    }
}

impl RgbDevice for ArtNetDevice {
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
            name: "Art-Net DMX".into(),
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
        self.send_frame(colors)
    }
    fn set_effect(&mut self, effect: Effect, speed: Speed) -> Result<()> {
        let colors = crate::engine::frame(effect, speed, 0.0, &self.led_positions());
        self.send_frame(&colors)
    }
}

pub struct SacnDevice {
    id: String,
    name: String,
    brand: String,
    kind: DeviceKind,
    host: String,
    port: u16,
    universe: u16,
    start_channel: u16,
    leds: usize,
    order: ColourOrder,
    cid: [u8; 16],
    sock: Option<UdpSocket>,
    seq: u8,
}

impl SacnDevice {
    /// Create a new sACN / E1.31 streaming device.
    /// Pass an empty `host` (or `"multicast"`) to stream to standard E1.31 multicast `239.255.<hi>.<lo>`,
    /// or a unicast IP/hostname to send directly to a controller.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: String,
        name: String,
        brand: String,
        kind: DeviceKind,
        host: String,
        port: u16,
        universe: u16,
        start_channel: u16,
        leds: usize,
        order: ColourOrder,
    ) -> Result<Self> {
        let host = host.trim().to_string();
        let cid = stable_cid(&id);
        Ok(Self {
            id,
            name,
            brand,
            kind,
            host,
            port: if port == 0 { SACN_PORT } else { port },
            universe: universe.clamp(1, 63999),
            start_channel: if start_channel == 0 {
                1
            } else {
                start_channel.clamp(1, 510)
            },
            leds: leds.clamp(1, 4096),
            order,
            cid,
            sock: UdpSocket::bind("0.0.0.0:0").ok(),
            seq: 0,
        })
    }

    fn use_multicast(&self) -> bool {
        self.host.is_empty() || self.host.eq_ignore_ascii_case("multicast")
    }

    fn send_frame(&mut self, colors: &[Rgb]) -> Result<()> {
        if self.sock.is_none() {
            self.sock = Some(UdpSocket::bind("0.0.0.0:0")?);
        }
        let padded = fit_colors(colors, self.leds);
        let frames = split_dmx_universes(&padded, self.order, self.universe, self.start_channel);
        let seq = self.seq;
        self.seq = self.seq.wrapping_add(1);

        let multicast = self.use_multicast();
        let unicast_target = if multicast {
            String::new()
        } else {
            format!("{}:{}", self.host, self.port)
        };
        let sock = self.sock.as_ref().unwrap();
        for (universe, dmx) in frames {
            if universe == 0 || universe > 63999 {
                break;
            }
            let pkt = build_sacn_packet(
                &self.cid,
                "RGBit",
                universe,
                seq,
                SACN_DEFAULT_PRIORITY,
                &dmx,
            );
            if multicast {
                let target = SocketAddr::from((sacn_multicast_ip(universe), self.port));
                sock.send_to(&pkt, target)?;
            } else {
                sock.send_to(&pkt, &unicast_target)?;
            }
        }
        Ok(())
    }
}

impl RgbDevice for SacnDevice {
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
            name: "sACN E1.31".into(),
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
        self.send_frame(colors)
    }
    fn set_effect(&mut self, effect: Effect, speed: Speed) -> Result<()> {
        let colors = crate::engine::frame(effect, speed, 0.0, &self.led_positions());
        self.send_frame(&colors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artdmx_header_and_even_padding() {
        let pkt = build_artdmx_packet(0x0123, 7, &[10, 20, 30]);
        assert_eq!(pkt.len(), 18 + 4); // 3 channels padded to even 4
        assert_eq!(&pkt[0..8], b"Art-Net\0");
        assert_eq!(&pkt[8..10], &[0x00, 0x50]); // OpDmx LE
        assert_eq!(&pkt[10..12], &[0x00, 0x0E]); // ProtVer 14 BE
        assert_eq!(pkt[12], 7); // Sequence
        assert_eq!(pkt[13], 0); // Physical
        assert_eq!(&pkt[14..16], &[0x23, 0x01]); // Universe LE
        assert_eq!(&pkt[16..18], &[0x00, 0x04]); // Length 4 BE
        assert_eq!(&pkt[18..22], &[10, 20, 30, 0]);
    }

    #[test]
    fn multi_universe_splitting_over_170_leds_and_colour_order() {
        let mut leds = vec![Rgb::new(1, 2, 3); 170];
        leds.push(Rgb::new(10, 20, 30));
        leds.push(Rgb::new(40, 50, 60));

        let frames = split_dmx_universes(&leds, ColourOrder::Grb, 2, 1);
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].0, 2);
        assert_eq!(frames[0].1.len(), 510);
        assert_eq!(&frames[0].1[0..3], &[2, 1, 3]); // GRB
        assert_eq!(frames[1].0, 3);
        assert_eq!(frames[1].1.len(), 6);
        assert_eq!(&frames[1].1[0..6], &[20, 10, 30, 50, 40, 60]);

        // With 1-based start_channel = 4 (3 leading zero channels on first universe)
        let offset_frames = split_dmx_universes(&[Rgb::new(100, 150, 200)], ColourOrder::Bgr, 0, 4);
        assert_eq!(offset_frames.len(), 1);
        assert_eq!(offset_frames[0].1, vec![0, 0, 0, 200, 150, 100]);
    }

    #[test]
    fn artpoll_reply_parsing() {
        let mut reply = vec![0u8; 239];
        reply[0..8].copy_from_slice(ARTNET_HEADER);
        reply[8..10].copy_from_slice(&ARTNET_OP_POLL_REPLY.to_le_bytes());
        reply[10..14].copy_from_slice(&[192, 168, 1, 77]);
        reply[18] = 0x01; // Net 1
        reply[19] = 0x02; // SubNet 2
        reply[26..34].copy_from_slice(b"QuinLED\0");
        reply[44..62].copy_from_slice(b"QuinLED Dig-Quad\0\0");
        reply[190] = 0x03; // SwOut[0] = 3 -> universe = (1<<8)|(2<<4)|3 = 0x0123

        let node = parse_artpoll_reply(&reply, None).expect("valid ArtPollReply");
        assert_eq!(node.host, "192.168.1.77");
        assert_eq!(node.short_name, "QuinLED");
        assert_eq!(node.long_name, "QuinLED Dig-Quad");
        assert_eq!(node.universe, 0x0123);
    }

    #[test]
    fn sacn_e131_header_lengths_vectors_and_multicast_ip() {
        assert_eq!(sacn_multicast_ip(1), Ipv4Addr::new(239, 255, 0, 1));
        assert_eq!(sacn_multicast_ip(258), Ipv4Addr::new(239, 255, 1, 2));
        assert_eq!(sacn_multicast_ip(63999), Ipv4Addr::new(239, 255, 249, 255));

        let cid = stable_cid("sacn-test-1");
        let dmx = vec![0xAAu8; 512];
        let pkt = build_sacn_packet(&cid, "RGBit", 5, 19, 100, &dmx);
        assert_eq!(pkt.len(), SACN_HEADER_SIZE + 512);
        // Root Layer
        assert_eq!(&pkt[0..2], &[0x00, 0x10]); // Preamble size
        assert_eq!(&pkt[2..4], &[0x00, 0x00]); // Post-amble size
        assert_eq!(&pkt[4..16], SACN_ACN_PID);
        assert_eq!(u16::from_be_bytes([pkt[16], pkt[17]]), 0x7000 | (638 - 16));
        assert_eq!(
            u32::from_be_bytes([pkt[18], pkt[19], pkt[20], pkt[21]]),
            SACN_VECTOR_ROOT_DATA
        );
        assert_eq!(&pkt[22..38], &cid);
        // Framing Layer
        assert_eq!(u16::from_be_bytes([pkt[38], pkt[39]]), 0x7000 | (638 - 38));
        assert_eq!(
            u32::from_be_bytes([pkt[40], pkt[41], pkt[42], pkt[43]]),
            SACN_VECTOR_E131_DATA
        );
        assert_eq!(&pkt[44..49], b"RGBit");
        assert_eq!(pkt[108], 100); // Priority
        assert_eq!(pkt[111], 19); // Sequence
        assert_eq!(u16::from_be_bytes([pkt[113], pkt[114]]), 5); // Universe
        // DMP Layer
        assert_eq!(
            u16::from_be_bytes([pkt[115], pkt[116]]),
            0x7000 | (638 - 115)
        );
        assert_eq!(pkt[117], SACN_VECTOR_DMP_SET_PROPERTY);
        assert_eq!(pkt[118], 0xA1);
        assert_eq!(u16::from_be_bytes([pkt[121], pkt[122]]), 1); // Address increment
        assert_eq!(u16::from_be_bytes([pkt[123], pkt[124]]), 513); // Start code + 512 slots
        assert_eq!(pkt[125], 0x00); // DMX start code
        assert_eq!(&pkt[126..130], &[0xAA, 0xAA, 0xAA, 0xAA]);
    }
}
