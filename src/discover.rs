//! On-demand standalone discovery across USB HID, LampArray, Bluetooth LE,
//! WLED LAN, Govee LAN, and Serial COM ports, plus instantiation of user-wired devices.

use crate::config::{CustomDeviceSpec, CustomProtocol};
use crate::devices::artnet::{self, ArtNetDevice, SacnDevice};
use crate::devices::ble_strip::{self, BleStrip, BleVariant};
use crate::devices::custom_hid::CustomHidDevice;
use crate::devices::govee::{self, GoveeLanDevice};
use crate::devices::lamparray;
use crate::devices::lifx::{self, LifxDevice};
use crate::devices::serial_strip::{self, SerialStrip};
use crate::devices::vendors;
use crate::devices::wled::{self, WledDevice};
use crate::devices::yeelight::{self, YeelightDevice};
use crate::devices::{DeviceKind, RgbDevice};
use anyhow::Result;
use serde::Serialize;
use std::collections::BTreeMap;
use std::time::Duration;

#[derive(Clone, Debug, Serialize)]
pub struct DiscoveredItem {
    pub bus: String, // "usb" | "ble" | "lan" | "serial"
    pub protocol: String,
    pub name: String,
    pub brand: String,
    pub kind: DeviceKind,
    pub detail: String,
    pub status: String, // "wired" | "ready" | "unwired"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vid: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage_page: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interface: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub serial_port: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ble_address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ble_variant: Option<BleVariant>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leds: Option<usize>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct DiscoveryReport {
    pub items: Vec<DiscoveredItem>,
    pub notes: Vec<String>,
}

/// Turn a saved `CustomDeviceSpec` into a live `RgbDevice` instance.
pub fn instantiate_custom(spec: &CustomDeviceSpec) -> Result<Box<dyn RgbDevice>> {
    match &spec.protocol {
        CustomProtocol::Wled { host, port, leds } => Ok(Box::new(WledDevice::new(
            spec.id.clone(),
            spec.name.clone(),
            spec.brand.clone(),
            spec.kind,
            host.clone(),
            *port,
            *leds,
            spec.colour_order,
        ))),
        CustomProtocol::GoveeLan { host, port } => Ok(Box::new(GoveeLanDevice::new(
            spec.id.clone(),
            spec.name.clone(),
            spec.brand.clone(),
            spec.kind,
            host.clone(),
            *port,
            spec.colour_order,
        ))),
        CustomProtocol::LifxLan { host, port } => Ok(Box::new(LifxDevice::new(
            spec.id.clone(),
            spec.name.clone(),
            spec.brand.clone(),
            spec.kind,
            host.clone(),
            *port,
        )?)),
        CustomProtocol::YeelightLan { host, port } => Ok(Box::new(YeelightDevice::new(
            spec.id.clone(),
            spec.name.clone(),
            spec.brand.clone(),
            spec.kind,
            host.clone(),
            *port,
        )?)),
        CustomProtocol::ArtNet {
            host,
            port,
            universe,
            start_channel,
            leds,
        } => Ok(Box::new(ArtNetDevice::new(
            spec.id.clone(),
            spec.name.clone(),
            spec.brand.clone(),
            spec.kind,
            host.clone(),
            *port,
            *universe,
            *start_channel,
            *leds,
            spec.colour_order,
        )?)),
        CustomProtocol::Sacn {
            host,
            port,
            universe,
            start_channel,
            leds,
        } => Ok(Box::new(SacnDevice::new(
            spec.id.clone(),
            spec.name.clone(),
            spec.brand.clone(),
            spec.kind,
            host.clone(),
            *port,
            *universe,
            *start_channel,
            *leds,
            spec.colour_order,
        )?)),
        CustomProtocol::BleStrip {
            address,
            ble_name: _,
            variant,
        } => {
            let addr = ble_strip::parse_address(address)?;
            Ok(Box::new(BleStrip::from_custom(
                spec.id.clone(),
                spec.name.clone(),
                spec.brand.clone(),
                spec.kind,
                addr,
                *variant,
                spec.colour_order,
            )))
        }
        CustomProtocol::SerialAdalight { port, baud, leds } => Ok(Box::new(SerialStrip::new(
            spec.id.clone(),
            spec.name.clone(),
            spec.brand.clone(),
            spec.kind,
            port.clone(),
            *baud,
            *leds,
            spec.colour_order,
        ))),
        CustomProtocol::HidTemplate {
            vid,
            pid,
            usage_page,
            interface,
            report_id,
            report_size,
            packet_template,
            use_feature_report,
            leds,
        } => Ok(Box::new(CustomHidDevice::new(
            spec.id.clone(),
            spec.name.clone(),
            spec.brand.clone(),
            spec.kind,
            *vid,
            *pid,
            *usage_page,
            *interface,
            *report_id,
            *report_size,
            packet_template,
            *use_feature_report,
            *leds,
            spec.colour_order,
        )?)),
    }
}

/// Run a non-destructive multi-bus discovery scan across USB HID, BLE, WLED LAN, Govee LAN, and Serial COM.
pub fn scan_all_buses(wired_ids: &[String], custom: &[CustomDeviceSpec]) -> DiscoveryReport {
    let mut items = Vec::new();
    let mut notes = Vec::new();

    // 1. USB HID & LampArray scan (grouped per VID:PID preferring LampArray / vendor-defined pages).
    match hidapi::HidApi::new() {
        Ok(api) => {
            let mut grouped: BTreeMap<(u16, u16), DiscoveredItem> = BTreeMap::new();
            for info in api.device_list() {
                let vid = info.vendor_id();
                let pid = info.product_id();
                if vid == 0 || pid == 0 {
                    continue;
                }
                let up = info.usage_page();
                let iface = info.interface_number();
                let prod = info
                    .product_string()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("USB Device {:04X}:{:04X}", vid, pid));
                let brand = vendors::resolve_brand(vid, info.manufacturer_string(), Some(&prod));
                let kind = vendors::infer_kind(&prod, up, info.usage());
                let is_lamparray = up == lamparray::USAGE_PAGE_LIGHTING;
                let is_vendor_page = up >= 0xFF00;

                let is_builtin_wired = matches!(
                    (vid, pid),
                    (0x0B05, 0x1A64) | (0x0B05, 0x197F) | (0x0B05, 0x1963)
                ) || wired_ids.iter().any(|id| {
                    let lower = id.to_ascii_lowercase();
                    lower.contains(&format!("{vid:04x}-{pid:04x}"))
                        || lower.contains(&format!("{vid:04x}:{pid:04x}"))
                        || (vid == 0x046D && lower.starts_with(&format!("logitech:{pid:04x}")))
                }) || custom.iter().any(|c| {
                    matches!(c.protocol, CustomProtocol::HidTemplate { vid: cv, pid: cp, .. } if cv == vid && cp == pid)
                });

                let status = if is_builtin_wired {
                    "wired"
                } else if is_lamparray {
                    "ready"
                } else {
                    "unwired"
                };

                let candidate = DiscoveredItem {
                    bus: "usb".into(),
                    protocol: if is_lamparray {
                        "LampArray".into()
                    } else {
                        "HidTemplate".into()
                    },
                    name: prod,
                    brand,
                    kind,
                    detail: format!("{:04X}:{:04X} · Page 0x{:04X}", vid, pid, up),
                    status: status.into(),
                    vid: Some(vid),
                    pid: Some(pid),
                    usage_page: Some(up),
                    interface: Some(iface),
                    host: None,
                    port: None,
                    serial_port: None,
                    ble_address: None,
                    ble_variant: None,
                    leds: None,
                };

                grouped
                    .entry((vid, pid))
                    .and_modify(|existing| {
                        let existing_score = if existing.protocol == "LampArray" {
                            3
                        } else if existing.usage_page.unwrap_or(0) >= 0xFF00 {
                            2
                        } else {
                            1
                        };
                        let new_score = if is_lamparray {
                            3
                        } else if is_vendor_page {
                            2
                        } else {
                            1
                        };
                        if new_score > existing_score {
                            *existing = candidate.clone();
                        }
                    })
                    .or_insert(candidate);
            }
            items.extend(grouped.into_values());
        }
        Err(e) => notes.push(format!("USB scan: {e}")),
    }

    // 2. Run LAN (WLED, Govee, LIFX, Yeelight, Art-Net) and BLE scans concurrently (~2.4s total).
    let wled_handle = std::thread::spawn(|| wled::discover(Duration::from_millis(1600)));
    let govee_handle = std::thread::spawn(|| govee::discover(Duration::from_millis(1600)));
    let lifx_handle = std::thread::spawn(|| lifx::discover(Duration::from_millis(1600)));
    let yeelight_handle = std::thread::spawn(|| yeelight::discover(Duration::from_millis(1600)));
    let artnet_handle = std::thread::spawn(|| artnet::discover_artnet(Duration::from_millis(1600)));
    let ble_handle = std::thread::spawn(|| ble_strip::scan_all(Duration::from_millis(2400)));

    // 3. Serial COM ports (instant Registry query).
    for sp in serial_strip::list_ports() {
        let already = custom.iter().any(|c| {
            matches!(&c.protocol, CustomProtocol::SerialAdalight { port, .. } if port.eq_ignore_ascii_case(&sp.port))
        });
        items.push(DiscoveredItem {
            bus: "serial".into(),
            protocol: "SerialAdalight".into(),
            name: format!("Serial Controller ({})", sp.port),
            brand: "DIY Serial".into(),
            kind: DeviceKind::LightStrip,
            detail: format!("{} · 115200 baud", sp.port),
            status: if already { "wired" } else { "ready" }.into(),
            vid: None,
            pid: None,
            usage_page: None,
            interface: None,
            host: None,
            port: None,
            serial_port: Some(sp.port),
            ble_address: None,
            ble_variant: None,
            leds: Some(30),
        });
    }

    if let Ok(wleds) = wled_handle.join() {
        for w in wleds {
            let already = custom.iter().any(|c| {
                matches!(&c.protocol, CustomProtocol::Wled { host, .. } if host == &w.host)
            });
            items.push(DiscoveredItem {
                bus: "lan".into(),
                protocol: "Wled".into(),
                name: w.name,
                brand: "WLED".into(),
                kind: DeviceKind::LightStrip,
                detail: format!("{} · {} LEDs", w.host, w.leds),
                status: if already { "wired" } else { "ready" }.into(),
                vid: None,
                pid: None,
                usage_page: None,
                interface: None,
                host: Some(w.host),
                port: Some(wled::DEFAULT_DDP_PORT),
                serial_port: None,
                ble_address: None,
                ble_variant: None,
                leds: Some(w.leds),
            });
        }
    }

    if let Ok(govees) = govee_handle.join() {
        for g in govees {
            let already = custom.iter().any(|c| {
                matches!(&c.protocol, CustomProtocol::GoveeLan { host, .. } if host == &g.ip)
            });
            items.push(DiscoveredItem {
                bus: "lan".into(),
                protocol: "GoveeLan".into(),
                name: format!("Govee {}", g.sku),
                brand: "Govee".into(),
                kind: DeviceKind::LightStrip,
                detail: format!("{} · LAN", g.ip),
                status: if already { "wired" } else { "ready" }.into(),
                vid: None,
                pid: None,
                usage_page: None,
                interface: None,
                host: Some(g.ip),
                port: Some(govee::DEFAULT_CMD_PORT),
                serial_port: None,
                ble_address: None,
                ble_variant: None,
                leds: Some(1),
            });
        }
    }

    if let Ok(lifxs) = lifx_handle.join() {
        for l in lifxs {
            let already = custom.iter().any(|c| {
                matches!(&c.protocol, CustomProtocol::LifxLan { host, .. } if host == &l.host)
            });
            items.push(DiscoveredItem {
                bus: "lan".into(),
                protocol: "LifxLan".into(),
                name: if l.label.is_empty() { format!("LIFX {}", l.host) } else { l.label },
                brand: "LIFX".into(),
                kind: DeviceKind::LightStrip,
                detail: format!("{} · UDP {}", l.host, l.port),
                status: if already { "wired" } else { "ready" }.into(),
                vid: None,
                pid: None,
                usage_page: None,
                interface: None,
                host: Some(l.host),
                port: Some(l.port),
                serial_port: None,
                ble_address: None,
                ble_variant: None,
                leds: Some(1),
            });
        }
    }

    if let Ok(yeelights) = yeelight_handle.join() {
        for y in yeelights {
            let already = custom.iter().any(|c| {
                matches!(&c.protocol, CustomProtocol::YeelightLan { host, .. } if host == &y.host)
            });
            items.push(DiscoveredItem {
                bus: "lan".into(),
                protocol: "YeelightLan".into(),
                name: if y.name.is_empty() {
                    format!("Yeelight {}", y.model)
                } else {
                    y.name
                },
                brand: "Yeelight".into(),
                kind: DeviceKind::LightStrip,
                detail: format!("{} · TCP {}", y.host, y.port),
                status: if already { "wired" } else { "ready" }.into(),
                vid: None,
                pid: None,
                usage_page: None,
                interface: None,
                host: Some(y.host),
                port: Some(y.port),
                serial_port: None,
                ble_address: None,
                ble_variant: None,
                leds: Some(1),
            });
        }
    }

    if let Ok(artnets) = artnet_handle.join() {
        for a in artnets {
            let already = custom.iter().any(|c| {
                matches!(&c.protocol, CustomProtocol::ArtNet { host, .. } if host == &a.host)
            });
            let display = if !a.short_name.is_empty() {
                a.short_name
            } else if !a.long_name.is_empty() {
                a.long_name
            } else {
                format!("Art-Net {}", a.host)
            };
            items.push(DiscoveredItem {
                bus: "lan".into(),
                protocol: "ArtNet".into(),
                name: display,
                brand: "Art-Net".into(),
                kind: DeviceKind::Controller,
                detail: format!("{} · Universe {}", a.host, a.universe),
                status: if already { "wired" } else { "ready" }.into(),
                vid: None,
                pid: None,
                usage_page: None,
                interface: None,
                host: Some(a.host),
                port: Some(artnet::ARTNET_PORT),
                serial_port: None,
                ble_address: None,
                ble_variant: None,
                leds: Some(30),
            });
        }
    }

    match ble_handle.join() {
        Ok(Ok(bles)) => {
            for b in bles {
                let id_match = format!("ble-{:012X}", b.address);
                let already = wired_ids.iter().any(|id| id == &id_match)
                    || custom.iter().any(|c| {
                        matches!(&c.protocol, CustomProtocol::BleStrip { address, .. }
                            if ble_strip::parse_address(address).ok() == Some(b.address))
                    });
                let status = if already {
                    "wired"
                } else if b.matched_variant.is_some() {
                    "ready"
                } else {
                    "unwired"
                };
                items.push(DiscoveredItem {
                    bus: "ble".into(),
                    protocol: "BleStrip".into(),
                    name: b.name.clone(),
                    brand: b
                        .matched_variant
                        .map(|v| v.label().to_string())
                        .unwrap_or_else(|| vendors::infer_brand_from_name(&b.name)),
                    kind: DeviceKind::LightStrip,
                    detail: b.address_str.clone(),
                    status: status.into(),
                    vid: None,
                    pid: None,
                    usage_page: None,
                    interface: None,
                    host: None,
                    port: None,
                    serial_port: None,
                    ble_address: Some(b.address_str),
                    ble_variant: Some(b.matched_variant.unwrap_or(BleVariant::ElkBledom)),
                    leds: Some(1),
                });
            }
        }
        Ok(Err(e)) => notes.push(format!("Bluetooth scan: {e}")),
        Err(_) => notes.push("Bluetooth scan failed".into()),
    }

    DiscoveryReport { items, notes }
}

/// Preview-mode discovery results for offline UI verification.
pub fn preview_report() -> DiscoveryReport {
    DiscoveryReport {
        items: vec![
            DiscoveredItem {
                bus: "usb".into(),
                protocol: "LampArray".into(),
                name: "Razer Viper V3 Pro".into(),
                brand: "Razer".into(),
                kind: DeviceKind::Mouse,
                detail: "1532:00C1 · Page 0x0059".into(),
                status: "ready".into(),
                vid: Some(0x1532),
                pid: Some(0x00C1),
                usage_page: Some(0x0059),
                interface: Some(1),
                host: None,
                port: None,
                serial_port: None,
                ble_address: None,
                ble_variant: None,
                leds: Some(3),
            },
            DiscoveredItem {
                bus: "usb".into(),
                protocol: "HidTemplate".into(),
                name: "Logitech G733 Gaming Headset".into(),
                brand: "Logitech".into(),
                kind: DeviceKind::Headset,
                detail: "046D:0AB5 · Page 0xFF43".into(),
                status: "unwired".into(),
                vid: Some(0x046D),
                pid: Some(0x0AB5),
                usage_page: Some(0xFF43),
                interface: Some(3),
                host: None,
                port: None,
                serial_port: None,
                ble_address: None,
                ble_variant: None,
                leds: Some(2),
            },
            DiscoveredItem {
                bus: "lan".into(),
                protocol: "Wled".into(),
                name: "Monitor Bias Strip".into(),
                brand: "WLED".into(),
                kind: DeviceKind::LightStrip,
                detail: "192.168.1.48 · 60 LEDs".into(),
                status: "ready".into(),
                vid: None,
                pid: None,
                usage_page: None,
                interface: None,
                host: Some("192.168.1.48".into()),
                port: Some(4048),
                serial_port: None,
                ble_address: None,
                ble_variant: None,
                leds: Some(60),
            },
            DiscoveredItem {
                bus: "lan".into(),
                protocol: "GoveeLan".into(),
                name: "Govee H6056 Flow Plus".into(),
                brand: "Govee".into(),
                kind: DeviceKind::LightStrip,
                detail: "192.168.1.74 · LAN".into(),
                status: "ready".into(),
                vid: None,
                pid: None,
                usage_page: None,
                interface: None,
                host: Some("192.168.1.74".into()),
                port: Some(4003),
                serial_port: None,
                ble_address: None,
                ble_variant: None,
                leds: Some(1),
            },
            DiscoveredItem {
                bus: "lan".into(),
                protocol: "LifxLan".into(),
                name: "LIFX Beam Desk".into(),
                brand: "LIFX".into(),
                kind: DeviceKind::LightStrip,
                detail: "192.168.1.82 · UDP 56700".into(),
                status: "ready".into(),
                vid: None,
                pid: None,
                usage_page: None,
                interface: None,
                host: Some("192.168.1.82".into()),
                port: Some(56700),
                serial_port: None,
                ble_address: None,
                ble_variant: None,
                leds: Some(1),
            },
            DiscoveredItem {
                bus: "lan".into(),
                protocol: "ArtNet".into(),
                name: "QuinLED Dig-Quad".into(),
                brand: "Art-Net".into(),
                kind: DeviceKind::Controller,
                detail: "192.168.1.95 · Universe 0".into(),
                status: "ready".into(),
                vid: None,
                pid: None,
                usage_page: None,
                interface: None,
                host: Some("192.168.1.95".into()),
                port: Some(6454),
                serial_port: None,
                ble_address: None,
                ble_variant: None,
                leds: Some(60),
            },
            DiscoveredItem {
                bus: "ble".into(),
                protocol: "BleStrip".into(),
                name: "ELK-BLEDOM".into(),
                brand: "ELK-BLEDOM".into(),
                kind: DeviceKind::LightStrip,
                detail: "BE:16:A8:41:09:2C".into(),
                status: "ready".into(),
                vid: None,
                pid: None,
                usage_page: None,
                interface: None,
                host: None,
                port: None,
                serial_port: None,
                ble_address: Some("BE:16:A8:41:09:2C".into()),
                ble_variant: Some(BleVariant::ElkBledom),
                leds: Some(1),
            },
            DiscoveredItem {
                bus: "serial".into(),
                protocol: "SerialAdalight".into(),
                name: "Serial Controller (COM4)".into(),
                brand: "DIY Serial".into(),
                kind: DeviceKind::LightStrip,
                detail: "COM4 · 115200 baud".into(),
                status: "ready".into(),
                vid: None,
                pid: None,
                usage_page: None,
                interface: None,
                host: None,
                port: None,
                serial_port: Some("COM4".into()),
                ble_address: None,
                ble_variant: None,
                leds: Some(30),
            },
        ],
        notes: vec![],
    }
}
