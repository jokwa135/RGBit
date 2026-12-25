//! USB HID LampArray driver (HID Usage Page 0x0059 — Windows Dynamic Lighting standard).
//! Automatically discovers and drives any standard LampArray peripheral across Razer,
//! Logitech, ASUS, SteelSeries, Corsair, Keychron, HP, Acer, and DIY QMK/OpenHardware devices.

use super::{vendors, DeviceCapabilities, DeviceKind, Effect, RgbDevice, Speed, Transport, Zone};
use crate::color::Rgb;
use anyhow::{bail, Result};
use hidapi::{HidApi, HidDevice};

pub const USAGE_PAGE_LIGHTING: u16 = 0x0059;
pub const USAGE_LAMP_ARRAY: u16 = 0x0001;

const REPORT_ATTRIBUTES: u8 = 0x01;
const REPORT_MULTI_UPDATE: u8 = 0x04;
const REPORT_RANGE_UPDATE: u8 = 0x05;
const REPORT_CONTROL_MODE: u8 = 0x06;

const LAMP_UPDATE_COMPLETE: u8 = 0x01;

pub struct LampArrayDevice {
    dev: HidDevice,
    id: String,
    name: String,
    brand: String,
    kind: DeviceKind,
    lamp_count: usize,
    host_mode: bool,
}

fn kind_from_lamparray_code(code: u32, fallback_name: &str) -> DeviceKind {
    match code {
        1 => DeviceKind::Keyboard,
        2 => DeviceKind::Mouse,
        3 => DeviceKind::Controller, // Game controller
        4 => DeviceKind::Accessory,  // Peripheral
        5 => DeviceKind::LightStrip, // Scene / Ambient
        6 => DeviceKind::Accessory,  // Notification
        7 => DeviceKind::Controller, // Chassis
        8 => DeviceKind::Headset,    // Wearable / Headset
        9 => DeviceKind::Accessory,  // Furniture
        10 => DeviceKind::LightStrip, // Art / Light panel
        _ => vendors::infer_kind(fallback_name, USAGE_PAGE_LIGHTING, USAGE_LAMP_ARRAY),
    }
}

/// Build a LampArray RangeUpdate (Report ID 5) for uniform colour across lamps `0..count`.
pub fn build_range_update(count: usize, c: Rgb) -> [u8; 10] {
    let end = count.saturating_sub(1).min(u16::MAX as usize) as u16;
    let [end_lo, end_hi] = end.to_le_bytes();
    [
        REPORT_RANGE_UPDATE,
        LAMP_UPDATE_COMPLETE,
        0x00,
        0x00,
        end_lo,
        end_hi,
        c.r,
        c.g,
        c.b,
        0xFF, // intensity
    ]
}

/// Build a LampArray MultiUpdate (Report ID 4) for up to 8 lamps starting at `start_idx`.
pub fn build_multi_update(start_idx: usize, chunk: &[Rgb], complete: bool) -> [u8; 51] {
    let mut buf = [0u8; 51];
    let n = chunk.len().min(8);
    buf[0] = REPORT_MULTI_UPDATE;
    buf[1] = n as u8;
    buf[2] = if complete { LAMP_UPDATE_COMPLETE } else { 0 };
    for i in 0..n {
        let id = (start_idx + i).min(u16::MAX as usize) as u16;
        let [lo, hi] = id.to_le_bytes();
        buf[3 + i * 2] = lo;
        buf[4 + i * 2] = hi;
        let c = chunk[i];
        let base = 19 + i * 4;
        buf[base] = c.r;
        buf[base + 1] = c.g;
        buf[base + 2] = c.b;
        buf[base + 3] = 0xFF;
    }
    buf
}

impl LampArrayDevice {
    /// Discover all USB HID LampArray devices, skipping VID:PIDs already handled by dedicated drivers.
    pub fn detect_all(api: &HidApi, claimed_vid_pid: &[(u16, u16)]) -> (Vec<Self>, Vec<String>) {
        let mut out = Vec::new();
        let mut log = Vec::new();
        let mut seen_paths = std::collections::HashSet::new();

        for info in api.device_list() {
            if info.usage_page() != USAGE_PAGE_LIGHTING {
                continue;
            }
            if info.usage() != 0 && info.usage() != USAGE_LAMP_ARRAY {
                continue;
            }
            let vp = (info.vendor_id(), info.product_id());
            if claimed_vid_pid.contains(&vp) {
                continue;
            }
            let path = info.path().to_string_lossy().to_string();
            if !seen_paths.insert(path.clone()) {
                continue;
            }
            let product = info
                .product_string()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("LampArray {:04X}:{:04X}", vp.0, vp.1));
            let brand = vendors::resolve_brand(vp.0, info.manufacturer_string(), Some(&product));
            let serial = info.serial_number().unwrap_or("").trim().to_string();
            let id = if !serial.is_empty() {
                format!("lamparray-{:04x}-{:04x}-{}", vp.0, vp.1, serial.to_lowercase())
            } else {
                format!("lamparray-{:04x}-{:04x}-{}", vp.0, vp.1, out.len())
            };

            let dev = match info.open_device(api) {
                Ok(d) => d,
                Err(e) => {
                    log.push(format!("LampArray {product}: could not open ({e})"));
                    continue;
                }
            };

            // Query LampArrayAttributesReport (Report ID 1, 22 bytes + 1 byte ID = 23 bytes).
            let mut attr = [0u8; 23];
            attr[0] = REPORT_ATTRIBUTES;
            let (lamp_count, kind) = match dev.get_feature_report(&mut attr) {
                Ok(n) if n >= 3 => {
                    let count = u16::from_le_bytes([attr[1], attr[2]]) as usize;
                    let kind_code = if n >= 19 {
                        u32::from_le_bytes([attr[15], attr[16], attr[17], attr[18]])
                    } else {
                        0
                    };
                    (count.clamp(1, 512), kind_from_lamparray_code(kind_code, &product))
                }
                _ => (1, vendors::infer_kind(&product, USAGE_PAGE_LIGHTING, USAGE_LAMP_ARRAY)),
            };

            out.push(Self {
                dev,
                id,
                name: product,
                brand,
                kind,
                lamp_count,
                host_mode: false,
            });
        }
        (out, log)
    }

    fn ensure_host_mode(&mut self) -> Result<()> {
        if !self.host_mode {
            // AutonomousMode = 0 (host-driven lighting)
            let _ = self.dev.send_feature_report(&[REPORT_CONTROL_MODE, 0x00]);
            self.host_mode = true;
        }
        Ok(())
    }
}

impl RgbDevice for LampArrayDevice {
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
        Transport::LampArray
    }
    fn kind(&self) -> DeviceKind {
        self.kind
    }
    fn capabilities(&self) -> DeviceCapabilities {
        DeviceCapabilities {
            direct_rgb: true,
            hardware_effects: false,
            colour_order: false,
            identify_blink: true,
            ..Default::default()
        }
    }
    fn zones(&self) -> Vec<Zone> {
        vec![Zone {
            name: "Lighting".into(),
            leds: self.lamp_count,
        }]
    }

    fn set_leds(&mut self, colors: &[Rgb]) -> Result<()> {
        if colors.is_empty() {
            return Ok(());
        }
        self.ensure_host_mode()?;
        // Fast path: uniform color uses a single RangeUpdate report.
        if colors.iter().all(|c| *c == colors[0]) {
            let pkt = build_range_update(self.lamp_count, colors[0]);
            if self.dev.send_feature_report(&pkt).is_err() {
                self.dev.write(&pkt)?;
            }
            return Ok(());
        }
        let total = self.lamp_count.min(colors.len());
        let mut idx = 0;
        while idx < total {
            let end = (idx + 8).min(total);
            let complete = end >= total;
            let pkt = build_multi_update(idx, &colors[idx..end], complete);
            if self.dev.send_feature_report(&pkt).is_err() {
                if self.dev.write(&pkt).is_err() {
                    bail!("LampArray write failed");
                }
            }
            idx = end;
        }
        Ok(())
    }

    fn set_effect(&mut self, effect: Effect, speed: Speed) -> Result<()> {
        match effect {
            Effect::Off => self.set_leds(&vec![Rgb::BLACK; self.lamp_count]),
            Effect::Static(c) => self.set_leds(&vec![c; self.lamp_count]),
            other => {
                let frame = crate::engine::frame(other, speed, 0.0, &self.led_positions());
                self.set_leds(&frame)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lamparray_reports_pack_header_and_rgb_correctly() {
        let range = build_range_update(68, Rgb::new(10, 20, 30));
        assert_eq!(range[0], REPORT_RANGE_UPDATE);
        assert_eq!(range[1], LAMP_UPDATE_COMPLETE);
        assert_eq!(u16::from_le_bytes([range[4], range[5]]), 67);
        assert_eq!(&range[6..10], &[10, 20, 30, 0xFF]);

        let multi = build_multi_update(4, &[Rgb::new(1, 2, 3), Rgb::new(4, 5, 6)], true);
        assert_eq!(multi[0], REPORT_MULTI_UPDATE);
        assert_eq!(multi[1], 2);
        assert_eq!(multi[2], LAMP_UPDATE_COMPLETE);
        assert_eq!(u16::from_le_bytes([multi[3], multi[4]]), 4);
        assert_eq!(u16::from_le_bytes([multi[5], multi[6]]), 5);
        assert_eq!(&multi[19..23], &[1, 2, 3, 0xFF]);
        assert_eq!(&multi[23..27], &[4, 5, 6, 0xFF]);
    }
}
