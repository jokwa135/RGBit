//! Native Razer Chroma 90-byte USB HID feature report driver (VID 0x1532).
//!
//! Implements the standard Razer 90-byte feature report framing (sent as 91 bytes
//! with leading report ID `0x00` on Windows `hidapi`), exact XOR CRC over bytes
//! `2..=87`, Extended Matrix (`0x0F/0x02`) and Legacy Chroma (`0x03/0x0A`)
//! effect packets, plus a known PID table and generic fallback for Razer HID
//! control interfaces.

use super::{vendors, DeviceCapabilities, DeviceKind, Effect, RgbDevice, Speed, Transport, Zone};
use crate::color::Rgb;
use anyhow::{bail, Result};
use hidapi::{HidApi, HidDevice};
use std::collections::HashSet;
use std::time::Duration;

pub const VID: u16 = 0x1532;

pub const REPORT_LEN: usize = 90;
pub const HID_REPORT_LEN: usize = 91;

pub const CMD_CLASS_LEGACY: u8 = 0x03;
pub const CMD_ID_LEGACY_EFFECT: u8 = 0x0A;

pub const CMD_CLASS_EXTENDED: u8 = 0x0F;
pub const CMD_ID_EXTENDED_EFFECT: u8 = 0x02;
pub const CMD_ID_EXTENDED_CUSTOM_FRAME: u8 = 0x03;

pub const VARSTORE_NONE: u8 = 0x00;
pub const VARSTORE_SAVE: u8 = 0x01;

pub const LED_ZERO: u8 = 0x00;
pub const LED_BACKLIGHT: u8 = 0x05;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RazerModelInfo {
    pub pid: u16,
    pub model_name: &'static str,
    pub kind: DeviceKind,
    pub transaction_id: u8,
    pub matrix_varstore: u8,
    pub led_count: usize,
    pub legacy_chroma: bool,
}

/// Common Razer Chroma peripherals mapped to protocol parameters.
pub const KNOWN_MODELS: &[RazerModelInfo] = &[
    // Keyboards
    RazerModelInfo { pid: 0x0203, model_name: "Razer BlackWidow Chroma", kind: DeviceKind::Keyboard, transaction_id: 0xFF, matrix_varstore: VARSTORE_NONE, led_count: 1, legacy_chroma: true },
    RazerModelInfo { pid: 0x0228, model_name: "Razer BlackWidow Elite", kind: DeviceKind::Keyboard, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 1, legacy_chroma: false },
    RazerModelInfo { pid: 0x024E, model_name: "Razer BlackWidow V3", kind: DeviceKind::Keyboard, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 1, legacy_chroma: false },
    RazerModelInfo { pid: 0x0258, model_name: "Razer BlackWidow V3 Mini", kind: DeviceKind::Keyboard, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 1, legacy_chroma: false },
    RazerModelInfo { pid: 0x0287, model_name: "Razer BlackWidow V4", kind: DeviceKind::Keyboard, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 1, legacy_chroma: false },
    RazerModelInfo { pid: 0x028D, model_name: "Razer BlackWidow V4 Pro", kind: DeviceKind::Keyboard, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 1, legacy_chroma: false },
    RazerModelInfo { pid: 0x0226, model_name: "Razer Huntsman Elite", kind: DeviceKind::Keyboard, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 1, legacy_chroma: false },
    RazerModelInfo { pid: 0x0257, model_name: "Razer Huntsman Mini", kind: DeviceKind::Keyboard, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 1, legacy_chroma: false },
    RazerModelInfo { pid: 0x026C, model_name: "Razer Huntsman V2", kind: DeviceKind::Keyboard, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 1, legacy_chroma: false },
    RazerModelInfo { pid: 0x02A6, model_name: "Razer Huntsman V3 Pro", kind: DeviceKind::Keyboard, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 1, legacy_chroma: false },
    RazerModelInfo { pid: 0x021E, model_name: "Razer Ornata Chroma", kind: DeviceKind::Keyboard, transaction_id: 0xFF, matrix_varstore: VARSTORE_SAVE, led_count: 1, legacy_chroma: false },
    RazerModelInfo { pid: 0x025D, model_name: "Razer Ornata V2", kind: DeviceKind::Keyboard, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 1, legacy_chroma: false },
    RazerModelInfo { pid: 0x028F, model_name: "Razer Ornata V3", kind: DeviceKind::Keyboard, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 1, legacy_chroma: false },
    RazerModelInfo { pid: 0x022A, model_name: "Razer Cynosa Chroma", kind: DeviceKind::Keyboard, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 1, legacy_chroma: false },
    // Mice
    RazerModelInfo { pid: 0x005C, model_name: "Razer DeathAdder Elite", kind: DeviceKind::Mouse, transaction_id: 0x3F, matrix_varstore: VARSTORE_SAVE, led_count: 2, legacy_chroma: false },
    RazerModelInfo { pid: 0x0084, model_name: "Razer DeathAdder V2", kind: DeviceKind::Mouse, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 2, legacy_chroma: false },
    RazerModelInfo { pid: 0x007C, model_name: "Razer DeathAdder V2 Pro", kind: DeviceKind::Mouse, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 1, legacy_chroma: false },
    RazerModelInfo { pid: 0x00B2, model_name: "Razer DeathAdder V3", kind: DeviceKind::Mouse, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 1, legacy_chroma: false },
    RazerModelInfo { pid: 0x0078, model_name: "Razer Viper", kind: DeviceKind::Mouse, transaction_id: 0x3F, matrix_varstore: VARSTORE_SAVE, led_count: 1, legacy_chroma: false },
    RazerModelInfo { pid: 0x007A, model_name: "Razer Viper Ultimate", kind: DeviceKind::Mouse, transaction_id: 0x3F, matrix_varstore: VARSTORE_SAVE, led_count: 1, legacy_chroma: false },
    RazerModelInfo { pid: 0x007B, model_name: "Razer Viper Ultimate Wireless", kind: DeviceKind::Mouse, transaction_id: 0x3F, matrix_varstore: VARSTORE_SAVE, led_count: 1, legacy_chroma: false },
    RazerModelInfo { pid: 0x008A, model_name: "Razer Viper Mini", kind: DeviceKind::Mouse, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 2, legacy_chroma: false },
    RazerModelInfo { pid: 0x0085, model_name: "Razer Basilisk V2", kind: DeviceKind::Mouse, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 2, legacy_chroma: false },
    RazerModelInfo { pid: 0x0099, model_name: "Razer Basilisk V3", kind: DeviceKind::Mouse, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 11, legacy_chroma: false },
    RazerModelInfo { pid: 0x00AA, model_name: "Razer Basilisk V3 Pro", kind: DeviceKind::Mouse, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 13, legacy_chroma: false },
    RazerModelInfo { pid: 0x0067, model_name: "Razer Naga Trinity", kind: DeviceKind::Mouse, transaction_id: 0x3F, matrix_varstore: VARSTORE_SAVE, led_count: 3, legacy_chroma: false },
    RazerModelInfo { pid: 0x008F, model_name: "Razer Naga Pro", kind: DeviceKind::Mouse, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 3, legacy_chroma: false },
    RazerModelInfo { pid: 0x00A7, model_name: "Razer Naga V2 Pro", kind: DeviceKind::Mouse, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 2, legacy_chroma: false },
    // Mousepads / Accessories
    RazerModelInfo { pid: 0x0C00, model_name: "Razer Firefly", kind: DeviceKind::Accessory, transaction_id: 0xFF, matrix_varstore: VARSTORE_NONE, led_count: 15, legacy_chroma: true },
    RazerModelInfo { pid: 0x0C04, model_name: "Razer Firefly V2", kind: DeviceKind::Accessory, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 19, legacy_chroma: false },
    RazerModelInfo { pid: 0x0C02, model_name: "Razer Goliathus Extended Chroma", kind: DeviceKind::Accessory, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 1, legacy_chroma: false },
    // Headsets
    RazerModelInfo { pid: 0x0F19, model_name: "Razer Kraken Kitty", kind: DeviceKind::Headset, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 2, legacy_chroma: false },
    RazerModelInfo { pid: 0x0527, model_name: "Razer Kraken Ultimate", kind: DeviceKind::Headset, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 2, legacy_chroma: false },
    RazerModelInfo { pid: 0x0532, model_name: "Razer Kraken V3", kind: DeviceKind::Headset, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 2, legacy_chroma: false },
    RazerModelInfo { pid: 0x0528, model_name: "Razer BlackShark V2 Pro", kind: DeviceKind::Headset, transaction_id: 0x1F, matrix_varstore: VARSTORE_SAVE, led_count: 1, legacy_chroma: false },
];

/// Look up a Razer PID in the built-in table.
pub fn lookup_model(pid: u16) -> Option<RazerModelInfo> {
    KNOWN_MODELS.iter().copied().find(|m| m.pid == pid)
}

/// Standard Razer 90-byte USB HID feature report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RazerReport {
    pub status: u8,
    pub transaction_id: u8,
    pub remaining_packets: u16,
    pub protocol_type: u8,
    pub data_size: u8,
    pub command_class: u8,
    pub command_id: u8,
    pub arguments: [u8; 80],
    pub crc: u8,
    pub reserved: u8,
}

impl RazerReport {
    /// Construct a new command report and compute its XOR CRC automatically.
    pub fn new(
        transaction_id: u8,
        command_class: u8,
        command_id: u8,
        args: &[u8],
    ) -> Self {
        let mut arguments = [0u8; 80];
        let len = args.len().min(80);
        arguments[..len].copy_from_slice(&args[..len]);
        let mut report = Self {
            status: 0x00,
            transaction_id,
            remaining_packets: 0x0000,
            protocol_type: 0x00,
            data_size: len as u8,
            command_class,
            command_id,
            arguments,
            crc: 0x00,
            reserved: 0x00,
        };
        report.crc = report.calculate_crc();
        report
    }

    /// Exact Razer CRC: XOR of bytes `2..=87` of the 90-byte report.
    pub fn calculate_crc(&self) -> u8 {
        let raw = self.to_bytes_without_crc();
        calculate_crc_bytes(&raw)
    }

    fn to_bytes_without_crc(&self) -> [u8; REPORT_LEN] {
        let mut out = [0u8; REPORT_LEN];
        out[0] = self.status;
        out[1] = self.transaction_id;
        let [rem_hi, rem_lo] = self.remaining_packets.to_be_bytes();
        out[2] = rem_hi;
        out[3] = rem_lo;
        out[4] = self.protocol_type;
        out[5] = self.data_size;
        out[6] = self.command_class;
        out[7] = self.command_id;
        out[8..88].copy_from_slice(&self.arguments);
        out[88] = self.crc;
        out[89] = self.reserved;
        out
    }

    /// Serialize to the exact 90-byte Razer payload with refreshed CRC at byte 88.
    pub fn to_bytes(&self) -> [u8; REPORT_LEN] {
        let mut out = self.to_bytes_without_crc();
        out[88] = calculate_crc_bytes(&out);
        out
    }

    /// Serialize to a 91-byte Windows `hidapi` feature report (`[0x00, ...90-byte payload]`).
    pub fn to_hid_feature_report(&self) -> [u8; HID_REPORT_LEN] {
        let mut buf = [0u8; HID_REPORT_LEN];
        buf[0] = 0x00;
        buf[1..HID_REPORT_LEN].copy_from_slice(&self.to_bytes());
        buf
    }
}

/// Compute the exact Razer XOR checksum over bytes `2..=87` of a 90-byte report.
pub fn calculate_crc_bytes(report: &[u8; REPORT_LEN]) -> u8 {
    report[2..=87].iter().fold(0u8, |acc, &b| acc ^ b)
}

/// Build an Extended Matrix (`0x0F / 0x02`) effect report.
pub fn build_extended_effect_report(
    transaction_id: u8,
    varstore: u8,
    led_id: u8,
    effect: Effect,
    speed: Speed,
) -> RazerReport {
    match effect {
        Effect::Off => RazerReport::new(
            transaction_id,
            CMD_CLASS_EXTENDED,
            CMD_ID_EXTENDED_EFFECT,
            &[varstore, led_id, 0x00, 0x00, 0x00, 0x00],
        ),
        Effect::Static(c) => RazerReport::new(
            transaction_id,
            CMD_CLASS_EXTENDED,
            CMD_ID_EXTENDED_EFFECT,
            &[varstore, led_id, 0x01, 0x00, 0x00, 0x01, c.r, c.g, c.b],
        ),
        Effect::Breathing(c) => RazerReport::new(
            transaction_id,
            CMD_CLASS_EXTENDED,
            CMD_ID_EXTENDED_EFFECT,
            &[varstore, led_id, 0x02, 0x01, 0x00, 0x01, c.r, c.g, c.b],
        ),
        Effect::Spectrum => RazerReport::new(
            transaction_id,
            CMD_CLASS_EXTENDED,
            CMD_ID_EXTENDED_EFFECT,
            &[varstore, led_id, 0x03, 0x00, 0x00, 0x00],
        ),
        Effect::Wave => {
            // Speed byte: larger value = slower wave on Razer firmware.
            let razer_speed = [0x28, 0x20, 0x18, 0x10, 0x08][speed.min(4) as usize];
            RazerReport::new(
                transaction_id,
                CMD_CLASS_EXTENDED,
                CMD_ID_EXTENDED_EFFECT,
                &[varstore, led_id, 0x04, 0x01, razer_speed, 0x00],
            )
        }
        other => {
            let c = other.still_color();
            RazerReport::new(
                transaction_id,
                CMD_CLASS_EXTENDED,
                CMD_ID_EXTENDED_EFFECT,
                &[varstore, led_id, 0x01, 0x00, 0x00, 0x01, c.r, c.g, c.b],
            )
        }
    }
}

/// Build a Legacy Matrix/Chroma (`0x03 / 0x0A`) fallback effect report.
pub fn build_legacy_effect_report(transaction_id: u8, effect: Effect) -> RazerReport {
    match effect {
        Effect::Off => RazerReport::new(
            transaction_id,
            CMD_CLASS_LEGACY,
            CMD_ID_LEGACY_EFFECT,
            &[0x00],
        ),
        Effect::Static(c) => RazerReport::new(
            transaction_id,
            CMD_CLASS_LEGACY,
            CMD_ID_LEGACY_EFFECT,
            &[0x06, c.r, c.g, c.b],
        ),
        Effect::Breathing(c) => RazerReport::new(
            transaction_id,
            CMD_CLASS_LEGACY,
            CMD_ID_LEGACY_EFFECT,
            &[0x03, 0x01, c.r, c.g, c.b],
        ),
        Effect::Spectrum => RazerReport::new(
            transaction_id,
            CMD_CLASS_LEGACY,
            CMD_ID_LEGACY_EFFECT,
            &[0x04],
        ),
        Effect::Wave => RazerReport::new(
            transaction_id,
            CMD_CLASS_LEGACY,
            CMD_ID_LEGACY_EFFECT,
            &[0x01, 0x01],
        ),
        other => {
            let c = other.still_color();
            RazerReport::new(
                transaction_id,
                CMD_CLASS_LEGACY,
                CMD_ID_LEGACY_EFFECT,
                &[0x06, c.r, c.g, c.b],
            )
        }
    }
}

/// Build an Extended Matrix custom RGB row frame (`0x0F / 0x03`) for up to 24 LEDs.
pub fn build_extended_custom_frame_report(
    transaction_id: u8,
    row: u8,
    colors: &[Rgb],
) -> RazerReport {
    let count = colors.len().min(24);
    let stop_col = count.saturating_sub(1) as u8;
    let mut args = Vec::with_capacity(5 + count * 3);
    args.extend_from_slice(&[0x00, 0x00, row, 0x00, stop_col]);
    for c in &colors[..count] {
        args.extend_from_slice(&[c.r, c.g, c.b]);
    }
    RazerReport::new(
        transaction_id,
        CMD_CLASS_EXTENDED,
        CMD_ID_EXTENDED_CUSTOM_FRAME,
        &args,
    )
}

pub struct RazerDevice {
    dev: HidDevice,
    id: String,
    name: String,
    kind: DeviceKind,
    transaction_id: u8,
    matrix_varstore: u8,
    led_count: usize,
    use_legacy: bool,
}

impl RazerDevice {
    fn send_report(&self, report: &RazerReport) -> Result<u8> {
        let pkt = report.to_hid_feature_report();
        self.dev.send_feature_report(&pkt)?;
        // Razer firmware requires a brief settle delay between set/get feature reports.
        std::thread::sleep(Duration::from_millis(2));
        let mut resp = [0u8; HID_REPORT_LEN];
        resp[0] = 0x00;
        match self.dev.get_feature_report(&mut resp) {
            Ok(n) if n >= 2 => Ok(resp[1]),
            _ => Ok(0x02),
        }
    }

    fn apply_effect_with_fallback(&mut self, effect: Effect, speed: Speed) -> Result<()> {
        if self.use_legacy {
            let legacy = build_legacy_effect_report(self.transaction_id, effect);
            self.send_report(&legacy)?;
            return Ok(());
        }
        let led_id = if self.kind == DeviceKind::Keyboard {
            LED_BACKLIGHT
        } else {
            LED_ZERO
        };
        let ext = build_extended_effect_report(
            self.transaction_id,
            self.matrix_varstore,
            led_id,
            effect,
            speed,
        );
        match self.send_report(&ext) {
            Ok(0x05 | 0x03) => {
                // Firmware reported not-supported/failure for Extended Matrix; switch to Legacy.
                let legacy = build_legacy_effect_report(self.transaction_id, effect);
                self.send_report(&legacy)?;
                self.use_legacy = true;
                Ok(())
            }
            Ok(_) => Ok(()),
            Err(ext_err) => {
                let legacy = build_legacy_effect_report(self.transaction_id, effect);
                if self.send_report(&legacy).is_ok() {
                    self.use_legacy = true;
                    Ok(())
                } else {
                    bail!("Razer HID feature report failed: {ext_err}");
                }
            }
        }
    }
}

impl RgbDevice for RazerDevice {
    fn id(&self) -> String {
        self.id.clone()
    }

    fn name(&self) -> String {
        self.name.clone()
    }

    fn brand(&self) -> String {
        "Razer".into()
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
            name: "Chroma".into(),
            leds: self.led_count,
        }]
    }

    fn set_leds(&mut self, colors: &[Rgb]) -> Result<()> {
        if colors.is_empty() {
            return Ok(());
        }
        if self.led_count <= 1 || self.use_legacy || colors.iter().all(|c| *c == colors[0]) {
            return self.apply_effect_with_fallback(Effect::Static(colors[0]), 0);
        }
        let frame = build_extended_custom_frame_report(self.transaction_id, 0, colors);
        if self.send_report(&frame).is_ok() {
            let activate = RazerReport::new(
                self.transaction_id,
                CMD_CLASS_EXTENDED,
                CMD_ID_EXTENDED_EFFECT,
                &[VARSTORE_NONE, LED_ZERO, 0x08],
            );
            if self.send_report(&activate).is_ok() {
                return Ok(());
            }
        }
        self.apply_effect_with_fallback(Effect::Static(colors[0]), 0)
    }

    fn set_effect(&mut self, effect: Effect, speed: Speed) -> Result<()> {
        self.apply_effect_with_fallback(effect, speed)
    }
}

/// Detect all Razer Chroma USB HID peripherals (known PID table + generic fallback).
pub fn detect_all(api: &HidApi) -> Vec<Box<dyn RgbDevice>> {
    let mut out: Vec<Box<dyn RgbDevice>> = Vec::new();
    let mut seen: HashSet<(u16, String)> = HashSet::new();

    let mut candidates: Vec<_> = api
        .device_list()
        .filter(|info| {
            info.vendor_id() == VID
                && info.usage_page() != super::lamparray::USAGE_PAGE_LIGHTING
                && (info.interface_number() == 0 || info.usage_page() >= 0xFF00)
        })
        .collect();

    // Prefer interface 0 control collections first, then vendor usage pages.
    candidates.sort_by_key(|info| (info.interface_number() != 0, info.usage_page() < 0xFF00));

    for info in candidates {
        let pid = info.product_id();
        let serial = info.serial_number().unwrap_or("").trim().to_string();
        let key = (pid, serial.clone());
        if seen.contains(&key) {
            continue;
        }
        let Ok(dev) = info.open_device(api) else {
            continue;
        };

        let product = info
            .product_string()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let (name, kind, transaction_id, matrix_varstore, led_count, use_legacy) =
            if let Some(model) = lookup_model(pid) {
                (
                    product.unwrap_or_else(|| model.model_name.to_string()),
                    model.kind,
                    model.transaction_id,
                    model.matrix_varstore,
                    model.led_count,
                    model.legacy_chroma,
                )
            } else {
                let fallback_name = product.unwrap_or_else(|| format!("Razer Device {:04X}", pid));
                let kind = vendors::infer_kind(&fallback_name, info.usage_page(), info.usage());
                (fallback_name, kind, 0x1F, VARSTORE_NONE, 1, false)
            };

        let id = if serial.is_empty() {
            format!("razer:{pid:04x}")
        } else {
            format!("razer:{pid:04x}:{}", serial.to_lowercase())
        };

        seen.insert(key);
        out.push(Box::new(RazerDevice {
            dev,
            id,
            name,
            kind,
            transaction_id,
            matrix_varstore,
            led_count,
            use_legacy,
        }));
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_serialization_and_exact_xor_crc() {
        // Minimal zero-argument command: CRC must equal data_size ^ command_class ^ command_id.
        let ping = RazerReport::new(0x1F, 0x00, 0x81, &[]);
        let raw = ping.to_bytes();
        assert_eq!(raw.len(), 90);
        assert_eq!(raw[0], 0x00);
        assert_eq!(raw[1], 0x1F);
        assert_eq!(raw[5], 0x00);
        assert_eq!(raw[6], 0x00);
        assert_eq!(raw[7], 0x81);
        assert_eq!(raw[88], 0x81);
        assert_eq!(raw[89], 0x00);

        // Known vector: Extended Static (0x0F / 0x02) with R=0xFF, G=0x10, B=0x20.
        let rpt = build_extended_effect_report(
            0x1F,
            VARSTORE_SAVE,
            LED_ZERO,
            Effect::Static(Rgb::new(0xFF, 0x10, 0x20)),
            0,
        );
        let bytes = rpt.to_bytes();
        #[allow(clippy::identity_op)]
        let expected_crc: u8 =
            0x09 ^ 0x0F ^ 0x02 ^ 0x01 ^ 0x00 ^ 0x01 ^ 0x00 ^ 0x00 ^ 0x01 ^ 0xFF ^ 0x10 ^ 0x20;
        assert_eq!(bytes[88], expected_crc);
        assert_eq!(calculate_crc_bytes(&bytes), expected_crc);

        let hid = rpt.to_hid_feature_report();
        assert_eq!(hid.len(), 91);
        assert_eq!(hid[0], 0x00);
        assert_eq!(&hid[1..91], &bytes);
    }

    #[test]
    fn extended_and_legacy_effect_packets() {
        let off = build_extended_effect_report(0x1F, VARSTORE_NONE, LED_ZERO, Effect::Off, 0);
        assert_eq!(off.command_class, 0x0F);
        assert_eq!(off.command_id, 0x02);
        assert_eq!(off.data_size, 6);
        assert_eq!(&off.arguments[..6], &[0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);

        let breathing = build_extended_effect_report(
            0x3F,
            VARSTORE_SAVE,
            LED_BACKLIGHT,
            Effect::Breathing(Rgb::new(12, 34, 56)),
            2,
        );
        assert_eq!(breathing.transaction_id, 0x3F);
        assert_eq!(
            &breathing.arguments[..9],
            &[0x01, 0x05, 0x02, 0x01, 0x00, 0x01, 12, 34, 56]
        );

        let spectrum =
            build_extended_effect_report(0x1F, VARSTORE_NONE, LED_ZERO, Effect::Spectrum, 2);
        assert_eq!(&spectrum.arguments[..6], &[0x00, 0x00, 0x03, 0x00, 0x00, 0x00]);

        let wave = build_extended_effect_report(0x1F, VARSTORE_NONE, LED_ZERO, Effect::Wave, 4);
        assert_eq!(&wave.arguments[..6], &[0x00, 0x00, 0x04, 0x01, 0x08, 0x00]);

        let legacy_static = build_legacy_effect_report(0xFF, Effect::Static(Rgb::new(1, 2, 3)));
        assert_eq!(legacy_static.command_class, 0x03);
        assert_eq!(legacy_static.command_id, 0x0A);
        assert_eq!(&legacy_static.arguments[..4], &[0x06, 1, 2, 3]);
    }

    #[test]
    fn pid_table_lookup_and_defaults() {
        let basilisk = lookup_model(0x0099).expect("Basilisk V3 should be in PID table");
        assert_eq!(basilisk.kind, DeviceKind::Mouse);
        assert_eq!(basilisk.transaction_id, 0x1F);
        assert_eq!(basilisk.led_count, 11);

        let bw = lookup_model(0x0203).expect("BlackWidow Chroma should be in PID table");
        assert_eq!(bw.kind, DeviceKind::Keyboard);
        assert_eq!(bw.transaction_id, 0xFF);
        assert!(bw.legacy_chroma);

        let kraken = lookup_model(0x0532).expect("Kraken V3 should be in PID table");
        assert_eq!(kraken.kind, DeviceKind::Headset);

        assert!(lookup_model(0x9999).is_none());
    }
}
