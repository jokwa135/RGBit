pub mod artnet;
pub mod ble_strip;
pub mod corsair;
pub mod custom_hid;
pub mod ene;
pub mod falchion;
pub mod gladius;
pub mod govee;
pub mod headset;
pub mod lamparray;
pub mod lifx;
pub mod logitech;
pub mod peripheral;
pub mod presets;
pub mod razer;
pub mod serial_strip;
pub mod vendors;
pub mod wled;
pub mod yeelight;

use crate::color::Rgb;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceKind {
    Keyboard,
    Mouse,
    Headset,
    Motherboard,
    Ram,
    Gpu,
    LightStrip,
    Fan,
    Controller,
    Accessory,
}

impl DeviceKind {
    pub fn label(self) -> &'static str {
        match self {
            DeviceKind::Keyboard => "Keyboard",
            DeviceKind::Mouse => "Mouse",
            DeviceKind::Headset => "Headset",
            DeviceKind::Motherboard => "Motherboard",
            DeviceKind::Ram => "Memory",
            DeviceKind::Gpu => "GPU",
            DeviceKind::LightStrip => "Light Strip",
            DeviceKind::Fan => "Fan",
            DeviceKind::Controller => "Controller",
            DeviceKind::Accessory => "Accessory",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Transport {
    UsbHid,
    LampArray,
    Ble,
    Lan,
    Serial,
    SmBus,
    NvApi,
    #[default]
    Custom,
}

impl Transport {
    pub fn label(self) -> &'static str {
        match self {
            Transport::UsbHid => "USB",
            Transport::LampArray => "Dynamic Lighting",
            Transport::Ble => "Bluetooth",
            Transport::Lan => "Network",
            Transport::Serial => "Serial",
            Transport::SmBus => "Motherboard",
            Transport::NvApi => "GPU",
            Transport::Custom => "Custom",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceCapabilities {
    pub direct_rgb: bool,
    pub hardware_effects: bool,
    pub colour_order: bool,
    pub per_key: bool,
    pub key_remap: bool,
    pub mouse_buttons: bool,
    pub mouse_dpi: bool,
    pub battery: bool,
    pub native_lighting: bool,
    pub custom_wired: bool,
    pub identify_blink: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Zone {
    pub name: String,
    pub leds: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RgbHeader {
    pub number: usize,
    /// One RGB control slot, regardless of how many lights are attached.
    pub led_index: usize,
}

/// Effects every device can run in its own hardware (smooth, no CPU use).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Effect {
    Off,
    Static(Rgb),
    Breathing(Rgb),
    Spectrum,
    Wave,
    /// Software effects (taken from the light strip's built-in set): RGBit animates
    /// them frame by frame on every device, so they stay in step everywhere.
    Strobe(Rgb),
    Jump,
    Fade,
    StarryNight(Rgb),
    Comet(Rgb),
    FlashDash(Rgb),
}

impl Effect {
    /// The colour a device shows when it can only hold one still colour.
    pub fn still_color(self) -> Rgb {
        match self {
            Effect::Static(c)
            | Effect::Breathing(c)
            | Effect::Strobe(c)
            | Effect::StarryNight(c)
            | Effect::Comet(c)
            | Effect::FlashDash(c) => c,
            Effect::Off => Rgb::BLACK,
            Effect::Spectrum | Effect::Wave | Effect::Jump | Effect::Fade => Rgb::new(255, 0, 0),
        }
    }
}

/// Effect speed, 0 = slowest .. 4 = fastest. Each driver maps it to its own scale.
pub type Speed = u8;

/// How a strip's controller wires its red, green and blue channels. Cheap
/// controllers often swap them; the user picks the order that shows true colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColourOrder {
    #[default]
    Rgb,
    Rbg,
    Grb,
    Gbr,
    Brg,
    Bgr,
}

impl ColourOrder {
    pub const ALL: [ColourOrder; 6] = [
        ColourOrder::Rgb,
        ColourOrder::Rbg,
        ColourOrder::Grb,
        ColourOrder::Gbr,
        ColourOrder::Brg,
        ColourOrder::Bgr,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ColourOrder::Rgb => "RGB",
            ColourOrder::Rbg => "RBG",
            ColourOrder::Grb => "GRB",
            ColourOrder::Gbr => "GBR",
            ColourOrder::Brg => "BRG",
            ColourOrder::Bgr => "BGR",
        }
    }

    /// The three bytes to send so the strip shows `c`.
    pub fn bytes(self, c: Rgb) -> [u8; 3] {
        match self {
            ColourOrder::Rgb => [c.r, c.g, c.b],
            ColourOrder::Rbg => [c.r, c.b, c.g],
            ColourOrder::Grb => [c.g, c.r, c.b],
            ColourOrder::Gbr => [c.g, c.b, c.r],
            ColourOrder::Brg => [c.b, c.r, c.g],
            ColourOrder::Bgr => [c.b, c.g, c.r],
        }
    }
}

pub trait RgbDevice: Send {
    fn peripheral(&mut self, _action: &peripheral::Action) -> anyhow::Result<peripheral::Snapshot> {
        anyhow::bail!("Peripheral controls are not supported by this device")
    }
    /// Stable id used in the config file (survives restarts).
    fn id(&self) -> String;
    fn name(&self) -> String;
    fn brand(&self) -> String {
        vendors::infer_brand_from_name(&self.name())
    }
    fn transport(&self) -> Transport {
        Transport::Custom
    }
    /// Optional known hardware visual/layout key (e.g. "falchion_ace", "gladius3", "tuf_h3").
    fn model_key(&self) -> Option<String> {
        None
    }
    fn kind(&self) -> DeviceKind;
    fn capabilities(&self) -> DeviceCapabilities {
        DeviceCapabilities {
            direct_rgb: self.led_count() > 0,
            hardware_effects: false,
            colour_order: self.supports_colour_order(),
            identify_blink: self.led_count() > 0,
            ..Default::default()
        }
    }
    fn zones(&self) -> Vec<Zone>;
    fn rgb_headers(&self) -> Vec<RgbHeader> {
        Vec::new()
    }
    fn led_count(&self) -> usize {
        self.zones().iter().map(|z| z.leds).sum()
    }
    /// Show exactly these colours (one per LED, zones concatenated in order).
    fn set_leds(&mut self, colors: &[Rgb]) -> anyhow::Result<()>;
    /// Hand control to the device's built-in effect.
    fn set_effect(&mut self, effect: Effect, speed: Speed) -> anyhow::Result<()>;
    fn supports_colour_order(&self) -> bool {
        false
    }
    fn set_colour_order(&mut self, _order: ColourOrder) {}
    /// Horizontal position of each LED, 0.0..1.0, for wave effects.
    fn led_positions(&self) -> Vec<f32> {
        let n = self.led_count().max(1);
        (0..n).map(|i| i as f32 / n as f32).collect()
    }
    /// Per-LED colour correction keyed by LED code (only keyboards with per-key direct mode use it).
    fn set_gains(&mut self, _gains: &std::collections::BTreeMap<u8, crate::color::Gain>) {}
    /// Flash the device briefly so the user can physically identify it.
    fn identify(&mut self) -> anyhow::Result<()> {
        let n = self.led_count();
        if n == 0 {
            return Ok(());
        }
        for c in [Rgb::WHITE, Rgb::new(230, 0, 46), Rgb::WHITE, Rgb::new(0, 180, 255)] {
            self.set_leds(&vec![c; n])?;
            std::thread::sleep(Duration::from_millis(160));
        }
        Ok(())
    }
}
