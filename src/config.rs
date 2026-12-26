//! Settings saved next to the exe (config.json), so nothing lands on C:.

use crate::color::{Gain, Rgb};
use crate::devices::ble_strip::BleVariant;
use crate::devices::{ColourOrder, DeviceKind, Effect, RgbHeader, Speed};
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
        Self {
            effect: Effect::Static(Rgb::new(0, 120, 255)),
            speed: 2,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeviceSettings {
    /// Follow the "All devices" lighting.
    pub synced: bool,
    pub lighting: Lighting,
    /// Custom per-LED colours (keyboard per-key painting, per-zone colours).
    pub leds: Option<Vec<Rgb>>,
    #[serde(default = "full_level", skip_serializing_if = "is_full_level")]
    pub brightness: f32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rgb_headers: BTreeMap<usize, HeaderSettings>,
    /// Channel wiring for strips whose controller swaps red, green and blue.
    #[serde(default, skip_serializing_if = "is_default_order")]
    pub colour_order: ColourOrder,
}

fn is_default_order(order: &ColourOrder) -> bool {
    *order == ColourOrder::default()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HeaderSettings {
    pub name: String,
    pub synced: bool,
    pub lighting: Lighting,
}

impl Default for DeviceSettings {
    fn default() -> Self {
        Self {
            synced: true,
            lighting: Lighting::default(),
            leds: None,
            brightness: 1.0,
            rgb_headers: BTreeMap::new(),
            colour_order: ColourOrder::default(),
        }
    }
}

impl DeviceSettings {
    /// Preserve the old whole-board settings until a header is edited separately.
    pub fn init_rgb_headers(&mut self, headers: &[RgbHeader]) {
        for header in headers {
            let lighting = match self.leds.as_ref().and_then(|leds| leds.get(header.led_index)) {
                Some(&color) => Lighting {
                    effect: Effect::Static(color),
                    speed: self.lighting.speed,
                },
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

/// User-editable display and visibility overrides for any detected or wired device.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceOverride {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brand: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<DeviceKind>,
    /// Optional visual silhouette / render override ("auto", "minimal", "keyboard", "mouse", ...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visual: Option<String>,
    /// Optional user-uploaded peripheral image filename stored in device-images/.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
}

fn is_false(v: &bool) -> bool {
    !*v
}

/// Protocol specification for a user-wired device saved in config.json.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "protocol")]
pub enum CustomProtocol {
    Wled {
        host: String,
        #[serde(default = "default_wled_port")]
        port: u16,
        #[serde(default = "default_strip_leds")]
        leds: usize,
    },
    GoveeLan {
        host: String,
        #[serde(default = "default_govee_port")]
        port: u16,
    },
    LifxLan {
        host: String,
        #[serde(default = "default_lifx_port")]
        port: u16,
    },
    YeelightLan {
        host: String,
        #[serde(default = "default_yeelight_port")]
        port: u16,
    },
    ArtNet {
        host: String,
        #[serde(default = "default_artnet_port")]
        port: u16,
        #[serde(default)]
        universe: u16,
        #[serde(default = "default_dmx_start")]
        start_channel: u16,
        #[serde(default = "default_strip_leds")]
        leds: usize,
    },
    Sacn {
        #[serde(default)]
        host: String,
        #[serde(default = "default_sacn_port")]
        port: u16,
        #[serde(default = "default_sacn_universe")]
        universe: u16,
        #[serde(default = "default_dmx_start")]
        start_channel: u16,
        #[serde(default = "default_strip_leds")]
        leds: usize,
    },
    BleStrip {
        /// Hex Bluetooth address (e.g. "A4:C1:38:11:22:33" or "A4C138112233").
        address: String,
        ble_name: String,
        #[serde(default)]
        variant: BleVariant,
    },
    SerialAdalight {
        port: String,
        #[serde(default = "default_baud")]
        baud: u32,
        #[serde(default = "default_strip_leds")]
        leds: usize,
    },
    HidTemplate {
        vid: u16,
        pid: u16,
        #[serde(default)]
        usage_page: u16,
        #[serde(default = "default_interface")]
        interface: i32,
        #[serde(default)]
        report_id: u8,
        #[serde(default = "default_report_size")]
        report_size: usize,
        /// Space-separated hex bytes with `{r}`, `{g}`, `{b}` placeholders.
        packet_template: String,
        #[serde(default)]
        use_feature_report: bool,
        #[serde(default = "default_one_led")]
        leds: usize,
    },
}

fn default_wled_port() -> u16 {
    4048
}
fn default_govee_port() -> u16 {
    4003
}
fn default_lifx_port() -> u16 {
    56700
}
fn default_yeelight_port() -> u16 {
    55443
}
fn default_artnet_port() -> u16 {
    6454
}
fn default_sacn_port() -> u16 {
    5568
}
fn default_sacn_universe() -> u16 {
    1
}
fn default_dmx_start() -> u16 {
    1
}
fn default_baud() -> u32 {
    115_200
}
fn default_strip_leds() -> usize {
    30
}
fn default_interface() -> i32 {
    -1
}
fn default_report_size() -> usize {
    64
}
fn default_one_led() -> usize {
    1
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomDeviceSpec {
    pub id: String,
    pub name: String,
    #[serde(default = "default_brand")]
    pub brand: String,
    pub kind: DeviceKind,
    #[serde(default)]
    pub colour_order: ColourOrder,
    pub protocol: CustomProtocol,
}

fn default_brand() -> String {
    "Custom".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub global: Lighting,
    pub devices: BTreeMap<String, DeviceSettings>,
    #[serde(default = "full_level", skip_serializing_if = "is_full_level")]
    pub brightness: f32,
}

fn full_level() -> f32 {
    1.0
}
fn is_full_level(value: &f32) -> bool {
    *value == 1.0
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            global: Lighting::default(),
            devices: BTreeMap::new(),
            brightness: 1.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    #[serde(skip)]
    pub load_error: Option<String>,
    pub active_profile: String,
    pub profiles: BTreeMap<String, Profile>,
    /// Per-key colour correction for the keyboard, by LED code.
    pub keyboard_gains: BTreeMap<u8, Gain>,
    pub start_minimized: bool,
    /// Launch paths only. Registration requires an explicit action each run.
    pub launch_apps: [String; 4],
    pub reduce_motion: bool,
    /// Commercial Dark Mode (true) or Light Mode (false).
    #[serde(default = "default_true")]
    pub dark_mode: bool,
    /// Display brand badges and vendor marks on device cards and headers.
    #[serde(default = "default_true")]
    pub show_brands: bool,
    /// Display peripheral visuals (product renders / vector hardware silhouettes) vs compact tiles.
    #[serde(default = "default_true")]
    pub show_peripheral_visuals: bool,
    /// User display overrides (rename, brand, category, visual style, hidden) keyed by device id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub device_overrides: BTreeMap<String, DeviceOverride>,
    /// User-wired devices (WLED, Govee LAN, BLE strips, Serial Adalight, Custom USB HID).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_devices: Vec<CustomDeviceSpec>,
    /// Fan header index -> mode. Missing = BIOS control.
    pub fan_modes: BTreeMap<u8, crate::fans::FanMode>,
    /// Optional user-defined fan channel names (keyed by "board:0", "gpu:1", etc.).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fan_names: BTreeMap<String, String>,
    /// GPU cooler ID -> mode. Missing = VBIOS Auto.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub gpu_fan_modes: BTreeMap<u32, crate::fans::FanMode>,
    /// Overall keyboard brightness 0.1..1.0 (applied with the per-key correction).
    pub keyboard_brightness: f32,
    /// Recorded remote buttons for the IR LED on the sound card.
    pub ir_buttons: Vec<LegacyIrButton>,
    pub ir_output: String,
    pub ir_input: String,
    /// Button pressed automatically with "Lights off" (e.g. the hub's power button).
    pub ir_off_button: Option<String>,
    /// Named macros shared across onboard flash keyboards and the in-process mouse runner.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub macros: Vec<SavedMacro>,
    /// Mouse button slot (1..=7) -> SavedMacro.id, triggered via F14..=F20.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub mouse_macro_binds: BTreeMap<u8, String>,
    /// Optional human-readable labels for customized keys (remap code -> label).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub keyboard_key_labels: BTreeMap<u8, String>,
    /// Thermal live-sync sensor source ("cpu" or "gpu").
    #[serde(default = "default_temp_source")]
    pub live_temp_source: String,
    #[serde(default = "default_live_low")]
    pub live_low: f32,
    #[serde(default = "default_live_high")]
    pub live_high: f32,
}

fn default_temp_source() -> String {
    "cpu".into()
}
fn default_live_low() -> f32 {
    40.0
}
fn default_live_high() -> f32 {
    80.0
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedMacro {
    pub id: String,
    pub name: String,
    pub steps: Vec<crate::devices::peripheral::MacroStep>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LegacyIrButton {
    pub name: String,
    pub timings: Vec<u32>,
}

fn default_true() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        let mut profiles = BTreeMap::new();
        profiles.insert("Default".into(), Profile::default());
        Self {
            active_profile: "Default".into(),
            load_error: None,
            profiles,
            keyboard_gains: BTreeMap::new(),
            start_minimized: false,
            launch_apps: Default::default(),
            reduce_motion: false,
            dark_mode: true,
            show_brands: true,
            show_peripheral_visuals: true,
            device_overrides: BTreeMap::new(),
            custom_devices: Vec::new(),
            fan_modes: BTreeMap::new(),
            fan_names: BTreeMap::new(),
            gpu_fan_modes: BTreeMap::new(),
            keyboard_brightness: 1.0,
            ir_buttons: Vec::new(),
            ir_output: String::new(),
            ir_input: String::new(),
            ir_off_button: None,
            macros: Vec::new(),
            mouse_macro_binds: BTreeMap::new(),
            keyboard_key_labels: BTreeMap::new(),
            live_temp_source: default_temp_source(),
            live_low: default_live_low(),
            live_high: default_live_high(),
        }
    }
}

impl Config {
    pub fn path() -> PathBuf {
        if let Some(path) = std::env::var_os("RGBIT_CONFIG") {
            return PathBuf::from(path);
        }
        crate::bus::pawnio::data_dir().join("config.json")
    }

    pub fn load() -> Self {
        let mut cfg: Self = match std::fs::read_to_string(Self::path()) {
            Ok(text) => match serde_json::from_str(&text) {
                Ok(cfg) => cfg,
                Err(e) => Self {
                    load_error: Some(format!(
                        "Could not read config.json: {e}. The original file is preserved; saving is disabled."
                    )),
                    ..Self::default()
                },
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => Self {
                load_error: Some(format!("Could not open config.json: {e}")),
                ..Self::default()
            },
        };
        if cfg.profiles.is_empty() {
            cfg.profiles.insert("Default".into(), Profile::default());
        }
        if !cfg.profiles.contains_key(&cfg.active_profile) {
            cfg.active_profile = cfg
                .profiles
                .keys()
                .next()
                .cloned()
                .unwrap_or_else(|| "Default".into());
        }
        for p in cfg.profiles.values_mut() {
            p.brightness = if p.brightness.is_finite() {
                p.brightness.clamp(0.0, 1.0)
            } else {
                1.0
            };
            for s in p.devices.values_mut() {
                s.brightness = if s.brightness.is_finite() {
                    s.brightness.clamp(0.0, 1.0)
                } else {
                    1.0
                };
            }
        }
        cfg
    }

    pub fn save(&self) {
        if let Err(e) = self.try_save() {
            crate::engine::log_line(&format!("Could not save settings: {e}"));
        }
    }

    pub fn try_save(&self) -> std::io::Result<()> {
        if let Some(error) = &self.load_error {
            return Err(std::io::Error::other(error.clone()));
        }
        let path = Self::path();
        let pending = path.with_extension("json.pending");
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&pending, serde_json::to_vec_pretty(self)?)?;
        if path.exists() {
            std::fs::copy(&path, path.with_extension("json.backup"))?;
        }
        std::fs::rename(pending, path)
    }

    pub fn profile(&self) -> &Profile {
        self.profiles
            .get(&self.active_profile)
            .or_else(|| self.profiles.values().next())
            .expect("a profile")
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
    fn brightness_defaults_preserve_legacy_profiles_and_custom_levels_roundtrip() {
        let legacy = serde_json::json!({"global":{"effect":"Spectrum","speed":2},"devices":{"board":{"synced":true,"lighting":{"effect":"Off","speed":0},"leds":null}}});
        let mut profile: Profile = serde_json::from_value(legacy).unwrap();
        assert_eq!(profile.brightness, 1.0);
        assert_eq!(profile.devices["board"].brightness, 1.0);
        profile.brightness = 0.75;
        profile.devices.get_mut("board").unwrap().brightness = 0.6;
        let saved = serde_json::to_string(&profile).unwrap();
        let loaded: Profile = serde_json::from_str(&saved).unwrap();
        assert_eq!(loaded.brightness, 0.75);
        assert_eq!(loaded.devices["board"].brightness, 0.6);
        assert_eq!(DeviceSettings::default().brightness, 1.0);
    }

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
        }))
        .unwrap();
        let headers = [
            RgbHeader {
                number: 1,
                led_index: 3,
            },
            RgbHeader {
                number: 2,
                led_index: 4,
            },
        ];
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
            leds: Some(vec![
                Rgb::WHITE,
                Rgb::WHITE,
                Rgb::WHITE,
                Rgb::new(255, 0, 0),
                Rgb::new(0, 0, 255),
            ]),
            ..Default::default()
        };
        settings.init_rgb_headers(&[
            RgbHeader {
                number: 1,
                led_index: 3,
            },
            RgbHeader {
                number: 2,
                led_index: 4,
            },
        ]);
        assert_eq!(
            settings.rgb_headers[&1].lighting.effect,
            Effect::Static(Rgb::new(255, 0, 0))
        );
        assert_eq!(
            settings.rgb_headers[&2].lighting.effect,
            Effect::Static(Rgb::new(0, 0, 255))
        );
    }

    #[test]
    fn saved_macros_and_mouse_macro_binds_roundtrip_and_default_for_legacy_configs() {
        let legacy: Config = serde_json::from_str(r#"{"active_profile":"Default"}"#).unwrap();
        assert!(legacy.macros.is_empty());
        assert!(legacy.mouse_macro_binds.is_empty());
        assert!(legacy.show_brands);
        assert!(legacy.show_peripheral_visuals);
        assert!(legacy.custom_devices.is_empty());
        assert!(legacy.keyboard_gains.is_empty());

        let mut cfg = Config::default();
        cfg.macros.push(SavedMacro {
            id: "m1".into(),
            name: "Copy & Paste".into(),
            steps: vec![
                crate::devices::peripheral::MacroStep { key: 0x3a, press: true, delay_ms: 15 },
                crate::devices::peripheral::MacroStep { key: 0x30, press: true, delay_ms: 20 },
                crate::devices::peripheral::MacroStep { key: 0x30, press: false, delay_ms: 15 },
                crate::devices::peripheral::MacroStep { key: 0x3a, press: false, delay_ms: 0 },
            ],
        });
        cfg.mouse_macro_binds.insert(4, "m1".into());
        cfg.custom_devices.push(CustomDeviceSpec {
            id: "custom-wled-1".into(),
            name: "Desk Strip".into(),
            brand: "WLED".into(),
            kind: DeviceKind::LightStrip,
            colour_order: ColourOrder::Grb,
            protocol: CustomProtocol::Wled {
                host: "192.168.1.42".into(),
                port: 4048,
                leds: 60,
            },
        });
        cfg.device_overrides.insert(
            "custom-wled-1".into(),
            DeviceOverride {
                name: Some("Backlight".into()),
                brand: Some("WLED".into()),
                kind: Some(DeviceKind::LightStrip),
                visual: Some("strip".into()),
                image: None,
                hidden: false,
            },
        );
        let json = serde_json::to_string(&cfg).unwrap();
        let loaded: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.macros, cfg.macros);
        assert_eq!(loaded.mouse_macro_binds.get(&4).map(String::as_str), Some("m1"));
        assert_eq!(loaded.custom_devices, cfg.custom_devices);
        assert_eq!(loaded.device_overrides, cfg.device_overrides);
    }
}
