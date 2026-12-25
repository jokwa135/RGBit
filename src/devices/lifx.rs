//! Native LIFX LAN Protocol driver (UDP port 56700).
//! Implements binary 36-byte LIFX framing, broadcast discovery (`GetService`/`StateService`,
//! `GetLabel`/`StateLabel`), and direct colour/power control (`SetColor`, `SetPower`).

use super::{DeviceCapabilities, DeviceKind, Effect, RgbDevice, Speed, Transport, Zone};
use crate::color::Rgb;
use anyhow::{bail, Result};
use std::collections::BTreeMap;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

pub const DEFAULT_PORT: u16 = 56700;
pub const HEADER_SIZE: usize = 36;
pub const LIFX_PROTOCOL: u16 = 1024;
pub const DEFAULT_SOURCE: u32 = 0x5247_4249; // "RGBI"
pub const NEUTRAL_KELVIN: u16 = 3500;

pub const PKT_GET_SERVICE: u16 = 2;
pub const PKT_STATE_SERVICE: u16 = 3;
pub const PKT_GET_LABEL: u16 = 23;
pub const PKT_STATE_LABEL: u16 = 25;
pub const PKT_SET_COLOR: u16 = 102;
pub const PKT_SET_POWER: u16 = 117;

/// Decoded 36-byte LIFX LAN packet header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LifxHeader {
    pub size: u16,
    pub tagged: bool,
    pub source: u32,
    pub target: [u8; 8],
    pub res_required: bool,
    pub ack_required: bool,
    pub sequence: u8,
    pub pkt_type: u16,
}

impl LifxHeader {
    pub fn new(pkt_type: u16, target: [u8; 8], source: u32, sequence: u8) -> Self {
        Self {
            size: HEADER_SIZE as u16,
            tagged: target == [0u8; 8],
            source,
            target,
            res_required: false,
            ack_required: false,
            sequence,
            pkt_type,
        }
    }
}

/// Convert a 6-byte MAC address to an 8-byte LIFX target field.
pub fn mac_to_target(mac: [u8; 6]) -> [u8; 8] {
    [mac[0], mac[1], mac[2], mac[3], mac[4], mac[5], 0, 0]
}

/// Encode a LIFX LAN header and payload into a complete binary UDP packet.
pub fn encode_packet(header: &LifxHeader, payload: &[u8]) -> Vec<u8> {
    let total_size = (HEADER_SIZE + payload.len()) as u16;
    let proto_flags: u16 =
        LIFX_PROTOCOL | (1 << 12) | if header.tagged { 1 << 13 } else { 0 };
    let ack_res: u8 =
        (if header.res_required { 0x01 } else { 0 }) | (if header.ack_required { 0x02 } else { 0 });

    let mut pkt = Vec::with_capacity(total_size as usize);
    // Frame (8 bytes)
    pkt.extend_from_slice(&total_size.to_le_bytes());
    pkt.extend_from_slice(&proto_flags.to_le_bytes());
    pkt.extend_from_slice(&header.source.to_le_bytes());
    // Frame Address (16 bytes)
    pkt.extend_from_slice(&header.target);
    pkt.extend_from_slice(&[0u8; 6]);
    pkt.push(ack_res);
    pkt.push(header.sequence);
    // Protocol Header (12 bytes)
    pkt.extend_from_slice(&0u64.to_le_bytes());
    pkt.extend_from_slice(&header.pkt_type.to_le_bytes());
    pkt.extend_from_slice(&0u16.to_le_bytes());
    // Payload
    pkt.extend_from_slice(payload);
    pkt
}

/// Decode a binary LIFX LAN UDP packet into its header and payload slice.
pub fn decode_packet(data: &[u8]) -> Option<(LifxHeader, &[u8])> {
    if data.len() < HEADER_SIZE {
        return None;
    }
    let size = u16::from_le_bytes([data[0], data[1]]);
    if (size as usize) < HEADER_SIZE || (size as usize) > data.len() {
        return None;
    }
    let proto_flags = u16::from_le_bytes([data[2], data[3]]);
    if (proto_flags & 0x0FFF) != LIFX_PROTOCOL {
        return None;
    }
    let tagged = (proto_flags & (1 << 13)) != 0;
    let source = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
    let mut target = [0u8; 8];
    target.copy_from_slice(&data[8..16]);
    let ack_res = data[22];
    let res_required = (ack_res & 0x01) != 0;
    let ack_required = (ack_res & 0x02) != 0;
    let sequence = data[23];
    let pkt_type = u16::from_le_bytes([data[32], data[33]]);

    let header = LifxHeader {
        size,
        tagged,
        source,
        target,
        res_required,
        ack_required,
        sequence,
        pkt_type,
    };
    Some((header, &data[HEADER_SIZE..size as usize]))
}

/// Decode a `StateService (3)` payload into `(service, port)`.
pub fn decode_state_service(payload: &[u8]) -> Option<(u8, u32)> {
    if payload.len() < 5 {
        return None;
    }
    let service = payload[0];
    let port = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]);
    Some((service, port))
}

/// Decode a 32-byte null-terminated/null-padded UTF-8 `StateLabel (25)` payload.
pub fn decode_state_label(payload: &[u8]) -> String {
    let slice = &payload[..payload.len().min(32)];
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).trim().to_string()
}

/// Build a broadcast `GetService (2)` discovery packet.
pub fn build_get_service(source: u32, sequence: u8) -> Vec<u8> {
    let mut hdr = LifxHeader::new(PKT_GET_SERVICE, [0u8; 8], source, sequence);
    hdr.tagged = true;
    hdr.res_required = true;
    encode_packet(&hdr, &[])
}

/// Build a `GetLabel (23)` packet for a device target.
pub fn build_get_label(source: u32, target: [u8; 8], sequence: u8) -> Vec<u8> {
    let mut hdr = LifxHeader::new(PKT_GET_LABEL, target, source, sequence);
    hdr.res_required = true;
    encode_packet(&hdr, &[])
}

/// Build a `SetPower (117)` packet (`level`: 0 or 65535, `duration_ms` transition).
pub fn build_set_power(
    source: u32,
    target: [u8; 8],
    sequence: u8,
    on: bool,
    duration_ms: u32,
) -> Vec<u8> {
    let hdr = LifxHeader::new(PKT_SET_POWER, target, source, sequence);
    let level: u16 = if on { 65535 } else { 0 };
    let mut payload = [0u8; 6];
    payload[0..2].copy_from_slice(&level.to_le_bytes());
    payload[2..6].copy_from_slice(&duration_ms.to_le_bytes());
    encode_packet(&hdr, &payload)
}

/// Convert 8-bit `Rgb` into LIFX `(hue, saturation, brightness, kelvin)`.
/// Uses 3500K neutral white when saturation is 0 (and as the standard white point).
pub fn rgb_to_hsbk(c: Rgb) -> (u16, u16, u16, u16) {
    let r = c.r as f32 / 255.0;
    let g = c.g as f32 / 255.0;
    let b = c.b as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;

    let bri = (max * 65535.0).round().clamp(0.0, 65535.0) as u16;
    if max <= 0.0 {
        return (0, 0, 0, NEUTRAL_KELVIN);
    }

    let sat = ((delta / max) * 65535.0).round().clamp(0.0, 65535.0) as u16;
    if sat == 0 || delta <= 0.0 {
        return (0, 0, bri, NEUTRAL_KELVIN);
    }

    let hue_deg = if (max - r).abs() < f32::EPSILON {
        60.0 * ((g - b) / delta).rem_euclid(6.0)
    } else if (max - g).abs() < f32::EPSILON {
        60.0 * (((b - r) / delta) + 2.0)
    } else {
        60.0 * (((r - g) / delta) + 4.0)
    };
    let hue = ((hue_deg / 360.0) * 65535.0).round().clamp(0.0, 65535.0) as u16;
    (hue, sat, bri, NEUTRAL_KELVIN)
}

/// Build a `SetColor (102)` packet from an `Rgb` value and transition duration.
pub fn build_set_color(
    source: u32,
    target: [u8; 8],
    sequence: u8,
    c: Rgb,
    duration_ms: u32,
) -> Vec<u8> {
    let hdr = LifxHeader::new(PKT_SET_COLOR, target, source, sequence);
    let (hue, sat, bri, kelvin) = rgb_to_hsbk(c);
    let mut payload = [0u8; 13];
    payload[0] = 0; // reserved
    payload[1..3].copy_from_slice(&hue.to_le_bytes());
    payload[3..5].copy_from_slice(&sat.to_le_bytes());
    payload[5..7].copy_from_slice(&bri.to_le_bytes());
    payload[7..9].copy_from_slice(&kelvin.to_le_bytes());
    payload[9..13].copy_from_slice(&duration_ms.to_le_bytes());
    encode_packet(&hdr, &payload)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LifxDiscovery {
    pub host: String,
    pub port: u16,
    pub mac: [u8; 6],
    pub label: String,
}

/// Broadcast LIFX `GetService` on UDP 56700 and query each responding bulb's label.
/// Returns an empty vector gracefully if binding or networking fails.
pub fn discover(timeout: Duration) -> Vec<LifxDiscovery> {
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else {
        return Vec::new();
    };
    let _ = sock.set_broadcast(true);
    let _ = sock.set_read_timeout(Some(Duration::from_millis(80)));

    let broadcast = SocketAddr::from((Ipv4Addr::BROADCAST, DEFAULT_PORT));
    let query = build_get_service(DEFAULT_SOURCE, 1);
    if sock.send_to(&query, broadcast).is_err() {
        return Vec::new();
    }

    let mut devices: BTreeMap<[u8; 6], LifxDiscovery> = BTreeMap::new();
    let mut seq: u8 = 2;
    let mut buf = [0u8; 512];
    let start = Instant::now();

    while start.elapsed() < timeout {
        match sock.recv_from(&mut buf) {
            Ok((n, src)) => {
                let Some((hdr, payload)) = decode_packet(&buf[..n]) else {
                    continue;
                };
                let mut mac = [0u8; 6];
                mac.copy_from_slice(&hdr.target[0..6]);

                match hdr.pkt_type {
                    PKT_STATE_SERVICE => {
                        let Some((service, raw_port)) = decode_state_service(payload) else {
                            continue;
                        };
                        if service != 1 {
                            continue;
                        }
                        let port = u16::try_from(raw_port)
                            .ok()
                            .filter(|&p| p != 0)
                            .unwrap_or(DEFAULT_PORT);
                        let host = src.ip().to_string();

                        let entry = devices.entry(mac).or_insert_with(|| LifxDiscovery {
                            host: host.clone(),
                            port,
                            mac,
                            label: String::new(),
                        });
                        entry.host = host;
                        entry.port = port;

                        if entry.label.is_empty() {
                            let label_req =
                                build_get_label(DEFAULT_SOURCE, mac_to_target(mac), seq);
                            seq = seq.wrapping_add(1);
                            let _ = sock.send_to(&label_req, SocketAddr::new(src.ip(), port));
                        }
                    }
                    PKT_STATE_LABEL => {
                        let label = decode_state_label(payload);
                        if !label.is_empty() {
                            if let Some(entry) = devices.get_mut(&mac) {
                                entry.label = label;
                            }
                        }
                    }
                    _ => {}
                }
            }
            Err(_) => {}
        }
    }

    devices
        .into_values()
        .map(|mut d| {
            if d.label.is_empty() {
                d.label = if d.mac == [0u8; 6] {
                    "LIFX Light".to_string()
                } else {
                    format!("LIFX {:02X}:{:02X}:{:02X}", d.mac[3], d.mac[4], d.mac[5])
                };
            }
            d
        })
        .collect()
}

fn average_rgb(colors: &[Rgb]) -> Rgb {
    if colors.is_empty() {
        return Rgb::BLACK;
    }
    if colors.len() == 1 {
        return colors[0];
    }
    let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
    for c in colors {
        r += c.r as u32;
        g += c.g as u32;
        b += c.b as u32;
    }
    let n = colors.len() as u32;
    Rgb::new((r / n) as u8, (g / n) as u8, (b / n) as u8)
}

pub struct LifxDevice {
    id: String,
    name: String,
    brand: String,
    kind: DeviceKind,
    host: String,
    port: u16,
    target: [u8; 8],
    source: u32,
    seq: u8,
    sock: Option<UdpSocket>,
    powered: Option<bool>,
    last_color: Option<Rgb>,
}

impl LifxDevice {
    pub fn new(
        id: String,
        name: String,
        brand: String,
        kind: DeviceKind,
        host: String,
        port: u16,
    ) -> Result<Self> {
        let host = host.trim().to_string();
        if host.is_empty() {
            bail!("LIFX host cannot be empty");
        }
        Ok(Self {
            id,
            name,
            brand,
            kind,
            host,
            port: if port == 0 { DEFAULT_PORT } else { port },
            target: [0u8; 8],
            source: DEFAULT_SOURCE,
            seq: 1,
            sock: UdpSocket::bind("0.0.0.0:0").ok(),
            powered: None,
            last_color: None,
        })
    }

    #[allow(dead_code)]
    pub fn with_mac(mut self, mac: [u8; 6]) -> Self {
        self.target = mac_to_target(mac);
        self
    }

    fn next_seq(&mut self) -> u8 {
        let s = self.seq;
        self.seq = self.seq.wrapping_add(1);
        s
    }

    fn send_raw(&mut self, pkt: &[u8]) -> Result<()> {
        if self.sock.is_none() {
            self.sock = Some(UdpSocket::bind("0.0.0.0:0")?);
        }
        let target = format!("{}:{}", self.host, self.port);
        self.sock.as_ref().unwrap().send_to(pkt, &target)?;
        Ok(())
    }

    fn show(&mut self, c: Rgb) -> Result<()> {
        if c == Rgb::BLACK {
            if self.powered != Some(false) {
                let seq = self.next_seq();
                let pkt = build_set_power(self.source, self.target, seq, false, 120);
                self.send_raw(&pkt)?;
                self.powered = Some(false);
                self.last_color = Some(Rgb::BLACK);
            }
            return Ok(());
        }
        if self.powered != Some(true) {
            let seq = self.next_seq();
            let pkt = build_set_power(self.source, self.target, seq, true, 120);
            self.send_raw(&pkt)?;
            self.powered = Some(true);
        }
        if self.last_color != Some(c) {
            let seq = self.next_seq();
            let pkt = build_set_color(self.source, self.target, seq, c, 80);
            self.send_raw(&pkt)?;
            self.last_color = Some(c);
        }
        Ok(())
    }
}

impl RgbDevice for LifxDevice {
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
            custom_wired: true,
            identify_blink: true,
            ..Default::default()
        }
    }
    fn zones(&self) -> Vec<Zone> {
        vec![Zone {
            name: "LIFX Light".into(),
            leds: 1,
        }]
    }
    fn set_leds(&mut self, colors: &[Rgb]) -> Result<()> {
        self.show(average_rgb(colors))
    }
    fn set_effect(&mut self, effect: Effect, _speed: Speed) -> Result<()> {
        match effect {
            Effect::Off => self.show(Rgb::BLACK),
            Effect::Static(c) => self.show(c),
            other => self.show(other.still_color()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_framing_and_parsing_roundtrip() {
        let mac = [0xD0, 0x73, 0xD5, 0x11, 0x22, 0x33];
        let mut hdr = LifxHeader::new(PKT_GET_LABEL, mac_to_target(mac), 0x1234_5678, 42);
        hdr.res_required = true;
        hdr.ack_required = true;

        let pkt = encode_packet(&hdr, &[0xAA, 0xBB]);
        assert_eq!(pkt.len(), HEADER_SIZE + 2);
        assert_eq!(u16::from_le_bytes([pkt[0], pkt[1]]), 38);
        // protocol=1024, addressable=1, tagged=0 -> 0x1400
        assert_eq!(u16::from_le_bytes([pkt[2], pkt[3]]), 0x1400);
        assert_eq!(pkt[22], 0x03);
        assert_eq!(pkt[23], 42);
        assert_eq!(u16::from_le_bytes([pkt[32], pkt[33]]), PKT_GET_LABEL);

        let (decoded, payload) = decode_packet(&pkt).expect("valid LIFX packet");
        assert_eq!(decoded.size, 38);
        assert!(!decoded.tagged);
        assert_eq!(decoded.source, 0x1234_5678);
        assert_eq!(&decoded.target[..6], &mac);
        assert!(decoded.res_required);
        assert!(decoded.ack_required);
        assert_eq!(decoded.sequence, 42);
        assert_eq!(decoded.pkt_type, PKT_GET_LABEL);
        assert_eq!(payload, &[0xAA, 0xBB]);
    }

    #[test]
    fn decode_state_service_and_state_label() {
        let mut svc_payload = [0u8; 5];
        svc_payload[0] = 1; // UDP
        svc_payload[1..5].copy_from_slice(&56700u32.to_le_bytes());
        let hdr = LifxHeader::new(PKT_STATE_SERVICE, mac_to_target([1, 2, 3, 4, 5, 6]), 7, 9);
        let pkt = encode_packet(&hdr, &svc_payload);
        let (dec_hdr, payload) = decode_packet(&pkt).unwrap();
        assert_eq!(dec_hdr.pkt_type, PKT_STATE_SERVICE);
        assert_eq!(decode_state_service(payload), Some((1, 56700)));

        let mut lbl_payload = [0u8; 32];
        let text = b"Desk Lamp";
        lbl_payload[..text.len()].copy_from_slice(text);
        let lbl_hdr = LifxHeader::new(PKT_STATE_LABEL, mac_to_target([1, 2, 3, 4, 5, 6]), 7, 10);
        let lbl_pkt = encode_packet(&lbl_hdr, &lbl_payload);
        let (dec_lbl_hdr, lbl_bytes) = decode_packet(&lbl_pkt).unwrap();
        assert_eq!(dec_lbl_hdr.pkt_type, PKT_STATE_LABEL);
        assert_eq!(decode_state_label(lbl_bytes), "Desk Lamp");
    }

    #[test]
    fn set_power_and_set_color_byte_layout() {
        let pwr = build_set_power(DEFAULT_SOURCE, [0u8; 8], 5, true, 250);
        assert_eq!(pwr.len(), HEADER_SIZE + 6);
        assert_eq!(u16::from_le_bytes([pwr[2], pwr[3]]), 0x3400); // tagged + addressable + 1024
        let (hdr, payload) = decode_packet(&pwr).unwrap();
        assert_eq!(hdr.pkt_type, PKT_SET_POWER);
        assert!(hdr.tagged);
        assert_eq!(u16::from_le_bytes([payload[0], payload[1]]), 65535);
        assert_eq!(
            u32::from_le_bytes([payload[2], payload[3], payload[4], payload[5]]),
            250
        );

        let off = build_set_power(DEFAULT_SOURCE, [0u8; 8], 6, false, 0);
        let (_, off_payload) = decode_packet(&off).unwrap();
        assert_eq!(u16::from_le_bytes([off_payload[0], off_payload[1]]), 0);

        let col = build_set_color(DEFAULT_SOURCE, [0u8; 8], 7, Rgb::new(0, 255, 0), 100);
        assert_eq!(col.len(), HEADER_SIZE + 13);
        let (chdr, cpay) = decode_packet(&col).unwrap();
        assert_eq!(chdr.pkt_type, PKT_SET_COLOR);
        assert_eq!(cpay[0], 0); // reserved
        assert_eq!(u16::from_le_bytes([cpay[1], cpay[2]]), 21845); // 120 deg
        assert_eq!(u16::from_le_bytes([cpay[3], cpay[4]]), 65535);
        assert_eq!(u16::from_le_bytes([cpay[5], cpay[6]]), 65535);
        assert_eq!(u16::from_le_bytes([cpay[7], cpay[8]]), NEUTRAL_KELVIN);
        assert_eq!(
            u32::from_le_bytes([cpay[9], cpay[10], cpay[11], cpay[12]]),
            100
        );
    }

    #[test]
    fn rgb_to_hsbk_primary_and_neutral_colors() {
        assert_eq!(rgb_to_hsbk(Rgb::new(255, 0, 0)), (0, 65535, 65535, 3500));
        assert_eq!(
            rgb_to_hsbk(Rgb::new(0, 255, 0)),
            (21845, 65535, 65535, 3500)
        );
        assert_eq!(
            rgb_to_hsbk(Rgb::new(0, 0, 255)),
            (43690, 65535, 65535, 3500)
        );
        assert_eq!(
            rgb_to_hsbk(Rgb::new(255, 255, 0)),
            (10923, 65535, 65535, 3500)
        );
        assert_eq!(rgb_to_hsbk(Rgb::WHITE), (0, 0, 65535, 3500));
        assert_eq!(rgb_to_hsbk(Rgb::BLACK), (0, 0, 0, 3500));
    }
}
