//! Settings saved next to the exe (config.json), so nothing lands on C:.

use crate::color::{Gain, Rgb};
use crate::devices::{Effect, RgbHeader, Speed};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lighting {
    pub effect: Effect,
    pub speed: Speed,
}

impl Default for Lighting {
    fn default() -> Self {
        Self { effect: Effect::Static(Rgb::new(0, 120, 255)), speed: 2 }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DeviceSettings {
    /// Follow the "All devices" lighting.
    pub synced: bool,
    pub lighting: Lighting,
    /// Custom per-LED colours (keyboard per-key painting, per-zone colours).
    pub leds: Option<Vec<Rgb>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rgb_headers: BTreeMap<usize, HeaderSettings>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HeaderSettings {
    pub name: String,
    pub synced: bool,
    pub lighting: Lighting,
}

impl DeviceSettings {
    /// Preserve the old whole-board settings until a header is edited separately.
    pub fn init_rgb_headers(&mut self, headers: &[RgbHeader]) {
        for header in headers {
            let lighting = match self.leds.as_ref().and_then(|leds| leds.get(header.led_index)) {
                Some(&color) => Lighting { effect: Effect::Static(color), speed: self.lighting.speed },
                None => self.lighting.clone(),
            };
            self.rgb_headers.entry(header.number).or_insert(HeaderSettings {
                name: String::new(),
                synced: self.synced,
                lighting,
            });
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub global: Lighting,
    pub devices: BTreeMap<String, DeviceSettings>,
}

impl Default for Profile {
    fn default() -> Self {
        Self { global: Lighting::default(), devices: BTreeMap::new() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub active_profile: String,
    pub profiles: BTreeMap<String, Profile>,
    /// Per-key colour correction for the keyboard, by LED code.
    pub keyboard_gains: BTreeMap<u8, Gain>,
    pub start_minimized: bool,
    /// Fan header index -> mode. Missing = BIOS control.
    pub fan_modes: BTreeMap<u8, crate::fans::FanMode>,
    /// Overall keyboard brightness 0.1..1.0 (applied with the per-key correction).
    pub keyboard_brightness: f32,
    /// Recorded remote buttons for the IR LED on the sound card.
    pub ir_buttons: Vec<crate::ir::IrButton>,
    pub ir_output: String,
    pub ir_input: String,
    /// Button pressed automatically with "Lights off" (e.g. the hub's power button).
    pub ir_off_button: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        let mut profiles = BTreeMap::new();
        profiles.insert("Default".into(), Profile::default());
        let mut keyboard_gains = BTreeMap::new();
        // Keys 1, 3 and = have weak blue LEDs: start with red/green pulled down a little.
        for code in [0x08u8, 0x18, 0x60] {
            keyboard_gains.insert(code, Gain { r: 0.85, g: 0.85, b: 1.0 });
        }
        Self {
            active_profile: "Default".into(),
            profiles,
            keyboard_gains,
            start_minimized: false,
            fan_modes: BTreeMap::new(),
            keyboard_brightness: 1.0,
            ir_buttons: Vec::new(),
            ir_output: String::new(),
            ir_input: String::new(),
            ir_off_button: None,
        }
    }
}

impl Config {
    pub fn path() -> PathBuf {
        crate::bus::pawnio::app_dir().join("config.json")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(Self::path(), s);
        }
    }

    pub fn profile(&self) -> &Profile {
        self.profiles.get(&self.active_profile).or_else(|| self.profiles.values().next()).expect("a profile")
    }

    pub fn profile_mut(&mut self) -> &mut Profile {
        let name = self.active_profile.clone();
        self.profiles.entry(name).or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_header_names_and_settings_survive_a_profile_roundtrip() {
        let mut profile = serde_json::to_value(Profile::default()).unwrap();
        profile["devices"]["ene-piix4port1-4e"] = serde_json::json!({
            "synced": true,
            "lighting": { "effect": "Off", "speed": 2 },
            "leds": null,
            "rgb_headers": {
                "1": {
                    "name": "Case fans",
                    "synced": false,
                    "lighting": { "effect": { "Static": { "r": 255, "g": 0, "b": 0 } }, "speed": 3 }
                },
                "2": { "name": "LED strip", "synced": true, "lighting": { "effect": "Spectrum", "speed": 1 } }
            }
        });
        let loaded: Profile = serde_json::from_value(profile.clone()).unwrap();
        assert_eq!(serde_json::to_value(loaded).unwrap(), profile);
    }

    #[test]
    fn old_board_settings_are_inherited_without_changing_existing_header_settings() {
        let mut settings: DeviceSettings = serde_json::from_value(serde_json::json!({
            "synced": false,
            "lighting": { "effect": "Spectrum", "speed": 4 },
            "leds": null
        })).unwrap();
        let headers = [RgbHeader { number: 1, led_index: 3 }, RgbHeader { number: 2, led_index: 4 }];
        settings.init_rgb_headers(&headers);
        assert!(!settings.rgb_headers[&1].synced);
        assert_eq!(settings.rgb_headers[&1].lighting.effect, Effect::Spectrum);
        assert_eq!(settings.rgb_headers[&1].lighting.speed, 4);
        settings.rgb_headers.get_mut(&1).unwrap().name = "Case fans".into();
        settings.rgb_headers.get_mut(&1).unwrap().lighting.effect = Effect::Off;
        settings.lighting.effect = Effect::Static(Rgb::WHITE);
        settings.init_rgb_headers(&headers);
        assert_eq!(settings.rgb_headers[&1].name, "Case fans");
        assert_eq!(settings.rgb_headers[&1].lighting.effect, Effect::Off);
        assert_eq!(settings.rgb_headers[&2].lighting.effect, Effect::Spectrum);
    }

    #[test]
    fn old_per_led_board_colors_are_preserved_for_each_header() {
        let mut settings = DeviceSettings {
            leds: Some(vec![Rgb::WHITE, Rgb::WHITE, Rgb::WHITE, Rgb::new(255, 0, 0), Rgb::new(0, 0, 255)]),
            ..Default::default()
        };
        settings.init_rgb_headers(&[RgbHeader { number: 1, led_index: 3 }, RgbHeader { number: 2, led_index: 4 }]);
        assert_eq!(settings.rgb_headers[&1].lighting.effect, Effect::Static(Rgb::new(255, 0, 0)));
        assert_eq!(settings.rgb_headers[&2].lighting.effect, Effect::Static(Rgb::new(0, 0, 255)));
    }
}
