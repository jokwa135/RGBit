//! ASUS ROG Gladius III Wireless via its 2.4 GHz dongle (USB 0B05:197F).
//! Protocol from OpenRGB AsusAuraMouseController (interface 0, usage page FF01).
//! This mouse has no direct mode: each zone gets a static colour.

use super::{DeviceKind, Effect, RgbDevice, Speed, Zone};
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
}

impl Gladius {
    pub fn open(api: &hidapi::HidApi) -> Result<Self> {
        let info = api
            .device_list()
            .find(|d| {
                d.vendor_id() == VID
                    && d.product_id() == PID
                    && d.interface_number() == 0
                    && d.usage_page() == 0xFF01
            })
            .ok_or_else(|| anyhow!("Gladius III dongle not found"))?;
        let dev = info.open_device(api)?;
        let serial = info.serial_number().unwrap_or("").to_string();
        Ok(Self { dev, serial })
    }

    /// 51 28 zone 00 mode brightness r g b dir random speed
    fn update(&self, zone: u8, mode: u8, c: Rgb, speed: u8) -> Result<()> {
        let mut buf = [0u8; 65];
        let mut flush = [0u8; 65];
        while matches!(self.dev.read_timeout(&mut flush, 0), Ok(n) if n > 0) {}
        buf[1..13].copy_from_slice(&[0x51, 0x28, zone, 0x00, mode, 100, c.r, c.g, c.b, 0, 0, speed]);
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
    fn id(&self) -> String {
        format!("gladius3-{}", self.serial)
    }
    fn name(&self) -> String {
        "ROG Gladius III Wireless".into()
    }
    fn kind(&self) -> DeviceKind {
        DeviceKind::Mouse
    }
    fn zones(&self) -> Vec<Zone> {
        ZONES.iter().map(|(_, n)| Zone { name: (*n).into(), leds: 1 }).collect()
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
        }
    }
}
