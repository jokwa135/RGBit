//! ASUS TUF Gaming H3 Wireless (USB 0B05:1963) — pure hidapi driver.
//! Zero ASUS background services, SDKs, or updaters.
//! The H3 has no RGB lighting; this driver exposes device presence and an opt-in
//! battery/charging query using the recovered HID feature sequence (UsagePage 0xFF00, Usage 0x01).

use super::peripheral::{Action, Snapshot};
use super::{DeviceCapabilities, DeviceKind, Effect, RgbDevice, Speed, Transport, Zone};
use crate::color::Rgb;
use anyhow::{bail, Result};
use hidapi::{HidApi, HidDevice};
use std::time::Duration;

pub const VID: u16 = 0x0B05;
pub const PID: u16 = 0x1963;
const USAGE_PAGE: u16 = 0xFF00;
const USAGE: u16 = 0x01;

/// Recovered 64-byte feature prefixes from AacAudioHal.dll (model 6499 / PID 1963).
/// Report ID 0x00 is prepended for hidapi `send_feature_report` / `get_feature_report`.
const REQ_ALIVE: &[u8] = &[0xFF, 0x0A, 0x00, 0xFD, 0x04, 0x00, 0x00, 0x05, 0x81, 0xAA, 0xC6, 0x01];
const REQ_PREP: &[u8] = &[0xFF, 0x08, 0x00, 0xFF, 0x04, 0x0C, 0xF1, 0x03, 0x02, 0x00];
const REQ_READ: &[u8] = &[0xFF, 0x07, 0x00, 0xFD, 0x04, 0x0C, 0xF1, 0x02, 0x01];
const REQ_DONE: &[u8] = &[0xFF, 0x08, 0x00, 0xFF, 0x04, 0x0C, 0xF1, 0x03, 0x02, 0x01];

pub struct TufH3 {
    dev: HidDevice,
    serial: String,
}

fn feature_buf(prefix: &[u8]) -> [u8; 65] {
    let mut buf = [0u8; 65];
    let n = prefix.len().min(64);
    buf[1..1 + n].copy_from_slice(&prefix[..n]);
    buf
}

/// Pure decoder for the H3 battery feature response (threshold buckets 25/50/75/100).
pub fn decode_battery_reply(reply: &[u8]) -> (Option<u8>, Option<bool>) {
    if reply.len() < 16 {
        return (None, None);
    }
    // Skip leading report ID byte if present
    let body = if reply.len() >= 65 && reply[0] == 0 {
        &reply[1..]
    } else {
        reply
    };
    let state_code = body.get(11).copied().unwrap_or(0);
    let charging = if (1..=4).contains(&state_code) {
        Some(true)
    } else if state_code == 0 {
        Some(false)
    } else {
        None
    };
    let raw = u16::from_le_bytes([
        body.get(12).copied().unwrap_or(0),
        body.get(13).copied().unwrap_or(0),
    ]);
    let level = match raw {
        0 => None,
        1..=25 => Some(25),
        26..=50 => Some(50),
        51..=75 => Some(75),
        _ => Some(100),
    };
    (level, charging)
}

impl TufH3 {
    pub fn open(api: &HidApi) -> Result<Self> {
        let mut matches = api
            .device_list()
            .filter(|d| {
                d.vendor_id() == VID
                    && d.product_id() == PID
                    && d.usage_page() == USAGE_PAGE
                    && d.usage() == USAGE
            })
            .collect::<Vec<_>>();
        if matches.is_empty() {
            // Fallback: accept UsagePage 0xFF00 if Usage wasn't reported identically
            matches = api
                .device_list()
                .filter(|d| d.vendor_id() == VID && d.product_id() == PID && d.usage_page() == USAGE_PAGE)
                .collect();
        }
        let info = matches
            .first()
            .ok_or_else(|| anyhow::anyhow!("TUF Gaming H3 Wireless not found"))?;
        let serial = info.serial_number().unwrap_or("").to_string();
        let dev = info.open_device(api)?;
        Ok(Self { dev, serial })
    }

    fn query_battery(&self) -> Result<Snapshot> {
        let mut snap = Snapshot::default();
        // Step 1: check alive / dongle response
        let alive_req = feature_buf(REQ_ALIVE);
        self.dev.send_feature_report(&alive_req)?;
        let mut alive_rep = [0u8; 65];
        let _ = self.dev.get_feature_report(&mut alive_rep);

        // Step 2: recovered battery feature sequence
        self.dev.send_feature_report(&feature_buf(REQ_PREP))?;
        std::thread::sleep(Duration::from_millis(80));
        self.dev.send_feature_report(&feature_buf(REQ_READ))?;
        std::thread::sleep(Duration::from_millis(30));
        let mut rep = [0u8; 65];
        let n = self.dev.get_feature_report(&mut rep)?;
        let _ = self.dev.send_feature_report(&feature_buf(REQ_DONE));

        let (level, charging) = decode_battery_reply(&rep[..n]);
        snap.battery = level;
        snap.charging = charging;
        if level.is_none() {
            snap.notes.push(
                "Headset dongle answered, but battery level was unavailable (ensure the headset is powered on)."
                    .into(),
            );
        }
        Ok(snap)
    }
}

impl RgbDevice for TufH3 {
    fn id(&self) -> String {
        format!("tuf-h3-{}", self.serial)
    }
    fn name(&self) -> String {
        "TUF Gaming H3 Wireless".into()
    }
    fn brand(&self) -> String {
        "ASUS TUF".into()
    }
    fn transport(&self) -> Transport {
        Transport::UsbHid
    }
    fn model_key(&self) -> Option<String> {
        Some("tuf_h3".into())
    }
    fn kind(&self) -> DeviceKind {
        DeviceKind::Headset
    }
    fn capabilities(&self) -> DeviceCapabilities {
        DeviceCapabilities {
            battery: true,
            ..Default::default()
        }
    }
    fn zones(&self) -> Vec<Zone> {
        Vec::new()
    }
    fn set_leds(&mut self, _colors: &[Rgb]) -> Result<()> {
        Ok(())
    }
    fn set_effect(&mut self, _effect: Effect, _speed: Speed) -> Result<()> {
        Ok(())
    }
    fn peripheral(&mut self, action: &Action) -> Result<Snapshot> {
        match action {
            Action::Inspect => self.query_battery(),
            _ => bail!("TUF Gaming H3 Wireless supports battery status reads only"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feature_buffers_preserve_recovered_prefixes() {
        let b = feature_buf(REQ_ALIVE);
        assert_eq!(b[0], 0x00);
        assert_eq!(&b[1..13], REQ_ALIVE);
        assert!(b[13..].iter().all(|&x| x == 0));
    }

    #[test]
    fn decoder_maps_valid_buckets_and_rejects_short_replies() {
        assert_eq!(decode_battery_reply(&[0u8; 4]), (None, None));
        let mut rep = [0u8; 65];
        rep[12] = 2; // body[11] -> charging
        rep[13] = 75; // body[12] -> 75%
        assert_eq!(decode_battery_reply(&rep), (Some(75), Some(true)));
    }
}
