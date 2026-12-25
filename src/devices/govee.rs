//! Native Govee LAN API discovery and UDP control driver (ports 4001/4002/4003).
//! Works with any Govee light strip, lamp, or light bar with LAN Control enabled in the Govee app.

use super::{ColourOrder, DeviceCapabilities, DeviceKind, Effect, RgbDevice, Speed, Transport, Zone};
use crate::color::Rgb;
use anyhow::Result;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

pub const DEFAULT_CMD_PORT: u16 = 4003;

#[derive(Clone, Debug)]
pub struct DiscoveredGovee {
    pub ip: String,
    #[allow(dead_code)]
    pub device_id: String,
    pub sku: String,
}

pub fn build_turn_json(on: bool) -> String {
    format!(
        r#"{{"msg":{{"cmd":"turn","data":{{"value":{}}}}}}}"#,
        if on { 1 } else { 0 }
    )
}

pub fn build_color_json(c: Rgb, order: ColourOrder) -> String {
    let [r, g, b] = order.bytes(c);
    format!(
        r#"{{"msg":{{"cmd":"colorwc","data":{{"color":{{"r":{r},"g":{g},"b":{b}}},"colorTemInKelvin":0}}}}}}"#
    )
}

/// Broadcast a Govee LAN scan request to 239.255.255.250:4001 and collect responses on port 4002.
pub fn discover(timeout: Duration) -> Vec<DiscoveredGovee> {
    let Ok(recv_sock) = UdpSocket::bind("0.0.0.0:4002") else {
        return Vec::new();
    };
    let _ = recv_sock.set_read_timeout(Some(Duration::from_millis(120)));

    let Ok(send_sock) = UdpSocket::bind("0.0.0.0:0") else {
        return Vec::new();
    };
    let scan_msg = br#"{"msg":{"cmd":"scan","data":{"account_topic":"reserve"}}}"#;
    let target = SocketAddr::from((Ipv4Addr::new(239, 255, 255, 250), 4001));
    let _ = send_sock.send_to(scan_msg, target);

    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    let mut buf = [0u8; 2048];
    let start = Instant::now();
    while start.elapsed() < timeout {
        if let Ok((n, src)) = recv_sock.recv_from(&mut buf) {
            if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&buf[..n]) {
                let data = v.get("msg").and_then(|m| m.get("data"));
                let ip = data
                    .and_then(|d| d.get("ip"))
                    .and_then(|x| x.as_str())
                    .map(String::from)
                    .unwrap_or_else(|| src.ip().to_string());
                if seen.insert(ip.clone()) {
                    let device_id = data
                        .and_then(|d| d.get("device"))
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string();
                    let sku = data
                        .and_then(|d| d.get("sku"))
                        .and_then(|x| x.as_str())
                        .unwrap_or("Govee LAN")
                        .to_string();
                    out.push(DiscoveredGovee { ip, device_id, sku });
                }
            }
        }
    }
    out
}

pub struct GoveeLanDevice {
    id: String,
    name: String,
    brand: String,
    kind: DeviceKind,
    host: String,
    port: u16,
    order: ColourOrder,
    sock: Option<UdpSocket>,
    powered: Option<bool>,
    last_color: Option<Rgb>,
}

impl GoveeLanDevice {
    pub fn new(
        id: String,
        name: String,
        brand: String,
        kind: DeviceKind,
        host: String,
        port: u16,
        order: ColourOrder,
    ) -> Self {
        Self {
            id,
            name,
            brand,
            kind,
            host,
            port: if port == 0 { DEFAULT_CMD_PORT } else { port },
            order,
            sock: UdpSocket::bind("0.0.0.0:0").ok(),
            powered: None,
            last_color: None,
        }
    }

    fn send_json(&mut self, msg: &str) -> Result<()> {
        if self.sock.is_none() {
            self.sock = Some(UdpSocket::bind("0.0.0.0:0")?);
        }
        let target = format!("{}:{}", self.host, self.port);
        self.sock.as_ref().unwrap().send_to(msg.as_bytes(), &target)?;
        Ok(())
    }

    fn show(&mut self, c: Rgb) -> Result<()> {
        if c == Rgb::BLACK {
            if self.powered != Some(false) {
                self.send_json(&build_turn_json(false))?;
                self.powered = Some(false);
                self.last_color = Some(Rgb::BLACK);
            }
            return Ok(());
        }
        if self.powered != Some(true) {
            self.send_json(&build_turn_json(true))?;
            self.powered = Some(true);
        }
        if self.last_color != Some(c) {
            self.send_json(&build_color_json(c, self.order))?;
            self.last_color = Some(c);
        }
        Ok(())
    }
}

impl RgbDevice for GoveeLanDevice {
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
            name: "Govee Light".into(),
            leds: 1,
        }]
    }
    fn supports_colour_order(&self) -> bool {
        true
    }
    fn set_colour_order(&mut self, order: ColourOrder) {
        if order != self.order {
            self.order = order;
            self.last_color = None;
        }
    }
    fn set_leds(&mut self, colors: &[Rgb]) -> Result<()> {
        self.show(colors.first().copied().unwrap_or(Rgb::BLACK))
    }
    fn set_effect(&mut self, effect: Effect, speed: Speed) -> Result<()> {
        match effect {
            Effect::Off => self.show(Rgb::BLACK),
            other => {
                let c = crate::engine::frame(other, speed, 0.0, &[0.0])[0];
                self.show(c)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn govee_payloads_match_lan_schema() {
        assert!(build_turn_json(true).contains(r#""value":1"#));
        assert!(build_turn_json(false).contains(r#""value":0"#));
        let col = build_color_json(Rgb::new(12, 34, 56), ColourOrder::Rgb);
        assert!(col.contains(r#""r":12,"g":34,"b":56"#));
    }
}
