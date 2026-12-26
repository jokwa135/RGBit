//! Curated one-click wiring presets and shareable custom-device bundle export/import.

use super::custom_hid::parse_template;
use super::{ColourOrder, DeviceKind};
use crate::config::{CustomDeviceSpec, CustomProtocol};
use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const BUNDLE_SCHEMA_VERSION: u32 = 1;
pub const MAX_BUNDLE_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WiringPreset {
    pub id: String,
    pub label: String,
    pub brand: String,
    pub kind: DeviceKind,
    pub protocol: String,
    pub vid: Option<u16>,
    pub pid: Option<u16>,
    pub usage_page: u16,
    pub interface: i32,
    pub report_id: u8,
    pub report_size: usize,
    pub use_feature_report: bool,
    pub packet_template: String,
    pub leds: usize,
    pub default_port: u16,
    pub default_baud: u32,
    pub colour_order: ColourOrder,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomDeviceBundle {
    pub schema_version: u32,
    pub devices: Vec<CustomDeviceSpec>,
}

#[allow(clippy::too_many_arguments)]
fn hid_preset(
    id: &str,
    label: &str,
    brand: &str,
    kind: DeviceKind,
    vid: Option<u16>,
    pid: Option<u16>,
    usage_page: u16,
    interface: i32,
    report_id: u8,
    report_size: usize,
    use_feature_report: bool,
    packet_template: &str,
    leds: usize,
) -> WiringPreset {
    WiringPreset {
        id: id.into(),
        label: label.into(),
        brand: brand.into(),
        kind,
        protocol: "hid".into(),
        vid,
        pid,
        usage_page,
        interface,
        report_id,
        report_size,
        use_feature_report,
        packet_template: packet_template.into(),
        leds,
        default_port: 0,
        default_baud: 0,
        colour_order: ColourOrder::Rgb,
    }
}

#[allow(clippy::too_many_arguments)]
fn transport_preset(
    id: &str,
    label: &str,
    brand: &str,
    kind: DeviceKind,
    protocol: &str,
    leds: usize,
    default_port: u16,
    default_baud: u32,
    colour_order: ColourOrder,
) -> WiringPreset {
    WiringPreset {
        id: id.into(),
        label: label.into(),
        brand: brand.into(),
        kind,
        protocol: protocol.into(),
        vid: None,
        pid: None,
        usage_page: 0,
        interface: -1,
        report_id: 0,
        report_size: 0,
        use_feature_report: false,
        packet_template: String::new(),
        leds,
        default_port,
        default_baud,
        colour_order,
    }
}

/// Curated one-click wiring catalog for USB HID peripherals, network lights, serial strips, and BLE.
pub fn builtin_presets() -> Vec<WiringPreset> {
    vec![
        hid_preset(
            "hid-generic-64",
            "Generic 64-byte USB RGB Controller",
            "Generic",
            DeviceKind::Controller,
            None,
            None,
            0,
            -1,
            0x00,
            64,
            false,
            "00 01 {r} {g} {b}",
            1,
        ),
        hid_preset(
            "hid-generic-feature-hub",
            "Generic Feature-Report USB RGB Hub",
            "Generic",
            DeviceKind::Controller,
            None,
            None,
            0xFF00,
            -1,
            0x00,
            64,
            true,
            "00 02 {r} {g} {b} {br}",
            1,
        ),
        hid_preset(
            "hid-hyperx-alloy",
            "HyperX Alloy Static HID",
            "HyperX",
            DeviceKind::Keyboard,
            Some(0x0951),
            None,
            0xFF00,
            1,
            0x00,
            64,
            true,
            "07 02 00 00 {r} {g} {b} {br}",
            1,
        ),
        hid_preset(
            "hid-hyperx-pulsefire",
            "HyperX Pulsefire Static HID",
            "HyperX",
            DeviceKind::Mouse,
            Some(0x03F0),
            None,
            0xFF00,
            1,
            0x00,
            64,
            true,
            "07 02 00 00 {r} {g} {b} {br}",
            1,
        ),
        hid_preset(
            "hid-redragon-sinowealth",
            "Redragon / Sinowealth Keyboard HID",
            "Redragon",
            DeviceKind::Keyboard,
            Some(0x0C45),
            None,
            0xFF00,
            1,
            0x04,
            64,
            true,
            "06 00 01 00 00 {r} {g} {b}",
            1,
        ),
        hid_preset(
            "hid-royal-kludge",
            "Royal Kludge / RK Keyboard HID",
            "Royal Kludge",
            DeviceKind::Keyboard,
            Some(0x248A),
            None,
            0xFF00,
            1,
            0x0A,
            64,
            true,
            "01 01 02 00 {r} {g} {b} {br}",
            1,
        ),
        hid_preset(
            "hid-steelseries-prism",
            "SteelSeries Prism Legacy HID",
            "SteelSeries",
            DeviceKind::Mouse,
            Some(0x1038),
            None,
            0xFF00,
            0,
            0x00,
            32,
            false,
            "05 00 {r} {g} {b}",
            1,
        ),
        transport_preset(
            "wled-desk-30",
            "WLED 30-LED Desk Strip",
            "WLED",
            DeviceKind::LightStrip,
            "wled",
            30,
            4048,
            0,
            ColourOrder::Rgb,
        ),
        transport_preset(
            "wled-room-60",
            "WLED 60-LED Room Strip",
            "WLED",
            DeviceKind::LightStrip,
            "wled",
            60,
            4048,
            0,
            ColourOrder::Rgb,
        ),
        transport_preset(
            "govee-lan-strip",
            "Govee LAN Light Bar / Strip",
            "Govee",
            DeviceKind::LightStrip,
            "govee",
            1,
            4003,
            0,
            ColourOrder::Rgb,
        ),
        transport_preset(
            "lifx-lan",
            "LIFX LAN Bulb / Strip",
            "LIFX",
            DeviceKind::LightStrip,
            "lifx",
            1,
            56700,
            0,
            ColourOrder::Rgb,
        ),
        transport_preset(
            "yeelight-lan",
            "Yeelight LAN Bulb / Strip",
            "Yeelight",
            DeviceKind::LightStrip,
            "yeelight",
            1,
            55443,
            0,
            ColourOrder::Rgb,
        ),
        transport_preset(
            "artnet-dmx-30",
            "Art-Net DMX 30-LED Fixture",
            "Art-Net",
            DeviceKind::LightStrip,
            "artnet",
            30,
            6454,
            0,
            ColourOrder::Rgb,
        ),
        transport_preset(
            "sacn-e131-30",
            "sACN E1.31 30-LED Fixture",
            "sACN",
            DeviceKind::LightStrip,
            "sacn",
            30,
            5568,
            0,
            ColourOrder::Rgb,
        ),
        transport_preset(
            "serial-adalight-30",
            "Arduino / ESP32 Adalight Serial Strip",
            "Adalight",
            DeviceKind::LightStrip,
            "serial",
            30,
            0,
            115_200,
            ColourOrder::Rgb,
        ),
        transport_preset(
            "ble-elk-bledom",
            "Bluetooth ELK-BLEDOM / MELK Strip",
            "BLE Strip",
            DeviceKind::LightStrip,
            "ble",
            1,
            0,
            0,
            ColourOrder::Rgb,
        ),
    ]
}

/// Return HID presets matching a discovered USB Vendor ID, or generic HID templates if none match.
#[cfg(test)]
pub fn match_presets_for_vid(vid: u16) -> Vec<WiringPreset> {
    let presets = builtin_presets();
    let matched: Vec<WiringPreset> = presets
        .iter()
        .filter(|p| p.protocol == "hid" && p.vid == Some(vid))
        .cloned()
        .collect();
    if !matched.is_empty() {
        return matched;
    }
    presets
        .into_iter()
        .filter(|p| p.protocol == "hid" && p.vid.is_none())
        .collect()
}

fn sanitize_device_id(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter_map(|c| {
            if c.is_ascii_alphanumeric() {
                Some(c.to_ascii_lowercase())
            } else if matches!(c, '-' | '_' | ':') {
                Some(c)
            } else if c.is_whitespace() {
                Some('-')
            } else {
                None
            }
        })
        .collect()
}

/// Serialize user-wired custom device specs into a shareable pretty JSON bundle (schema v1).
pub fn export_bundle_json(devices: &[CustomDeviceSpec]) -> Result<String> {
    let bundle = CustomDeviceBundle {
        schema_version: BUNDLE_SCHEMA_VERSION,
        devices: devices.to_vec(),
    };
    serde_json::to_string_pretty(&bundle)
        .map_err(|e| anyhow!("Failed to serialize custom device bundle: {e}"))
}

/// Parse, validate, sanitize, and deduplicate a shareable custom-device bundle JSON payload.
pub fn import_bundle_json(raw: &str) -> Result<Vec<CustomDeviceSpec>> {
    if raw.trim().is_empty() {
        bail!("Custom device bundle is empty");
    }
    if raw.len() > MAX_BUNDLE_BYTES {
        bail!(
            "Custom device bundle exceeds maximum size of {} bytes",
            MAX_BUNDLE_BYTES
        );
    }

    let bundle: CustomDeviceBundle = serde_json::from_str(raw)
        .map_err(|e| anyhow!("Invalid custom device bundle JSON: {e}"))?;
    if bundle.schema_version != BUNDLE_SCHEMA_VERSION {
        bail!(
            "Unsupported custom device bundle schema version {} (expected {})",
            bundle.schema_version,
            BUNDLE_SCHEMA_VERSION
        );
    }

    let mut seen = HashSet::with_capacity(bundle.devices.len());
    let mut out = Vec::with_capacity(bundle.devices.len());

    for (idx, mut spec) in bundle.devices.into_iter().enumerate() {
        if spec.id.trim().is_empty() {
            bail!("Custom device at index {idx} has an empty id");
        }
        let clean_id = sanitize_device_id(&spec.id);
        if clean_id.is_empty() {
            bail!("Custom device at index {idx} has no valid id characters");
        }

        let clean_name = spec.name.trim().to_string();
        if clean_name.is_empty() {
            bail!("Custom device '{clean_id}' has an empty name");
        }

        if let CustomProtocol::HidTemplate {
            ref packet_template,
            ..
        } = spec.protocol
        {
            parse_template(packet_template)
                .map_err(|e| anyhow!("Custom device '{clean_id}' has invalid HID template: {e}"))?;
        }

        if !seen.insert(clean_id.clone()) {
            continue;
        }

        let clean_brand = spec.brand.trim().to_string();
        spec.id = clean_id;
        spec.name = clean_name;
        spec.brand = if clean_brand.is_empty() {
            "Custom".into()
        } else {
            clean_brand
        };
        out.push(spec);
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::custom_hid::TemplateToken;

    #[test]
    fn all_builtin_presets_have_unique_ids_and_valid_hid_templates() {
        let presets = builtin_presets();
        assert!(presets.len() >= 15);

        let mut ids = HashSet::new();
        let mut protocols = HashSet::new();
        for p in &presets {
            assert!(!p.id.is_empty());
            assert!(ids.insert(p.id.clone()), "duplicate preset id: {}", p.id);
            assert!(!p.label.is_empty());
            assert!(!p.brand.is_empty());
            protocols.insert(p.protocol.as_str());

            if p.protocol == "hid" {
                let tokens = parse_template(&p.packet_template)
                    .unwrap_or_else(|e| panic!("preset '{}' has invalid template: {e}", p.id));
                assert!(tokens.contains(&TemplateToken::R), "missing {{r}} in {}", p.id);
                assert!(tokens.contains(&TemplateToken::G), "missing {{g}} in {}", p.id);
                assert!(tokens.contains(&TemplateToken::B), "missing {{b}} in {}", p.id);
                assert!(
                    tokens.len() <= p.report_size,
                    "template exceeds report_size in {}",
                    p.id
                );
            }
        }

        for expected in [
            "hid", "wled", "govee", "lifx", "yeelight", "artnet", "sacn", "serial", "ble",
        ] {
            assert!(
                protocols.contains(expected),
                "missing expected protocol preset: {expected}"
            );
        }
    }

    #[test]
    fn match_presets_for_vid_returns_vendor_matches_or_generic_fallback() {
        let hyperx = match_presets_for_vid(0x0951);
        assert!(!hyperx.is_empty());
        assert!(hyperx.iter().all(|p| p.vid == Some(0x0951)));

        let pulsefire = match_presets_for_vid(0x03F0);
        assert!(!pulsefire.is_empty());
        assert!(pulsefire.iter().all(|p| p.vid == Some(0x03F0)));

        let redragon = match_presets_for_vid(0x0C45);
        assert_eq!(redragon.len(), 1);
        assert_eq!(redragon[0].brand, "Redragon");

        let rk = match_presets_for_vid(0x248A);
        assert_eq!(rk.len(), 1);
        assert_eq!(rk[0].brand, "Royal Kludge");

        let steelseries = match_presets_for_vid(0x1038);
        assert_eq!(steelseries.len(), 1);
        assert_eq!(steelseries[0].brand, "SteelSeries");

        let generic = match_presets_for_vid(0xFFFF);
        assert!(generic.len() >= 2);
        assert!(generic.iter().all(|p| p.protocol == "hid" && p.vid.is_none()));
    }

    #[test]
    fn bundle_export_import_roundtrip_sanitizes_and_deduplicates() {
        let specs = vec![
            CustomDeviceSpec {
                id: "custom-wled-desk".into(),
                name: "Desk Strip".into(),
                brand: "WLED".into(),
                kind: DeviceKind::LightStrip,
                colour_order: ColourOrder::Grb,
                protocol: CustomProtocol::Wled {
                    host: "192.168.1.42".into(),
                    port: 4048,
                    leds: 30,
                },
            },
            CustomDeviceSpec {
                id: "hid:0951_16d3".into(),
                name: "Alloy Origins".into(),
                brand: "HyperX".into(),
                kind: DeviceKind::Keyboard,
                colour_order: ColourOrder::Rgb,
                protocol: CustomProtocol::HidTemplate {
                    vid: 0x0951,
                    pid: 0x16D3,
                    usage_page: 0xFF00,
                    interface: 1,
                    report_id: 0,
                    report_size: 64,
                    packet_template: "07 02 00 00 {r} {g} {b} {br}".into(),
                    use_feature_report: true,
                    leds: 1,
                },
            },
        ];

        let json = export_bundle_json(&specs).unwrap();
        let imported = import_bundle_json(&json).unwrap();
        assert_eq!(imported, specs);

        let noisy = vec![
            CustomDeviceSpec {
                id: "  My_Strip:01! ".into(),
                name: "  Wall Light  ".into(),
                brand: "   ".into(),
                kind: DeviceKind::LightStrip,
                colour_order: ColourOrder::Rgb,
                protocol: CustomProtocol::GoveeLan {
                    host: "192.168.1.50".into(),
                    port: 4003,
                },
            },
            CustomDeviceSpec {
                id: "my_strip:01".into(),
                name: "Duplicate Should Drop".into(),
                brand: "Govee".into(),
                kind: DeviceKind::LightStrip,
                colour_order: ColourOrder::Rgb,
                protocol: CustomProtocol::GoveeLan {
                    host: "192.168.1.51".into(),
                    port: 4003,
                },
            },
        ];
        let noisy_json = export_bundle_json(&noisy).unwrap();
        let cleaned = import_bundle_json(&noisy_json).unwrap();
        assert_eq!(cleaned.len(), 1);
        assert_eq!(cleaned[0].id, "my_strip:01");
        assert_eq!(cleaned[0].name, "Wall Light");
        assert_eq!(cleaned[0].brand, "Custom");
    }

    #[test]
    fn bundle_import_rejects_empty_oversized_and_invalid_payloads() {
        assert!(import_bundle_json("").is_err());
        assert!(import_bundle_json("   \n\t ").is_err());
        assert!(import_bundle_json("{not valid json").is_err());

        let oversized = format!(
            r#"{{"schema_version":1,"devices":[],"pad":"{}"}}"#,
            "x".repeat(MAX_BUNDLE_BYTES)
        );
        let oversized_err = import_bundle_json(&oversized).unwrap_err().to_string();
        assert!(oversized_err.contains("maximum size"));

        let wrong_version = r#"{"schema_version": 2, "devices": []}"#;
        let version_err = import_bundle_json(wrong_version).unwrap_err().to_string();
        assert!(version_err.contains("schema version"));

        let empty_name = serde_json::json!({
            "schema_version": 1,
            "devices": [{
                "id": "valid-id",
                "name": "   ",
                "brand": "WLED",
                "kind": "LightStrip",
                "protocol": { "protocol": "Wled", "host": "127.0.0.1" }
            }]
        })
        .to_string();
        assert!(import_bundle_json(&empty_name).is_err());

        let empty_id_after_sanitize = serde_json::json!({
            "schema_version": 1,
            "devices": [{
                "id": "!!!",
                "name": "Strip",
                "brand": "WLED",
                "kind": "LightStrip",
                "protocol": { "protocol": "Wled", "host": "127.0.0.1" }
            }]
        })
        .to_string();
        assert!(import_bundle_json(&empty_id_after_sanitize).is_err());

        let bad_hid_template = serde_json::json!({
            "schema_version": 1,
            "devices": [{
                "id": "hid-bad",
                "name": "Bad HID",
                "brand": "Generic",
                "kind": "Controller",
                "protocol": {
                    "protocol": "HidTemplate",
                    "vid": 1,
                    "pid": 2,
                    "packet_template": "ZZ {r} {g} {b}"
                }
            }]
        })
        .to_string();
        assert!(import_bundle_json(&bad_hid_template).is_err());
    }
}
