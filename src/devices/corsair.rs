//! Native USB HID drivers for Corsair (VID 0x1B1C), SteelSeries (VID 0x1038),
//! and QMK/VIA Raw HID keyboards (Usage Page 0xFF60, Usage 0x61).

use super::{vendors, DeviceCapabilities, DeviceKind, Effect, RgbDevice, Speed, Transport, Zone};
use crate::color::Rgb;
use anyhow::{bail, Result};
use hidapi::{HidApi, HidDevice};
use std::collections::HashSet;

pub const VID_CORSAIR: u16 = 0x1B1C;
pub const VID_STEELSERIES: u16 = 0x1038;
const VID_ASUS: u16 = 0x0B05;
const VID_LOGITECH: u16 = 0x046D;
const VID_RAZER: u16 = 0x1532;

pub const CORSAIR_USAGE_BRAGI: u16 = 0xFF42;
pub const CORSAIR_USAGE_LEGACY: u16 = 0xFFC2;

pub const STEELSERIES_USAGE_PRISM: u16 = 0xFFC0;
pub const STEELSERIES_USAGE_VENDOR: u16 = 0xFF00;

pub const QMK_RAW_USAGE_PAGE: u16 = 0xFF60;
pub const QMK_RAW_USAGE: u16 = 0x0061;

pub const VIA_CMD_SET_VALUE: u8 = 0x07;
pub const VIA_CMD_GET_VALUE: u8 = 0x08;
pub const VIA_CHANNEL_RGBLIGHT: u8 = 0x02;
pub const VIA_CHANNEL_RGB_MATRIX: u8 = 0x03;

pub const VIA_VAL_BRIGHTNESS: u8 = 0x01;
pub const VIA_VAL_EFFECT: u8 = 0x02;
pub const VIA_VAL_EFFECT_SPEED: u8 = 0x03;
pub const VIA_VAL_COLOR: u8 = 0x04;

const VIA_PROBE_TIMEOUT_MS: i32 = 40;

// ============================================================================
// 1. Corsair (VID 0x1B1C) — Bragi (0xFF42) & Legacy HID (0xFFC2 / if 1)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CorsairProtocol {
    Bragi,
    Legacy,
}

/// Build a 65-byte Corsair Bragi operating mode packet (`0x08 0x01 0x03 0x00 <mode>`).
pub fn build_corsair_bragi_mode_packet(software_mode: bool) -> [u8; 65] {
    let mut pkt = [0u8; 65];
    pkt[0] = 0x00;
    pkt[1] = 0x08;
    pkt[2] = 0x01; // SET_PROPERTY
    pkt[3] = 0x03; // PROPERTY_MODE
    pkt[4] = 0x00;
    pkt[5] = if software_mode { 0x02 } else { 0x01 };
    pkt
}

/// Build a 65-byte Corsair Bragi direct RGB write packet (`0x08 0x06 0x00 <len_lo> <len_hi> ...`).
pub fn build_corsair_bragi_rgb_packet(colors: &[Rgb]) -> [u8; 65] {
    let mut pkt = [0u8; 65];
    let count = colors.len().min(18);
    let byte_len = (count * 3) as u16;
    let [len_lo, len_hi] = byte_len.to_le_bytes();
    pkt[0] = 0x00;
    pkt[1] = 0x08;
    pkt[2] = 0x06; // WRITE_ENDPOINT
    pkt[3] = 0x00; // handle 0 (lighting)
    pkt[4] = len_lo;
    pkt[5] = len_hi;
    for (i, c) in colors[..count].iter().enumerate() {
        let base = 8 + i * 3;
        pkt[base] = c.r;
        pkt[base + 1] = c.g;
        pkt[base + 2] = c.b;
    }
    pkt
}

/// Build a 65-byte Corsair legacy HID direct zone RGB packet (`0x07 0x22 <count> 0x00 [zone r g b]...`).
pub fn build_corsair_legacy_rgb_packet(colors: &[Rgb]) -> [u8; 65] {
    let mut pkt = [0u8; 65];
    let count = colors.len().min(15);
    pkt[0] = 0x00;
    pkt[1] = 0x07;
    pkt[2] = 0x22;
    pkt[3] = count as u8;
    pkt[4] = 0x00;
    for (i, c) in colors[..count].iter().enumerate() {
        let base = 5 + i * 4;
        pkt[base] = (i + 1) as u8;
        pkt[base + 1] = c.r;
        pkt[base + 2] = c.g;
        pkt[base + 3] = c.b;
    }
    pkt
}

pub struct CorsairDevice {
    dev: HidDevice,
    id: String,
    name: String,
    kind: DeviceKind,
    protocol: CorsairProtocol,
    led_count: usize,
    sw_mode_set: bool,
}

impl CorsairDevice {
    fn ensure_bragi_ready(&mut self) {
        if self.protocol != CorsairProtocol::Bragi || self.sw_mode_set {
            return;
        }
        let mode = build_corsair_bragi_mode_packet(true);
        let _ = self.dev.write(&mode);
        let mut open_ep = [0u8; 65];
        open_ep[1] = 0x08;
        open_ep[2] = 0x0D; // OPEN_ENDPOINT
        open_ep[3] = 0x00;
        open_ep[4] = 0x22; // LIGHTING_ENDPOINT
        let _ = self.dev.write(&open_ep);
        self.sw_mode_set = true;
    }
}

impl RgbDevice for CorsairDevice {
    fn id(&self) -> String {
        self.id.clone()
    }
    fn name(&self) -> String {
        self.name.clone()
    }
    fn brand(&self) -> String {
        "Corsair".into()
    }
    fn transport(&self) -> Transport {
        Transport::UsbHid
    }
    fn kind(&self) -> DeviceKind {
        self.kind
    }
    fn capabilities(&self) -> DeviceCapabilities {
        DeviceCapabilities {
            direct_rgb: true,
            hardware_effects: false,
            identify_blink: true,
            ..Default::default()
        }
    }
    fn zones(&self) -> Vec<Zone> {
        vec![Zone {
            name: "Lighting".into(),
            leds: self.led_count,
        }]
    }

    fn set_leds(&mut self, colors: &[Rgb]) -> Result<()> {
        if colors.is_empty() {
            return Ok(());
        }
        let pkt = match self.protocol {
            CorsairProtocol::Bragi => {
                self.ensure_bragi_ready();
                build_corsair_bragi_rgb_packet(colors)
            }
            CorsairProtocol::Legacy => build_corsair_legacy_rgb_packet(colors),
        };
        if self.dev.write(&pkt)? == 0 {
            bail!("Corsair HID write returned 0 bytes");
        }
        Ok(())
    }

    fn set_effect(&mut self, effect: Effect, speed: Speed) -> Result<()> {
        match effect {
            Effect::Off => self.set_leds(&vec![Rgb::BLACK; self.led_count]),
            Effect::Static(c) => self.set_leds(&vec![c; self.led_count]),
            other => {
                let frame = crate::engine::frame(other, speed, 0.0, &self.led_positions());
                self.set_leds(&frame)
            }
        }
    }
}

// ============================================================================
// 2. SteelSeries (VID 0x1038) — Rival / Aerox / Apex Prism HID
// ============================================================================

/// Build a 65-byte SteelSeries Prism static RGB packet (`cmd` = `0x21` or `0x22`).
pub fn build_steelseries_rgb_packet(cmd: u8, zone: u8, color: Rgb) -> [u8; 65] {
    let mut pkt = [0u8; 65];
    pkt[0] = 0x00;
    pkt[1] = cmd;
    pkt[2] = zone;
    pkt[3] = color.r;
    pkt[4] = color.g;
    pkt[5] = color.b;
    pkt
}

pub struct SteelSeriesDevice {
    dev: HidDevice,
    id: String,
    name: String,
    kind: DeviceKind,
    cmd: u8,
    led_count: usize,
}

impl SteelSeriesDevice {
    fn send_zone_color(&self, zone: u8, color: Rgb) -> Result<()> {
        let pkt = build_steelseries_rgb_packet(self.cmd, zone, color);
        if self.dev.send_feature_report(&pkt).is_err() {
            if self.dev.write(&pkt)? == 0 {
                bail!("SteelSeries HID write failed");
            }
        }
        Ok(())
    }
}

impl RgbDevice for SteelSeriesDevice {
    fn id(&self) -> String {
        self.id.clone()
    }
    fn name(&self) -> String {
        self.name.clone()
    }
    fn brand(&self) -> String {
        "SteelSeries".into()
    }
    fn transport(&self) -> Transport {
        Transport::UsbHid
    }
    fn kind(&self) -> DeviceKind {
        self.kind
    }
    fn capabilities(&self) -> DeviceCapabilities {
        DeviceCapabilities {
            direct_rgb: true,
            hardware_effects: false,
            identify_blink: true,
            ..Default::default()
        }
    }
    fn zones(&self) -> Vec<Zone> {
        vec![Zone {
            name: "Prism".into(),
            leds: self.led_count,
        }]
    }

    fn set_leds(&mut self, colors: &[Rgb]) -> Result<()> {
        if colors.is_empty() {
            return Ok(());
        }
        if colors.iter().all(|c| *c == colors[0]) || self.led_count == 1 {
            return self.send_zone_color(0xFF, colors[0]);
        }
        for (idx, c) in colors.iter().take(self.led_count).enumerate() {
            self.send_zone_color(idx as u8, *c)?;
        }
        Ok(())
    }

    fn set_effect(&mut self, effect: Effect, speed: Speed) -> Result<()> {
        match effect {
            Effect::Off => self.set_leds(&vec![Rgb::BLACK; self.led_count]),
            Effect::Static(c) => self.set_leds(&vec![c; self.led_count]),
            other => {
                let frame = crate::engine::frame(other, speed, 0.0, &self.led_positions());
                self.set_leds(&frame)
            }
        }
    }
}

// ============================================================================
// 3. QMK / VIA Raw HID (`0xFF60:0x0061`)
// ============================================================================

/// Convert 8-bit `Rgb` to QMK 8-bit HSV `(hue 0..=255, sat 0..=255, val 0..=255)`.
pub fn rgb_to_qmk_hsv(c: Rgb) -> (u8, u8, u8) {
    let max = c.r.max(c.g).max(c.b);
    let min = c.r.min(c.g).min(c.b);
    let delta = max - min;
    if max == 0 {
        return (0, 0, 0);
    }
    if delta == 0 {
        return (0, 0, max);
    }
    let sat = ((u32::from(delta) * 255 + u32::from(max) / 2) / u32::from(max)).min(255) as u8;
    let d = f32::from(delta);
    let h6 = if max == c.r {
        ((f32::from(c.g) - f32::from(c.b)) / d).rem_euclid(6.0)
    } else if max == c.g {
        (f32::from(c.b) - f32::from(c.r)) / d + 2.0
    } else {
        (f32::from(c.r) - f32::from(c.g)) / d + 4.0
    };
    let hue = ((h6 / 6.0) * 255.0).round().clamp(0.0, 255.0) as u8;
    (hue, sat, max)
}

/// Build a 33-byte VIA `ID_CUSTOM_GET_VALUE` (`0x08`) Raw HID packet (leading report ID `0x00`).
pub fn build_via_get_value_packet(channel: u8, value_id: u8) -> [u8; 33] {
    let mut pkt = [0u8; 33];
    pkt[0] = 0x00;
    pkt[1] = VIA_CMD_GET_VALUE;
    pkt[2] = channel;
    pkt[3] = value_id;
    pkt
}

/// Build a 33-byte VIA `ID_CUSTOM_SET_VALUE` (`0x07`) Raw HID packet (leading report ID `0x00`).
pub fn build_via_set_value_packet(channel: u8, value_id: u8, data: &[u8]) -> [u8; 33] {
    let mut pkt = [0u8; 33];
    pkt[0] = 0x00;
    pkt[1] = VIA_CMD_SET_VALUE;
    pkt[2] = channel;
    pkt[3] = value_id;
    let n = data.len().min(29);
    pkt[4..4 + n].copy_from_slice(&data[..n]);
    pkt
}

/// Validate a VIA `ID_CUSTOM_GET_VALUE` reply and return its payload slice after `[cmd, channel, value_id]`.
pub fn parse_via_get_value_reply(
    reply: &[u8],
    expected_channel: u8,
    expected_value_id: u8,
) -> Option<&[u8]> {
    if reply.len() < 4 {
        return None;
    }
    if reply[0] == VIA_CMD_GET_VALUE
        && reply[1] == expected_channel
        && reply[2] == expected_value_id
    {
        return Some(&reply[3..]);
    }
    None
}

fn probe_via_channel(dev: &HidDevice, channel: u8) -> bool {
    let mut drain = [0u8; 32];
    for _ in 0..4 {
        match dev.read_timeout(&mut drain, 0) {
            Ok(n) if n > 0 => continue,
            _ => break,
        }
    }
    let pkt = build_via_get_value_packet(channel, VIA_VAL_BRIGHTNESS);
    if dev.write(&pkt).is_err() {
        return false;
    }
    let mut reply = [0u8; 32];
    match dev.read_timeout(&mut reply, VIA_PROBE_TIMEOUT_MS) {
        Ok(n) if n >= 4 => parse_via_get_value_reply(&reply[..n], channel, VIA_VAL_BRIGHTNESS).is_some(),
        _ => false,
    }
}

pub struct ViaKeyboardDevice {
    dev: HidDevice,
    id: String,
    name: String,
    brand: String,
    kind: DeviceKind,
    channel: u8,
}

impl ViaKeyboardDevice {
    fn set_via_value(&self, value_id: u8, data: &[u8]) -> Result<()> {
        let pkt = build_via_set_value_packet(self.channel, value_id, data);
        if self.dev.write(&pkt)? == 0 {
            bail!("QMK/VIA Raw HID write returned 0 bytes");
        }
        let mut ack = [0u8; 32];
        let _ = self.dev.read_timeout(&mut ack, 15);
        Ok(())
    }

    fn apply_static_color(&self, c: Rgb) -> Result<()> {
        let (h, s, v) = rgb_to_qmk_hsv(c);
        self.set_via_value(VIA_VAL_EFFECT, &[0x01])?;
        self.set_via_value(VIA_VAL_BRIGHTNESS, &[v])?;
        self.set_via_value(VIA_VAL_COLOR, &[h, s])
    }
}

impl RgbDevice for ViaKeyboardDevice {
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
        Transport::UsbHid
    }
    fn kind(&self) -> DeviceKind {
        self.kind
    }
    fn capabilities(&self) -> DeviceCapabilities {
        DeviceCapabilities {
            direct_rgb: true,
            hardware_effects: true,
            identify_blink: true,
            ..Default::default()
        }
    }
    fn zones(&self) -> Vec<Zone> {
        vec![Zone {
            name: "Backlight".into(),
            leds: 1,
        }]
    }

    fn set_leds(&mut self, colors: &[Rgb]) -> Result<()> {
        let Some(&c) = colors.first() else {
            return Ok(());
        };
        if c == Rgb::BLACK {
            return self.set_via_value(VIA_VAL_BRIGHTNESS, &[0]);
        }
        self.apply_static_color(c)
    }

    fn set_effect(&mut self, effect: Effect, speed: Speed) -> Result<()> {
        let qmk_speed = [40u8, 96, 148, 200, 255][speed.min(4) as usize];
        match effect {
            Effect::Off => self.set_via_value(VIA_VAL_EFFECT, &[0x00]),
            Effect::Static(c) => self.apply_static_color(c),
            Effect::Breathing(c) => {
                let (h, s, v) = rgb_to_qmk_hsv(c);
                let mode = if self.channel == VIA_CHANNEL_RGB_MATRIX { 0x05 } else { 0x02 };
                self.set_via_value(VIA_VAL_EFFECT, &[mode])?;
                self.set_via_value(VIA_VAL_EFFECT_SPEED, &[qmk_speed])?;
                self.set_via_value(VIA_VAL_BRIGHTNESS, &[v])?;
                self.set_via_value(VIA_VAL_COLOR, &[h, s])
            }
            Effect::Spectrum => {
                let mode = if self.channel == VIA_CHANNEL_RGB_MATRIX { 0x0D } else { 0x06 };
                self.set_via_value(VIA_VAL_EFFECT, &[mode])?;
                self.set_via_value(VIA_VAL_EFFECT_SPEED, &[qmk_speed])?;
                self.set_via_value(VIA_VAL_BRIGHTNESS, &[255])
            }
            Effect::Wave => {
                let mode = if self.channel == VIA_CHANNEL_RGB_MATRIX { 0x0E } else { 0x09 };
                self.set_via_value(VIA_VAL_EFFECT, &[mode])?;
                self.set_via_value(VIA_VAL_EFFECT_SPEED, &[qmk_speed])?;
                self.set_via_value(VIA_VAL_BRIGHTNESS, &[255])
            }
            other => self.apply_static_color(other.still_color()),
        }
    }
}

// ============================================================================
// Unified Detection Entrypoint
// ============================================================================

/// Detect Corsair, SteelSeries, and QMK/VIA USB HID peripherals.
/// Avoids duplicating ASUS, Logitech, Razer, or LampArray-handled interfaces.
pub fn detect_all(api: &HidApi) -> Vec<Box<dyn RgbDevice>> {
    let mut out: Vec<Box<dyn RgbDevice>> = Vec::new();
    let mut seen: HashSet<(u16, u16, String)> = HashSet::new();

    detect_corsair(api, &mut seen, &mut out);
    detect_steelseries(api, &mut seen, &mut out);
    detect_qmk_via(api, &mut seen, &mut out);

    out
}

fn detect_corsair(
    api: &HidApi,
    seen: &mut HashSet<(u16, u16, String)>,
    out: &mut Vec<Box<dyn RgbDevice>>,
) {
    let mut candidates: Vec<_> = api
        .device_list()
        .filter(|info| {
            info.vendor_id() == VID_CORSAIR
                && info.usage_page() != super::lamparray::USAGE_PAGE_LIGHTING
                && (matches!(info.usage_page(), CORSAIR_USAGE_BRAGI | CORSAIR_USAGE_LEGACY)
                    || info.interface_number() == 1)
        })
        .collect();
    // Prefer Bragi (0xFF42), then legacy vendor page (0xFFC2), then interface 1.
    candidates.sort_by_key(|info| match info.usage_page() {
        CORSAIR_USAGE_BRAGI => 0u8,
        CORSAIR_USAGE_LEGACY => 1,
        _ => 2,
    });

    for info in candidates {
        let pid = info.product_id();
        let serial = info.serial_number().unwrap_or("").trim().to_string();
        let key = (VID_CORSAIR, pid, serial.clone());
        if seen.contains(&key) {
            continue;
        }
        let Ok(dev) = info.open_device(api) else {
            continue;
        };
        let name = info
            .product_string()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Corsair Device {:04X}", pid));
        let kind = vendors::infer_kind(&name, info.usage_page(), info.usage());
        let protocol = if info.usage_page() == CORSAIR_USAGE_BRAGI {
            CorsairProtocol::Bragi
        } else {
            CorsairProtocol::Legacy
        };
        let id = if serial.is_empty() {
            format!("corsair:{pid:04x}")
        } else {
            format!("corsair:{pid:04x}:{}", serial.to_lowercase())
        };

        seen.insert(key);
        out.push(Box::new(CorsairDevice {
            dev,
            id,
            name,
            kind,
            protocol,
            led_count: 1,
            sw_mode_set: false,
        }));
    }
}

fn detect_steelseries(
    api: &HidApi,
    seen: &mut HashSet<(u16, u16, String)>,
    out: &mut Vec<Box<dyn RgbDevice>>,
) {
    let mut candidates: Vec<_> = api
        .device_list()
        .filter(|info| {
            info.vendor_id() == VID_STEELSERIES
                && info.usage_page() != super::lamparray::USAGE_PAGE_LIGHTING
                && matches!(
                    info.usage_page(),
                    STEELSERIES_USAGE_PRISM | STEELSERIES_USAGE_VENDOR
                )
        })
        .collect();
    candidates.sort_by_key(|info| info.usage_page() != STEELSERIES_USAGE_PRISM);

    for info in candidates {
        let pid = info.product_id();
        let serial = info.serial_number().unwrap_or("").trim().to_string();
        let key = (VID_STEELSERIES, pid, serial.clone());
        if seen.contains(&key) {
            continue;
        }
        let Ok(dev) = info.open_device(api) else {
            continue;
        };
        let name = info
            .product_string()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("SteelSeries Device {:04X}", pid));
        let kind = vendors::infer_kind(&name, info.usage_page(), info.usage());
        let cmd = if kind == DeviceKind::Keyboard { 0x22 } else { 0x21 };
        let id = if serial.is_empty() {
            format!("steelseries:{pid:04x}")
        } else {
            format!("steelseries:{pid:04x}:{}", serial.to_lowercase())
        };

        seen.insert(key);
        out.push(Box::new(SteelSeriesDevice {
            dev,
            id,
            name,
            kind,
            cmd,
            led_count: 1,
        }));
    }
}

fn detect_qmk_via(
    api: &HidApi,
    seen: &mut HashSet<(u16, u16, String)>,
    out: &mut Vec<Box<dyn RgbDevice>>,
) {
    for info in api.device_list() {
        if info.usage_page() != QMK_RAW_USAGE_PAGE || info.usage() != QMK_RAW_USAGE {
            continue;
        }
        let vid = info.vendor_id();
        // Skip vendors already handled by dedicated drivers.
        if matches!(
            vid,
            VID_ASUS | VID_CORSAIR | VID_STEELSERIES | VID_LOGITECH | VID_RAZER
        ) {
            continue;
        }
        let pid = info.product_id();
        let serial = info.serial_number().unwrap_or("").trim().to_string();
        let key = (vid, pid, serial.clone());
        if seen.contains(&key) {
            continue;
        }
        let Ok(dev) = info.open_device(api) else {
            continue;
        };
        let channel = if probe_via_channel(&dev, VIA_CHANNEL_RGB_MATRIX) {
            VIA_CHANNEL_RGB_MATRIX
        } else if probe_via_channel(&dev, VIA_CHANNEL_RGBLIGHT) {
            VIA_CHANNEL_RGBLIGHT
        } else {
            continue;
        };

        let name = info
            .product_string()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("QMK/VIA Keyboard {:04X}:{:04X}", vid, pid));
        let brand = vendors::resolve_brand(vid, info.manufacturer_string(), Some(&name));
        let inferred = vendors::infer_kind(&name, info.usage_page(), info.usage());
        let kind = if inferred == DeviceKind::Accessory {
            DeviceKind::Keyboard
        } else {
            inferred
        };
        let id = if serial.is_empty() {
            format!("via:{vid:04x}:{pid:04x}")
        } else {
            format!("via:{vid:04x}:{pid:04x}:{}", serial.to_lowercase())
        };

        seen.insert(key);
        out.push(Box::new(ViaKeyboardDevice {
            dev,
            id,
            name,
            brand,
            kind,
            channel,
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_to_qmk_hsv_primary_and_edge_colors() {
        assert_eq!(rgb_to_qmk_hsv(Rgb::new(255, 0, 0)), (0, 255, 255)); // Red
        assert_eq!(rgb_to_qmk_hsv(Rgb::new(0, 255, 0)), (85, 255, 255)); // Green
        assert_eq!(rgb_to_qmk_hsv(Rgb::new(0, 0, 255)), (170, 255, 255)); // Blue
        assert_eq!(rgb_to_qmk_hsv(Rgb::new(255, 255, 255)), (0, 0, 255)); // White
        assert_eq!(rgb_to_qmk_hsv(Rgb::new(0, 0, 0)), (0, 0, 0)); // Black
        assert_eq!(rgb_to_qmk_hsv(Rgb::new(0, 255, 255)), (128, 255, 255)); // Cyan
        assert_eq!(rgb_to_qmk_hsv(Rgb::new(255, 0, 255)), (213, 255, 255)); // Magenta
    }

    #[test]
    fn via_lighting_command_framing_and_reply_parsing() {
        let get_pkt = build_via_get_value_packet(VIA_CHANNEL_RGB_MATRIX, VIA_VAL_BRIGHTNESS);
        assert_eq!(get_pkt.len(), 33);
        assert_eq!(&get_pkt[..4], &[0x00, VIA_CMD_GET_VALUE, 0x03, 0x01]);

        let set_color = build_via_set_value_packet(VIA_CHANNEL_RGB_MATRIX, VIA_VAL_COLOR, &[85, 255]);
        assert_eq!(set_color.len(), 33);
        assert_eq!(&set_color[..6], &[0x00, VIA_CMD_SET_VALUE, 0x03, 0x04, 85, 255]);

        let reply = [VIA_CMD_GET_VALUE, VIA_CHANNEL_RGB_MATRIX, VIA_VAL_BRIGHTNESS, 200, 0];
        assert_eq!(
            parse_via_get_value_reply(&reply, VIA_CHANNEL_RGB_MATRIX, VIA_VAL_BRIGHTNESS),
            Some(&[200u8, 0][..])
        );
        assert_eq!(
            parse_via_get_value_reply(&reply, VIA_CHANNEL_RGBLIGHT, VIA_VAL_BRIGHTNESS),
            None
        );
    }

    #[test]
    fn corsair_packet_framing() {
        let mode = build_corsair_bragi_mode_packet(true);
        assert_eq!(mode.len(), 65);
        assert_eq!(&mode[..6], &[0x00, 0x08, 0x01, 0x03, 0x00, 0x02]);

        let bragi = build_corsair_bragi_rgb_packet(&[Rgb::new(10, 20, 30), Rgb::new(40, 50, 60)]);
        assert_eq!(bragi.len(), 65);
        assert_eq!(&bragi[..8], &[0x00, 0x08, 0x06, 0x00, 6, 0, 0, 0]);
        assert_eq!(&bragi[8..14], &[10, 20, 30, 40, 50, 60]);

        let legacy = build_corsair_legacy_rgb_packet(&[Rgb::new(1, 2, 3), Rgb::new(4, 5, 6)]);
        assert_eq!(legacy.len(), 65);
        assert_eq!(&legacy[..13], &[0x00, 0x07, 0x22, 2, 0x00, 1, 1, 2, 3, 2, 4, 5, 6]);
    }

    #[test]
    fn steelseries_packet_framing() {
        let pkt21 = build_steelseries_rgb_packet(0x21, 0xFF, Rgb::new(12, 34, 56));
        assert_eq!(pkt21.len(), 65);
        assert_eq!(&pkt21[..6], &[0x00, 0x21, 0xFF, 12, 34, 56]);

        let pkt22 = build_steelseries_rgb_packet(0x22, 0x01, Rgb::new(255, 128, 0));
        assert_eq!(pkt22.len(), 65);
        assert_eq!(&pkt22[..6], &[0x00, 0x22, 0x01, 255, 128, 0]);
    }
}
