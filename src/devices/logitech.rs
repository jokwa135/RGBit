//! Native Logitech G HID++ 2.0 USB HID driver (VID 0x046D).
//!
//! Supports wired Logitech G peripherals (`dev_idx = 0xFF`) and wireless
//! Lightspeed/Unifying receivers (probing device indices `0x01..=0x06` with
//! short 40 ms timeouts). Discovers `0x8070` (ColorLEDs) or `0x8071`
//! (RGBEffects) for zone RGB control, plus `0x1000` (BatteryStatus) or
//! `0x1004` (UnifiedBattery) for battery status via `peripheral()`.

use super::{
    peripheral, vendors, DeviceCapabilities, DeviceKind, Effect, RgbDevice, Speed, Transport, Zone,
};
use crate::color::Rgb;
use anyhow::{bail, Result};
use hidapi::{HidApi, HidDevice};
use std::collections::HashSet;

pub const VID: u16 = 0x046D;

pub const USAGE_PAGE_HIDPP: u16 = 0xFF00;
pub const USAGE_PAGE_HIDPP_ALT: u16 = 0xFF43;

pub const REPORT_ID_SHORT: u8 = 0x10;
pub const REPORT_ID_LONG: u8 = 0x11;

pub const DEV_IDX_WIRED: u8 = 0xFF;
pub const SW_ID: u8 = 0x0A;

#[allow(dead_code)]
pub const FEAT_ROOT: u16 = 0x0000;
pub const FEAT_DEVICE_TYPE_NAME: u16 = 0x0005;
pub const FEAT_BATTERY_STATUS: u16 = 0x1000;
pub const FEAT_UNIFIED_BATTERY: u16 = 0x1004;
pub const FEAT_COLOR_LEDS: u16 = 0x8070;
pub const FEAT_RGB_EFFECTS: u16 = 0x8071;

const PROBE_TIMEOUT_MS: i32 = 40;
const ERROR_HIDPP20: u8 = 0xFF;
const ERROR_HIDPP10: u8 = 0x8F;

/// Known Logitech Lightspeed / Unifying / Bolt receiver PIDs.
const RECEIVER_PIDS: &[u16] = &[
    0xC52B, // Unifying
    0xC534, // Nano
    0xC537, // G602
    0xC539, // Lightspeed (G Pro / G903 / G703)
    0xC53A, // Lightspeed PowerPlay
    0xC53D, // Lightspeed G603 / G613
    0xC53F, // Lightspeed (G Pro X Superlight / G502 Lightspeed)
    0xC541, // Lightspeed G915 / G915 TKL
    0xC545, // Lightspeed G303 Shroud
    0xC547, // Lightspeed G502 X / Pro X Superlight 2
    0xC548, // Bolt
    0xC54D, // Lightspeed 2:1
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RgbFeature {
    /// Feature `0x8070` (ColorLEDs).
    ColorLeds(u8),
    /// Feature `0x8071` (RGBEffects).
    RgbEffects(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatteryFeature {
    /// Feature `0x1000` (BatteryStatus).
    BatteryStatus(u8),
    /// Feature `0x1004` (UnifiedBattery).
    UnifiedBattery(u8),
}

/// Build a 7-byte HID++ 2.0 short report (`report_id = 0x10`).
pub fn build_short_report(dev_idx: u8, feat_idx: u8, func_sw: u8, params: [u8; 3]) -> [u8; 7] {
    [
        REPORT_ID_SHORT,
        dev_idx,
        feat_idx,
        func_sw,
        params[0],
        params[1],
        params[2],
    ]
}

/// Build a 20-byte HID++ 2.0 long report (`report_id = 0x11`).
pub fn build_long_report(dev_idx: u8, feat_idx: u8, func_sw: u8, params: [u8; 16]) -> [u8; 20] {
    let mut pkt = [0u8; 20];
    pkt[0] = REPORT_ID_LONG;
    pkt[1] = dev_idx;
    pkt[2] = feat_idx;
    pkt[3] = func_sw;
    pkt[4..20].copy_from_slice(&params);
    pkt
}

/// Build a Root (`0x0000`) `GetFeature(feature_id)` short report.
pub fn build_get_feature_report(dev_idx: u8, feature_id: u16) -> [u8; 7] {
    let [hi, lo] = feature_id.to_be_bytes();
    build_short_report(dev_idx, 0x00, SW_ID, [hi, lo, 0x00])
}

/// Build a Root (`0x0000`) `Ping` short report (`func = 1`).
pub fn build_ping_report(dev_idx: u8, ping_byte: u8) -> [u8; 7] {
    build_short_report(dev_idx, 0x00, (0x01 << 4) | SW_ID, [0x00, 0x00, ping_byte])
}

/// Parse the feature index from a Root `GetFeature` HID++ reply.
/// Returns `None` if the reply is too short, is an error frame, or reports index `0` (unsupported).
pub fn parse_feature_lookup_reply(reply: &[u8]) -> Option<u8> {
    if reply.len() < 5 {
        return None;
    }
    if reply[0] != REPORT_ID_SHORT && reply[0] != REPORT_ID_LONG {
        return None;
    }
    if reply[2] == ERROR_HIDPP20 || reply[2] == ERROR_HIDPP10 {
        return None;
    }
    let idx = reply[4];
    (idx != 0).then_some(idx)
}

/// Map RGBit speed `0..=4` (slowest..fastest) to effect period in milliseconds.
fn effect_period_ms(speed: Speed) -> u16 {
    [6000, 4000, 2500, 1400, 700][speed.min(4) as usize]
}

/// Build a 20-byte HID++ 2.0 `0x8070` (`ColorLEDs`, func `0x03`) RGB effect packet.
pub fn build_color_leds_packet(
    dev_idx: u8,
    feat_idx: u8,
    zone: u8,
    effect: Effect,
    speed: Speed,
) -> [u8; 20] {
    let mut params = [0u8; 16];
    params[0] = zone;
    let [p_hi, p_lo] = effect_period_ms(speed).to_be_bytes();
    match effect {
        Effect::Off => {
            params[1] = 0x00;
        }
        Effect::Static(c) => {
            params[1] = 0x01;
            params[2] = c.r;
            params[3] = c.g;
            params[4] = c.b;
        }
        Effect::Spectrum | Effect::Wave => {
            params[1] = 0x02;
            params[7] = p_hi;
            params[8] = p_lo;
            params[9] = 100; // intensity 100%
        }
        Effect::Breathing(c) => {
            params[1] = 0x03;
            params[2] = c.r;
            params[3] = c.g;
            params[4] = c.b;
            params[5] = p_hi;
            params[6] = p_lo;
            params[8] = 100; // intensity 100%
        }
        other => {
            let c = other.still_color();
            params[1] = 0x01;
            params[2] = c.r;
            params[3] = c.g;
            params[4] = c.b;
        }
    }
    build_long_report(dev_idx, feat_idx, (0x03 << 4) | SW_ID, params)
}

/// Build a 20-byte HID++ 2.0 `0x8071` (`RGBEffects`, func `0x01`) cluster effect packet.
pub fn build_rgb_effects_packet(
    dev_idx: u8,
    feat_idx: u8,
    zone: u8,
    effect: Effect,
    speed: Speed,
) -> [u8; 20] {
    let mut params = [0u8; 16];
    params[0] = zone;
    let [p_hi, p_lo] = effect_period_ms(speed).to_be_bytes();
    match effect {
        Effect::Off => {
            params[1] = 0x00;
        }
        Effect::Static(c) => {
            params[1] = 0x01;
            params[2] = c.r;
            params[3] = c.g;
            params[4] = c.b;
        }
        Effect::Breathing(c) => {
            params[1] = 0x02;
            params[2] = c.r;
            params[3] = c.g;
            params[4] = c.b;
            params[5] = p_hi;
            params[6] = p_lo;
            params[8] = 100;
        }
        Effect::Spectrum => {
            params[1] = 0x03;
            params[7] = p_hi;
            params[8] = p_lo;
            params[9] = 100;
        }
        Effect::Wave => {
            params[1] = 0x04;
            params[5] = p_hi;
            params[6] = p_lo;
            params[9] = 100;
        }
        other => {
            let c = other.still_color();
            params[1] = 0x01;
            params[2] = c.r;
            params[3] = c.g;
            params[4] = c.b;
        }
    }
    build_long_report(dev_idx, feat_idx, (0x01 << 4) | SW_ID, params)
}

/// Decode a HID++ `0x1000` (`BatteryStatus`) reply into `(percent, is_charging)`.
pub fn decode_battery_status_1000(reply: &[u8]) -> Option<(u8, bool)> {
    if reply.len() < 7 || reply[2] == ERROR_HIDPP20 || reply[2] == ERROR_HIDPP10 {
        return None;
    }
    let level = reply[4];
    let status = reply[6];
    if level > 100 || status >= 5 {
        return None;
    }
    // 0 = discharging, 1 = recharging, 2 = almost full, 3 = full, 4 = slow recharge
    let charging = matches!(status, 1 | 2 | 4);
    Some((level, charging))
}

/// Decode a HID++ `0x1004` (`UnifiedBattery`) reply into `(percent, is_charging)`.
pub fn decode_unified_battery_1004(reply: &[u8]) -> Option<(u8, bool)> {
    if reply.len() < 7 || reply[2] == ERROR_HIDPP20 || reply[2] == ERROR_HIDPP10 {
        return None;
    }
    let soc = reply[4];
    let level_mask = reply[5];
    let status = reply[6];
    if status >= 4 {
        return None;
    }
    let percent = if soc > 0 && soc <= 100 {
        soc
    } else if level_mask & 0x08 != 0 {
        90
    } else if level_mask & 0x04 != 0 {
        50
    } else if level_mask & 0x02 != 0 {
        20
    } else if level_mask & 0x01 != 0 {
        5
    } else {
        return None;
    };
    // 0 = discharging, 1 = charging, 2 = slow charging, 3 = full
    let charging = matches!(status, 1 | 2);
    Some((percent, charging))
}

fn kind_from_hidpp_type(device_type: u8, fallback_name: &str) -> DeviceKind {
    match device_type {
        0 | 2 => DeviceKind::Keyboard,
        3 | 4 | 5 => DeviceKind::Mouse,
        8 => DeviceKind::Headset,
        _ => infer_logitech_kind(fallback_name),
    }
}

fn infer_logitech_kind(name: &str) -> DeviceKind {
    let inferred = vendors::infer_kind(name, 0, 0);
    if inferred != DeviceKind::Accessory {
        return inferred;
    }
    let u = name.to_ascii_uppercase();
    if u.contains("G915")
        || u.contains("G815")
        || u.contains("G512")
        || u.contains("G513")
        || u.contains("G413")
        || u.contains("G213")
        || u.contains("PRO X") && u.contains("KEY")
    {
        return DeviceKind::Keyboard;
    }
    if u.contains("G733") || u.contains("G935") || u.contains("G635") || u.contains("G535") {
        return DeviceKind::Headset;
    }
    if u.contains("G102")
        || u.contains("G203")
        || u.contains("G304")
        || u.contains("G305")
        || u.contains("G403")
        || u.contains("G502")
        || u.contains("G603")
        || u.contains("G703")
        || u.contains("G903")
        || u.contains("PRO ")
        || u.contains("LIGHTS")
    {
        return DeviceKind::Mouse;
    }
    DeviceKind::Mouse
}

fn exchange_report(
    dev: &HidDevice,
    request: &[u8],
    dev_idx: u8,
    feat_idx: u8,
    func_sw: u8,
) -> Option<[u8; 20]> {
    let mut drain = [0u8; 20];
    for _ in 0..8 {
        match dev.read_timeout(&mut drain, 0) {
            Ok(n) if n > 0 => continue,
            _ => break,
        }
    }
    if dev.write(request).is_err() {
        return None;
    }
    let mut buf = [0u8; 20];
    for _ in 0..3 {
        let n = dev.read_timeout(&mut buf, PROBE_TIMEOUT_MS).ok()?;
        if n < 5 {
            continue;
        }
        if buf[0] != REPORT_ID_SHORT && buf[0] != REPORT_ID_LONG {
            continue;
        }
        if buf[1] != dev_idx {
            continue;
        }
        if buf[2] == ERROR_HIDPP20 && buf[3] == feat_idx && buf[4] == func_sw {
            return Some(buf);
        }
        if buf[2] == ERROR_HIDPP10 {
            return Some(buf);
        }
        if buf[2] == feat_idx && buf[3] == func_sw {
            return Some(buf);
        }
    }
    None
}

fn query_feature_idx(dev: &HidDevice, dev_idx: u8, feature_id: u16) -> Option<u8> {
    let req_long = build_long_report(
        dev_idx,
        0x00,
        SW_ID,
        {
            let [hi, lo] = feature_id.to_be_bytes();
            let mut p = [0u8; 16];
            p[0] = hi;
            p[1] = lo;
            p
        },
    );
    if let Some(reply) = exchange_report(dev, &req_long, dev_idx, 0x00, SW_ID) {
        return parse_feature_lookup_reply(&reply);
    }
    let req_short = build_get_feature_report(dev_idx, feature_id);
    let reply = exchange_report(dev, &req_short, dev_idx, 0x00, SW_ID)?;
    parse_feature_lookup_reply(&reply)
}

fn ping_hidpp20(dev: &HidDevice, dev_idx: u8) -> bool {
    let func_sw = (0x01 << 4) | SW_ID;
    let ping_val = 0x5A;
    let mut params = [0u8; 16];
    params[2] = ping_val;
    let req_long = build_long_report(dev_idx, 0x00, func_sw, params);
    let reply = exchange_report(dev, &req_long, dev_idx, 0x00, func_sw).or_else(|| {
        let req_short = build_ping_report(dev_idx, ping_val);
        exchange_report(dev, &req_short, dev_idx, 0x00, func_sw)
    });
    match reply {
        Some(r) if r[2] == 0x00 && r[4] >= 2 && r[6] == ping_val => true,
        _ => false,
    }
}

fn query_device_name_and_type(dev: &HidDevice, dev_idx: u8) -> (Option<String>, Option<u8>) {
    let Some(feat) = query_feature_idx(dev, dev_idx, FEAT_DEVICE_TYPE_NAME) else {
        return (None, None);
    };
    let mut name_out = None;
    let count_req = build_long_report(dev_idx, feat, SW_ID, [0u8; 16]);
    if let Some(r) = exchange_report(dev, &count_req, dev_idx, feat, SW_ID) {
        let len = (r[4] as usize).min(48);
        if len > 0 {
            let mut bytes = Vec::with_capacity(len);
            let mut offset = 0usize;
            while offset < len {
                let mut p = [0u8; 16];
                p[0] = offset as u8;
                let func_sw = (0x01 << 4) | SW_ID;
                let req = build_long_report(dev_idx, feat, func_sw, p);
                let Some(chunk) = exchange_report(dev, &req, dev_idx, feat, func_sw) else {
                    break;
                };
                let take = (len - offset).min(16);
                bytes.extend_from_slice(&chunk[4..4 + take]);
                offset += take;
            }
            let s = String::from_utf8_lossy(&bytes)
                .trim_matches(char::from(0))
                .trim()
                .to_string();
            if !s.is_empty() {
                name_out = Some(s);
            }
        }
    }
    let type_func = (0x02 << 4) | SW_ID;
    let type_req = build_long_report(dev_idx, feat, type_func, [0u8; 16]);
    let dev_type = exchange_report(dev, &type_req, dev_idx, feat, type_func).map(|r| r[4]);
    (name_out, dev_type)
}

fn query_zone_count(dev: &HidDevice, dev_idx: u8, rgb_feature: RgbFeature) -> usize {
    let feat_idx = match rgb_feature {
        RgbFeature::ColorLeds(i) | RgbFeature::RgbEffects(i) => i,
    };
    let req = build_long_report(dev_idx, feat_idx, SW_ID, [0u8; 16]);
    if let Some(r) = exchange_report(dev, &req, dev_idx, feat_idx, SW_ID) {
        let raw = r[4] as usize;
        if (1..=8).contains(&raw) {
            return raw;
        }
    }
    1
}

pub struct LogitechDevice {
    dev: HidDevice,
    id: String,
    name: String,
    kind: DeviceKind,
    dev_idx: u8,
    rgb_feature: RgbFeature,
    battery_feature: Option<BatteryFeature>,
    zone_count: usize,
    sw_control_enabled: bool,
}

impl LogitechDevice {
    fn ensure_sw_control(&mut self) {
        if self.sw_control_enabled {
            return;
        }
        if let RgbFeature::RgbEffects(feat_idx) = self.rgb_feature {
            let mut params = [0u8; 16];
            params[0] = 0x01; // host/software control
            let pkt = build_long_report(self.dev_idx, feat_idx, (0x04 << 4) | SW_ID, params);
            let _ = self.dev.write(&pkt);
        }
        self.sw_control_enabled = true;
    }

    fn send_zone_effect(&mut self, zone: u8, effect: Effect, speed: Speed) -> Result<()> {
        self.ensure_sw_control();
        let pkt = match self.rgb_feature {
            RgbFeature::ColorLeds(feat_idx) => {
                build_color_leds_packet(self.dev_idx, feat_idx, zone, effect, speed)
            }
            RgbFeature::RgbEffects(feat_idx) => {
                build_rgb_effects_packet(self.dev_idx, feat_idx, zone, effect, speed)
            }
        };
        let written = self.dev.write(&pkt)?;
        if written == 0 {
            bail!("Logitech HID++ write returned 0 bytes");
        }
        // Drain optional reply quickly without blocking frame cadence.
        let mut ack = [0u8; 20];
        let _ = self.dev.read_timeout(&mut ack, 10);
        Ok(())
    }

    fn read_battery(&self) -> Result<(u8, bool)> {
        let Some(feat) = self.battery_feature else {
            bail!("Battery status is not supported by this Logitech device");
        };
        match feat {
            BatteryFeature::UnifiedBattery(feat_idx) => {
                let func_sw = (0x01 << 4) | SW_ID;
                let req = build_long_report(self.dev_idx, feat_idx, func_sw, [0u8; 16]);
                let reply = exchange_report(&self.dev, &req, self.dev_idx, feat_idx, func_sw)
                    .ok_or_else(|| anyhow::anyhow!("No battery reply from Logitech device"))?;
                decode_unified_battery_1004(&reply)
                    .ok_or_else(|| anyhow::anyhow!("Invalid UnifiedBattery reply"))
            }
            BatteryFeature::BatteryStatus(feat_idx) => {
                let func_sw = SW_ID;
                let req = build_long_report(self.dev_idx, feat_idx, func_sw, [0u8; 16]);
                let reply = exchange_report(&self.dev, &req, self.dev_idx, feat_idx, func_sw)
                    .ok_or_else(|| anyhow::anyhow!("No battery reply from Logitech device"))?;
                decode_battery_status_1000(&reply)
                    .ok_or_else(|| anyhow::anyhow!("Invalid BatteryStatus reply"))
            }
        }
    }
}

impl RgbDevice for LogitechDevice {
    fn peripheral(&mut self, action: &peripheral::Action) -> Result<peripheral::Snapshot> {
        if self.battery_feature.is_none() {
            bail!("Peripheral controls are not supported by this Logitech device");
        }
        if !matches!(action, peripheral::Action::Inspect) {
            bail!("Only battery status inspection is supported on this Logitech device");
        }
        let (percent, charging) = self.read_battery()?;
        Ok(peripheral::Snapshot {
            battery: Some(percent),
            charging: Some(charging),
            ..Default::default()
        })
    }

    fn id(&self) -> String {
        self.id.clone()
    }

    fn name(&self) -> String {
        self.name.clone()
    }

    fn brand(&self) -> String {
        "Logitech".into()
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
            battery: self.battery_feature.is_some(),
            identify_blink: true,
            ..Default::default()
        }
    }

    fn zones(&self) -> Vec<Zone> {
        let labels = ["Primary", "Logo", "Scroll", "Edge", "Zone 5", "Zone 6", "Zone 7", "Zone 8"];
        (0..self.zone_count)
            .map(|i| Zone {
                name: labels.get(i).copied().unwrap_or("Zone").into(),
                leds: 1,
            })
            .collect()
    }

    fn set_leds(&mut self, colors: &[Rgb]) -> Result<()> {
        if colors.is_empty() {
            return Ok(());
        }
        for zone in 0..self.zone_count {
            let color = colors.get(zone).copied().unwrap_or(colors[0]);
            self.send_zone_effect(zone as u8, Effect::Static(color), 0)?;
        }
        Ok(())
    }

    fn set_effect(&mut self, effect: Effect, speed: Speed) -> Result<()> {
        for zone in 0..self.zone_count {
            self.send_zone_effect(zone as u8, effect, speed)?;
        }
        Ok(())
    }
}

/// Detect all Logitech G HID++ 2.0 RGB peripherals (wired and Lightspeed wireless).
pub fn detect_all(api: &HidApi) -> Vec<Box<dyn RgbDevice>> {
    let mut out: Vec<Box<dyn RgbDevice>> = Vec::new();
    let mut seen_devices: HashSet<(u16, u8, String)> = HashSet::new();

    // Prefer long-report collections (usage 0x0002 / 0x0202) before short-only ones.
    let mut candidates: Vec<_> = api
        .device_list()
        .filter(|info| {
            info.vendor_id() == VID
                && matches!(info.usage_page(), USAGE_PAGE_HIDPP | USAGE_PAGE_HIDPP_ALT)
        })
        .collect();
    candidates.sort_by_key(|info| match info.usage() {
        0x0002 | 0x0202 => 0u8,
        0x0004 => 1,
        _ => 2,
    });

    for info in candidates {
        let pid = info.product_id();
        let product = info
            .product_string()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Logitech G {:04X}", pid));
        let serial = info.serial_number().unwrap_or("").trim().to_string();

        let is_receiver = RECEIVER_PIDS.contains(&pid) || {
            let u = product.to_ascii_uppercase();
            u.contains("RECEIVER") || u.contains("DONGLE")
        };

        let indices: &[u8] = if is_receiver {
            &[1, 2, 3, 4, 5, 6, DEV_IDX_WIRED]
        } else {
            &[DEV_IDX_WIRED, 1]
        };

        for &dev_idx in indices {
            let dedup_key = (pid, dev_idx, serial.clone());
            if seen_devices.contains(&dedup_key) {
                continue;
            }
            let Ok(dev) = info.open_device(api) else {
                break;
            };
            if !ping_hidpp20(&dev, dev_idx) {
                continue;
            }

            let rgb_feature = if let Some(idx) = query_feature_idx(&dev, dev_idx, FEAT_RGB_EFFECTS) {
                RgbFeature::RgbEffects(idx)
            } else if let Some(idx) = query_feature_idx(&dev, dev_idx, FEAT_COLOR_LEDS) {
                RgbFeature::ColorLeds(idx)
            } else {
                // Device is HID++ 2.0 (e.g. office mouse) without RGB lighting.
                seen_devices.insert(dedup_key);
                continue;
            };

            let battery_feature =
                if let Some(idx) = query_feature_idx(&dev, dev_idx, FEAT_UNIFIED_BATTERY) {
                    Some(BatteryFeature::UnifiedBattery(idx))
                } else {
                    query_feature_idx(&dev, dev_idx, FEAT_BATTERY_STATUS)
                        .map(BatteryFeature::BatteryStatus)
                };

            let (queried_name, dev_type) = query_device_name_and_type(&dev, dev_idx);
            let name = queried_name.unwrap_or_else(|| product.clone());
            let kind = match dev_type {
                Some(t) => kind_from_hidpp_type(t, &name),
                None => infer_logitech_kind(&name),
            };
            let zone_count = query_zone_count(&dev, dev_idx, rgb_feature);

            let id = if serial.is_empty() {
                format!("logitech:{pid:04x}:{dev_idx:02x}")
            } else {
                format!("logitech:{pid:04x}:{dev_idx:02x}:{}", serial.to_lowercase())
            };

            seen_devices.insert(dedup_key);
            out.push(Box::new(LogitechDevice {
                dev,
                id,
                name,
                kind,
                dev_idx,
                rgb_feature,
                battery_feature,
                zone_count,
                sw_control_enabled: false,
            }));

            // Wired non-receiver devices only expose a single device index.
            if !is_receiver {
                break;
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_and_long_report_framing() {
        let short = build_short_report(0xFF, 0x00, 0x0A, [0x80, 0x70, 0x00]);
        assert_eq!(short, [0x10, 0xFF, 0x00, 0x0A, 0x80, 0x70, 0x00]);

        let mut params = [0u8; 16];
        params[0] = 0x01;
        params[15] = 0xEE;
        let long = build_long_report(0x02, 0x05, 0x1A, params);
        assert_eq!(long.len(), 20);
        assert_eq!(&long[..5], &[0x11, 0x02, 0x05, 0x1A, 0x01]);
        assert_eq!(long[19], 0xEE);
    }

    #[test]
    fn feature_lookup_payload_parsing() {
        let req = build_get_feature_report(0xFF, FEAT_RGB_EFFECTS);
        assert_eq!(req, [0x10, 0xFF, 0x00, SW_ID, 0x80, 0x71, 0x00]);

        let valid_reply = [0x11, 0xFF, 0x00, SW_ID, 0x09, 0x00, 0x01];
        assert_eq!(parse_feature_lookup_reply(&valid_reply), Some(0x09));

        let unsupported_reply = [0x11, 0xFF, 0x00, SW_ID, 0x00, 0x00, 0x00];
        assert_eq!(parse_feature_lookup_reply(&unsupported_reply), None);

        let err_reply = [0x11, 0xFF, ERROR_HIDPP20, 0x00, SW_ID, 0x02, 0x00];
        assert_eq!(parse_feature_lookup_reply(&err_reply), None);
    }

    #[test]
    fn color_leds_8070_packet_builders() {
        let off = build_color_leds_packet(0xFF, 0x07, 0, Effect::Off, 2);
        assert_eq!(&off[..6], &[0x11, 0xFF, 0x07, 0x3A, 0x00, 0x00]);

        let st = build_color_leds_packet(0xFF, 0x07, 1, Effect::Static(Rgb::new(10, 20, 30)), 2);
        assert_eq!(&st[..9], &[0x11, 0xFF, 0x07, 0x3A, 0x01, 0x01, 10, 20, 30]);

        let br = build_color_leds_packet(0x01, 0x07, 0, Effect::Breathing(Rgb::new(255, 0, 128)), 4);
        assert_eq!(br[4], 0x00); // zone
        assert_eq!(br[5], 0x03); // breathing mode
        assert_eq!(&br[6..9], &[255, 0, 128]);
        assert_eq!(u16::from_be_bytes([br[9], br[10]]), 700);
        assert_eq!(br[12], 100);

        let sp = build_color_leds_packet(0x01, 0x07, 0, Effect::Spectrum, 0);
        assert_eq!(sp[5], 0x02); // cycle mode
        assert_eq!(u16::from_be_bytes([sp[11], sp[12]]), 6000);
        assert_eq!(sp[13], 100);
    }

    #[test]
    fn rgb_effects_8071_packet_builders() {
        let st = build_rgb_effects_packet(0x01, 0x0B, 2, Effect::Static(Rgb::new(1, 2, 3)), 1);
        assert_eq!(&st[..9], &[0x11, 0x01, 0x0B, 0x1A, 0x02, 0x01, 1, 2, 3]);

        let br = build_rgb_effects_packet(0x01, 0x0B, 0, Effect::Breathing(Rgb::new(4, 5, 6)), 2);
        assert_eq!(br[5], 0x02);
        assert_eq!(&br[6..9], &[4, 5, 6]);
        assert_eq!(u16::from_be_bytes([br[9], br[10]]), 2500);
        assert_eq!(br[12], 100);

        let sp = build_rgb_effects_packet(0x01, 0x0B, 0, Effect::Spectrum, 3);
        assert_eq!(sp[5], 0x03);
        assert_eq!(u16::from_be_bytes([sp[11], sp[12]]), 1400);
        assert_eq!(sp[13], 100);

        let off = build_rgb_effects_packet(0x01, 0x0B, 0, Effect::Off, 0);
        assert_eq!(off[5], 0x00);
    }

    #[test]
    fn battery_decoding_for_1000_and_1004() {
        let discharging_1000 = [0x11, 0x01, 0x06, SW_ID, 78, 70, 0x00];
        assert_eq!(decode_battery_status_1000(&discharging_1000), Some((78, false)));

        let charging_1000 = [0x11, 0x01, 0x06, SW_ID, 42, 50, 0x01];
        assert_eq!(decode_battery_status_1000(&charging_1000), Some((42, true)));

        let invalid_1000 = [0x11, 0x01, 0x06, SW_ID, 120, 0, 0x00];
        assert_eq!(decode_battery_status_1000(&invalid_1000), None);

        let soc_1004 = [0x11, 0x01, 0x08, 0x1A, 91, 0x08, 0x01];
        assert_eq!(decode_unified_battery_1004(&soc_1004), Some((91, true)));

        let mask_fallback_1004 = [0x11, 0x01, 0x08, 0x1A, 0, 0x04, 0x00];
        assert_eq!(decode_unified_battery_1004(&mask_fallback_1004), Some((50, false)));

        let err_1004 = [0x11, 0x01, ERROR_HIDPP20, 0x08, 0x1A, 0x05, 0x00];
        assert_eq!(decode_unified_battery_1004(&err_1004), None);
    }
}
