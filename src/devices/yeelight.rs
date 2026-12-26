//! Native Yeelight LAN SSDP discovery (UDP 239.255.255.250:1982) and TCP JSON-RPC driver (port 55443).
//! Uses persistent, auto-reconnecting TCP sockets with short timeouts so network hiccups never block the RGB loop.

use super::{DeviceCapabilities, DeviceKind, Effect, RgbDevice, Speed, Transport, Zone};
use crate::color::Rgb;
use anyhow::{bail, Result};
use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant};

pub const DEFAULT_PORT: u16 = 55443;
pub const SSDP_PORT: u16 = 1982;
pub const IO_TIMEOUT: Duration = Duration::from_millis(400);

const SSDP_SEARCH_REQUEST: &[u8] =
    b"M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1982\r\nMAN: \"ssdp:discover\"\r\nST: wifi_bulb\r\n\r\n";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YeelightDiscovery {
    pub host: String,
    pub port: u16,
    pub model: String,
    pub name: String,
    pub device_id: String,
}

/// Pack 8-bit RGB channels into Yeelight's 24-bit integer `(r << 16) | (g << 8) | b`.
pub fn pack_rgb(c: Rgb) -> u32 {
    ((c.r as u32) << 16) | ((c.g as u32) << 8) | (c.b as u32)
}

/// Map peak RGB channel intensity (0..=255) to Yeelight brightness percentage clamped to `1..=100`.
pub fn rgb_to_brightness(c: Rgb) -> u8 {
    let peak = c.r.max(c.g).max(c.b) as u32;
    let pct = (peak * 100 + 127) / 255;
    pct.clamp(1, 100) as u8
}

/// Build a `\r\n`-terminated Yeelight JSON-RPC `set_power` command.
pub fn build_power_command(req_id: u32, on: bool) -> String {
    let state = if on { "on" } else { "off" };
    format!("{{\"id\":{req_id},\"method\":\"set_power\",\"params\":[\"{state}\",\"smooth\",150]}}\r\n")
}

/// Build a `\r\n`-terminated Yeelight JSON-RPC `set_rgb` command.
pub fn build_rgb_command(req_id: u32, c: Rgb) -> String {
    let rgb = pack_rgb(c);
    format!("{{\"id\":{req_id},\"method\":\"set_rgb\",\"params\":[{rgb},\"smooth\",120]}}\r\n")
}

/// Build a `\r\n`-terminated Yeelight JSON-RPC `set_bright` command (clamped to `1..=100`).
pub fn build_bright_command(req_id: u32, brightness: u8) -> String {
    let pct = brightness.clamp(1, 100);
    format!("{{\"id\":{req_id},\"method\":\"set_bright\",\"params\":[{pct},\"smooth\",120]}}\r\n")
}

fn decode_base64_str(input: &str) -> Option<String> {
    let s = input.trim();
    if s.len() < 4 || !s.len().is_multiple_of(4) {
        return None;
    }
    let val = |b: u8| -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    for (idx, chunk) in bytes.as_chunks::<4>().0.iter().enumerate() {
        let is_last = idx + 1 == bytes.len() / 4;
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        if chunk[2] == b'=' {
            if !is_last || chunk[3] != b'=' {
                return None;
            }
            out.push((a << 2) | (b >> 4));
        } else {
            let c = val(chunk[2])?;
            out.push((a << 2) | (b >> 4));
            if chunk[3] == b'=' {
                if !is_last {
                    return None;
                }
                out.push((b << 4) | (c >> 2));
            } else {
                let d = val(chunk[3])?;
                out.push((b << 4) | (c >> 2));
                out.push((c << 6) | d);
            }
        }
    }
    let decoded = String::from_utf8(out).ok()?;
    if decoded.is_empty() || decoded.chars().any(|c| c.is_control()) {
        return None;
    }
    Some(decoded)
}

fn parse_yeelight_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    // Yeelight devices encode `name` in base64; only decode if it yields clean printable UTF-8.
    if let Some(decoded) = decode_base64_str(trimmed) {
        return decoded.trim().to_string();
    }
    trimmed.to_string()
}

/// Parse an HTTP-like Yeelight SSDP response into a `YeelightDiscovery`.
pub fn parse_ssdp_response(raw: &str) -> Option<YeelightDiscovery> {
    let mut host = None;
    let mut port = DEFAULT_PORT;
    let mut model = String::new();
    let mut name = String::new();
    let mut device_id = String::new();

    for line in raw.lines() {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        match key.as_str() {
            "location" => {
                let rest = val
                    .strip_prefix("yeelight://")
                    .or_else(|| val.strip_prefix("YEELIGHT://"))?;
                let (h, p) = match rest.rsplit_once(':') {
                    Some((h, p_str)) => (h.trim(), p_str.trim().parse::<u16>().ok()?),
                    None => (rest.trim(), DEFAULT_PORT),
                };
                if h.is_empty() {
                    return None;
                }
                host = Some(h.to_string());
                port = if p == 0 { DEFAULT_PORT } else { p };
            }
            "id" => device_id = val.to_string(),
            "model" => model = val.to_string(),
            "name" => name = parse_yeelight_name(val),
            "support" => {
                // Valid Yeelight header; parsed silently so unknown/optional fields don't disrupt discovery.
            }
            _ => {}
        }
    }

    Some(YeelightDiscovery {
        host: host?,
        port,
        model,
        name,
        device_id,
    })
}

/// Send a Yeelight SSDP `M-SEARCH` to `239.255.255.250:1982` and collect responding bulbs.
pub fn discover(timeout: Duration) -> Vec<YeelightDiscovery> {
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else {
        return Vec::new();
    };
    let _ = sock.set_read_timeout(Some(Duration::from_millis(100)));

    let target = SocketAddr::from((Ipv4Addr::new(239, 255, 255, 250), SSDP_PORT));
    if sock.send_to(SSDP_SEARCH_REQUEST, target).is_err() {
        return Vec::new();
    }

    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    let mut buf = [0u8; 2048];
    let start = Instant::now();

    while start.elapsed() < timeout {
        if let Ok((n, _)) = sock.recv_from(&mut buf) {
            let text = String::from_utf8_lossy(&buf[..n]);
            if let Some(dev) = parse_ssdp_response(&text) {
                let dedupe_key = if dev.device_id.is_empty() {
                    format!("{}:{}", dev.host, dev.port)
                } else {
                    dev.device_id.clone()
                };
                if seen.insert(dedupe_key) {
                    out.push(dev);
                }
            }
        }
    }
    out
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

pub struct YeelightDevice {
    id: String,
    name: String,
    brand: String,
    kind: DeviceKind,
    host: String,
    port: u16,
    stream: Option<TcpStream>,
    req_id: u32,
    powered: Option<bool>,
    last_color: Option<Rgb>,
    last_bright: Option<u8>,
}

impl YeelightDevice {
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
            bail!("Yeelight host cannot be empty");
        }
        Ok(Self {
            id,
            name,
            brand,
            kind,
            host,
            port: if port == 0 { DEFAULT_PORT } else { port },
            stream: None,
            req_id: 1,
            powered: None,
            last_color: None,
            last_bright: None,
        })
    }

    fn next_id(&mut self) -> u32 {
        let id = self.req_id;
        self.req_id = self.req_id.wrapping_add(1).max(1);
        id
    }

    fn connect(&self) -> Result<TcpStream> {
        let addr_str = format!("{}:{}", self.host, self.port);
        let sock_addr: SocketAddr = addr_str.parse().or_else(|_| {
            addr_str
                .as_str()
                .to_socket_addrs()?
                .next()
                .ok_or_else(|| {
                    std::io::Error::new(std::io::ErrorKind::NotFound, "unresolved Yeelight host")
                })
        })?;
        let stream = TcpStream::connect_timeout(&sock_addr, IO_TIMEOUT)?;
        let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
        let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
        let _ = stream.set_nodelay(true);
        Ok(stream)
    }

    fn write_and_drain(stream: &mut TcpStream, cmd: &str) -> std::io::Result<()> {
        stream.write_all(cmd.as_bytes())?;
        // Non-blocking drain prevents TCP receive buffer exhaustion over long sessions.
        if stream.set_nonblocking(true).is_ok() {
            let mut scratch = [0u8; 512];
            for _ in 0..8 {
                match stream.read(&mut scratch) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
            }
            let _ = stream.set_nonblocking(false);
        }
        Ok(())
    }

    fn send_command(&mut self, cmd: &str) -> Result<()> {
        if let Some(stream) = self.stream.as_mut() {
            if Self::write_and_drain(stream, cmd).is_ok() {
                return Ok(());
            }
            self.stream = None;
        }
        let mut fresh = self.connect()?;
        if let Err(e) = Self::write_and_drain(&mut fresh, cmd) {
            return Err(e.into());
        }
        self.stream = Some(fresh);
        Ok(())
    }

    fn show(&mut self, c: Rgb) -> Result<()> {
        if c == Rgb::BLACK {
            if self.powered != Some(false) {
                let id = self.next_id();
                self.send_command(&build_power_command(id, false))?;
                self.powered = Some(false);
                self.last_color = Some(Rgb::BLACK);
                self.last_bright = None;
            }
            return Ok(());
        }
        if self.powered != Some(true) {
            let id = self.next_id();
            self.send_command(&build_power_command(id, true))?;
            self.powered = Some(true);
        }
        if self.last_color != Some(c) {
            let id = self.next_id();
            self.send_command(&build_rgb_command(id, c))?;
            self.last_color = Some(c);
        }
        let bright = rgb_to_brightness(c);
        if self.last_bright != Some(bright) {
            let id = self.next_id();
            self.send_command(&build_bright_command(id, bright))?;
            self.last_bright = Some(bright);
        }
        Ok(())
    }
}

impl RgbDevice for YeelightDevice {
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
            name: "Yeelight".into(),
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
    fn ssdp_response_parses_full_and_base64_name() {
        let resp = concat!(
            "HTTP/1.1 200 OK\r\n",
            "Cache-Control: max-age=3600\r\n",
            "Location: yeelight://192.168.1.42:55443\r\n",
            "id: 0x0000000007e3b12c\r\n",
            "model: color4\r\n",
            "support: get_prop set_power set_rgb set_bright\r\n",
            "name: TGl2aW5nIFJvb20=\r\n",
            "\r\n"
        );
        let d = parse_ssdp_response(resp).expect("valid Yeelight SSDP response");
        assert_eq!(d.host, "192.168.1.42");
        assert_eq!(d.port, 55443);
        assert_eq!(d.device_id, "0x0000000007e3b12c");
        assert_eq!(d.model, "color4");
        assert_eq!(d.name, "Living Room");
    }

    #[test]
    fn ssdp_response_parses_without_optional_headers_and_ascii_name() {
        let minimal = "HTTP/1.1 200 OK\r\nLocation: yeelight://10.0.0.15:55443\r\n\r\n";
        let d = parse_ssdp_response(minimal).expect("minimal Yeelight SSDP");
        assert_eq!(d.host, "10.0.0.15");
        assert_eq!(d.port, 55443);
        assert_eq!(d.model, "");
        assert_eq!(d.name, "");
        assert_eq!(d.device_id, "");

        let ascii = "Location: yeelight://10.0.0.16:55443\r\nname: Desk Strip\r\n";
        let d2 = parse_ssdp_response(ascii).unwrap();
        assert_eq!(d2.name, "Desk Strip");

        assert!(parse_ssdp_response("HTTP/1.1 200 OK\r\nLocation: http://10.0.0.1:80\r\n").is_none());
    }

    #[test]
    fn json_rpc_payloads_and_rgb_packing() {
        assert_eq!(pack_rgb(Rgb::new(0x12, 0x34, 0x56)), 0x0012_3456);
        assert_eq!(pack_rgb(Rgb::WHITE), 0x00FF_FFFF);
        assert_eq!(pack_rgb(Rgb::BLACK), 0);

        let rgb_cmd = build_rgb_command(7, Rgb::new(255, 0, 128));
        assert!(rgb_cmd.ends_with("\r\n"));
        let v: serde_json::Value = serde_json::from_str(rgb_cmd.trim()).unwrap();
        assert_eq!(v["id"], 7);
        assert_eq!(v["method"], "set_rgb");
        assert_eq!(v["params"][0], (255u32 << 16) | 128u32);
        assert_eq!(v["params"][1], "smooth");
        assert_eq!(v["params"][2], 120);

        let on_cmd = build_power_command(8, true);
        assert!(on_cmd.ends_with("\r\n"));
        let von: serde_json::Value = serde_json::from_str(on_cmd.trim()).unwrap();
        assert_eq!(von["method"], "set_power");
        assert_eq!(von["params"][0], "on");
        assert_eq!(von["params"][2], 150);

        let off_cmd = build_power_command(9, false);
        let voff: serde_json::Value = serde_json::from_str(off_cmd.trim()).unwrap();
        assert_eq!(voff["params"][0], "off");
    }

    #[test]
    fn brightness_mapping_is_clamped_1_to_100() {
        assert_eq!(rgb_to_brightness(Rgb::BLACK), 1);
        assert_eq!(rgb_to_brightness(Rgb::new(1, 0, 0)), 1);
        assert_eq!(rgb_to_brightness(Rgb::new(128, 0, 0)), 50);
        assert_eq!(rgb_to_brightness(Rgb::WHITE), 100);

        let low = build_bright_command(1, 0);
        let vlow: serde_json::Value = serde_json::from_str(low.trim()).unwrap();
        assert_eq!(vlow["params"][0], 1);

        let high = build_bright_command(2, 250);
        let vhigh: serde_json::Value = serde_json::from_str(high.trim()).unwrap();
        assert_eq!(vhigh["params"][0], 100);
    }
}
