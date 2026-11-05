pub mod ene;
pub mod falchion;
pub mod gladius;

use crate::color::Rgb;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceKind {
    Keyboard,
    Mouse,
    Motherboard,
    Ram,
    Gpu,
}

#[derive(Clone, Debug)]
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
}

/// Effect speed, 0 = slowest .. 4 = fastest. Each driver maps it to its own scale.
pub type Speed = u8;

pub trait RgbDevice: Send {
    /// Stable id used in the config file (survives restarts).
    fn id(&self) -> String;
    fn name(&self) -> String;
    fn kind(&self) -> DeviceKind;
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
    /// Horizontal position of each LED, 0.0..1.0, for wave effects.
    fn led_positions(&self) -> Vec<f32> {
        let n = self.led_count().max(1);
        (0..n).map(|i| i as f32 / n as f32).collect()
    }
    /// Per-LED colour correction keyed by LED code (only the keyboard uses it).
    fn set_gains(&mut self, _gains: &std::collections::BTreeMap<u8, crate::color::Gain>) {}
}
