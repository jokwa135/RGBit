//! ASUS ROG Gladius III Wireless via its 2.4 GHz dongle (USB 0B05:197F).
//! Protocol from OpenRGB AsusAuraMouseController (interface 0, usage page FF01).
//! This mouse has no direct mode: each zone gets a static colour.

use super::{DeviceCapabilities, DeviceKind, Effect, RgbDevice, Speed, Transport, Zone};
use crate::color::Rgb;
use anyhow::{anyhow, Result};

pub const VID: u16 = 0x0B05;
pub const PID: u16 = 0x197F;

const ZONES: [(u8, &str); 3] = [(0, "Logo"), (1, "Scroll wheel"), (2, "Underglow")];
const ZONE_ALL: u8 = 3;

const MODE_STATIC: u8 = 0;
const MODE_BREATHING: u8 = 1;
const MODE_SPECTRUM: u8 = 2;
const MODE_WAVE: u8 = 3;

pub struct Gladius {
    dev: hidapi::HidDevice,
    serial: String,
    identity: String,
}

impl Gladius {
    pub fn open(api: &hidapi::HidApi) -> Result<Self> {
        let mut matches = api.device_list().filter(|d| {
            d.vendor_id() == VID
                && d.product_id() == PID
                && d.interface_number() == 0
                && d.usage_page() == 0xFF01
        });
        let info = matches
            .next()
            .ok_or_else(|| anyhow!("Gladius III dongle not found"))?;
        anyhow::ensure!(
            matches.next().is_none(),
            "Multiple matching Gladius dongles; refusing to choose"
        );
        let dev = info.open_device(api)?;
        let serial = info.serial_number().unwrap_or("").to_string();
        let identity = format!("0B05:197F|{}|{}", info.path().to_string_lossy(), serial);
        Ok(Self {
            dev,
            serial,
            identity,
        })
    }

    /// 51 28 zone 00 mode brightness r g b dir random speed
    fn update(&self, zone: u8, mode: u8, c: Rgb, speed: u8) -> Result<()> {
        let mut buf = [0u8; 65];
        let mut flush = [0u8; 65];
        while matches!(self.dev.read_timeout(&mut flush, 0), Ok(n) if n > 0) {}
        buf[1..13].copy_from_slice(&[
            0x51, 0x28, zone, 0x00, mode, 100, c.r, c.g, c.b, 0, 0, speed,
        ]);
        self.dev.write(&buf)?;
        // Wait for the dongle's ack (same as OpenRGB) so packets don't pile up.
        let _ = self.dev.read_timeout(&mut flush, 10);
        Ok(())
    }
}

/// Mouse speed scale: 255 = slowest .. 1 = fastest.
fn mouse_speed(s: Speed) -> u8 {
    [220, 160, 100, 50, 10][s.min(4) as usize]
}

impl RgbDevice for Gladius {
    fn peripheral(
        &mut self,
        action: &super::peripheral::Action,
    ) -> Result<super::peripheral::Snapshot> {
        use super::peripheral::{self, Action};
        let backups = crate::bus::pawnio::app_dir().join("mouse-binding-backups");
        if matches!(
            action,
            Action::MouseBindingChecked { .. } | Action::RestorePrevious { .. }
        ) {
            return crate::mouse_thumb::edit_binding(
                &self.identity,
                &backups,
                action,
                |p, prefix, min_len| peripheral::exchange(&self.dev, p, prefix, min_len, false),
            );
        }
        anyhow::ensure!(
            !matches!(action, Action::MouseBinding { .. }),
            "Use the guarded mouse button editor"
        );
        let mut snapshot = peripheral::execute(&self.dev, false, action)?;
        snapshot.restore_available =
            crate::mouse_thumb::can_restore(&backups, &self.identity, &snapshot);
        Ok(snapshot)
    }
    fn id(&self) -> String {
        format!("gladius3-{}", self.serial)
    }
    fn name(&self) -> String {
        "ROG Gladius III Wireless".into()
    }
    fn brand(&self) -> String {
        "ASUS ROG".into()
    }
    fn transport(&self) -> Transport {
        Transport::UsbHid
    }
    fn model_key(&self) -> Option<String> {
        Some("gladius3".into())
    }
    fn kind(&self) -> DeviceKind {
        DeviceKind::Mouse
    }
    fn capabilities(&self) -> DeviceCapabilities {
        DeviceCapabilities {
            direct_rgb: true,
            hardware_effects: true,
            mouse_buttons: true,
            mouse_dpi: true,
            battery: true,
            native_lighting: true,
            identify_blink: true,
            ..Default::default()
        }
    }
    fn zones(&self) -> Vec<Zone> {
        ZONES
            .iter()
            .map(|(_, n)| Zone {
                name: (*n).into(),
                leds: 1,
            })
            .collect()
    }

    fn set_leds(&mut self, colors: &[Rgb]) -> Result<()> {
        // One radio packet instead of three when every zone shows the same colour.
        if let Some(first) = colors.first() {
            if colors.iter().take(ZONES.len()).all(|c| c == first) {
                return self.update(ZONE_ALL, MODE_STATIC, *first, 0);
            }
        }
        for ((zone, _), c) in ZONES.iter().zip(colors) {
            self.update(*zone, MODE_STATIC, *c, 0)?;
        }
        Ok(())
    }

    fn set_effect(&mut self, effect: Effect, speed: Speed) -> Result<()> {
        let sp = mouse_speed(speed);
        match effect {
            Effect::Off => self.update(ZONE_ALL, MODE_STATIC, Rgb::BLACK, 0),
            Effect::Static(c) => self.update(ZONE_ALL, MODE_STATIC, c, 0),
            Effect::Breathing(c) => self.update(ZONE_ALL, MODE_BREATHING, c, sp),
            Effect::Spectrum => self.update(ZONE_ALL, MODE_SPECTRUM, Rgb::BLACK, sp),
            Effect::Wave => self.update(ZONE_ALL, MODE_WAVE, Rgb::BLACK, sp),
            other @ (Effect::Strobe(_)
            | Effect::Jump
            | Effect::Fade
            | Effect::StarryNight(_)
            | Effect::Comet(_)
            | Effect::FlashDash(_)) => {
                self.update(ZONE_ALL, MODE_STATIC, other.still_color(), 0)
            }
        }
    }
}
