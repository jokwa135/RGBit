//! Multi-protocol Bluetooth LE light strip driver:
//! - ELK-BLEDOM / MELK (service FFF0, char FFF3, 9-byte `7E .. EF` frames)
//! - Triones / HappyLighting / LEDBlue (service FFD5, char FFD9, `56 R G B 00 F0 AA`)
//! - MagicHome BLE (service FFE5, char FFE9, `56 R G B 00 F0 AA`)

use super::{ColourOrder, DeviceCapabilities, DeviceKind, Effect, RgbDevice, Speed, Transport, Zone};
use crate::color::Rgb;
use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{Ref, GUID};
use windows::Devices::Bluetooth::Advertisement::{
    BluetoothLEAdvertisementReceivedEventArgs, BluetoothLEAdvertisementWatcher,
    BluetoothLEScanningMode,
};
use windows::Devices::Bluetooth::BluetoothLEDevice;
use windows::Devices::Bluetooth::GenericAttributeProfile::{
    GattCharacteristic, GattCommunicationStatus, GattWriteOption,
};
use windows::Foundation::TypedEventHandler;
use windows::Storage::Streams::DataWriter;

const SVC_ELK: GUID = GUID::from_u128(0x0000fff0_0000_1000_8000_00805f9b34fb);
const CHR_ELK: GUID = GUID::from_u128(0x0000fff3_0000_1000_8000_00805f9b34fb);

const SVC_TRIONES: GUID = GUID::from_u128(0x0000ffd5_0000_1000_8000_00805f9b34fb);
const CHR_TRIONES: GUID = GUID::from_u128(0x0000ffd9_0000_1000_8000_00805f9b34fb);

const SVC_MAGICHOME: GUID = GUID::from_u128(0x0000ffe5_0000_1000_8000_00805f9b34fb);
const CHR_MAGICHOME: GUID = GUID::from_u128(0x0000ffe9_0000_1000_8000_00805f9b34fb);

/// After a failed connection, wait this long before trying again so a missing
/// strip does not stall its worker on every frame.
const RETRY_AFTER: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BleVariant {
    #[default]
    ElkBledom,
    Melk,
    Triones,
    MagicHome,
}

impl BleVariant {
    pub fn label(self) -> &'static str {
        match self {
            BleVariant::ElkBledom => "ELK-BLEDOM",
            BleVariant::Melk => "MELK",
            BleVariant::Triones => "Triones",
            BleVariant::MagicHome => "MagicHome",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let u = name.to_ascii_uppercase();
        if u.starts_with("MELK") {
            Some(BleVariant::Melk)
        } else if u.starts_with("ELK-BLE") || u.starts_with("ELK-LED") {
            Some(BleVariant::ElkBledom)
        } else if u.starts_with("TRIONES")
            || u.starts_with("QHM-")
            || u.starts_with("LEDBLUE")
            || u.starts_with("HAPPYLIGHT")
        {
            Some(BleVariant::Triones)
        } else if u.starts_with("LEDNET") || u.starts_with("AK001") {
            Some(BleVariant::MagicHome)
        } else {
            None
        }
    }

    fn uuids(self) -> (GUID, GUID) {
        match self {
            BleVariant::ElkBledom | BleVariant::Melk => (SVC_ELK, CHR_ELK),
            BleVariant::Triones => (SVC_TRIONES, CHR_TRIONES),
            BleVariant::MagicHome => (SVC_MAGICHOME, CHR_MAGICHOME),
        }
    }
}

pub fn format_address(address: u64) -> String {
    let b = address.to_be_bytes();
    format!(
        "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
        b[2], b[3], b[4], b[5], b[6], b[7]
    )
}

pub fn parse_address(s: &str) -> Result<u64> {
    let clean: String = s.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if clean.is_empty() || clean.len() > 12 {
        bail!("Invalid Bluetooth address '{s}'");
    }
    u64::from_str_radix(&clean, 16).map_err(|_| anyhow!("Invalid Bluetooth address '{s}'"))
}

fn power_cmd_variant(variant: BleVariant, on: bool) -> Vec<u8> {
    match variant {
        BleVariant::Melk => {
            if on {
                vec![0x7E, 0x04, 0x04, 0xF0, 0x00, 0x01, 0xFF, 0x00, 0xEF]
            } else {
                vec![0x7E, 0x04, 0x04, 0x00, 0x00, 0x00, 0xFF, 0x00, 0xEF]
            }
        }
        BleVariant::ElkBledom => {
            if on {
                vec![0x7E, 0x00, 0x04, 0xF0, 0x00, 0x01, 0xFF, 0x00, 0xEF]
            } else {
                vec![0x7E, 0x00, 0x04, 0x00, 0x00, 0x00, 0xFF, 0x00, 0xEF]
            }
        }
        BleVariant::Triones | BleVariant::MagicHome => {
            if on {
                vec![0xCC, 0x23, 0x33]
            } else {
                vec![0xCC, 0x24, 0x33]
            }
        }
    }
}

fn color_cmd_variant(variant: BleVariant, c: Rgb, order: ColourOrder) -> Vec<u8> {
    let [a, b, ch] = order.bytes(c);
    match variant {
        BleVariant::ElkBledom | BleVariant::Melk => {
            vec![0x7E, 0x00, 0x05, 0x03, a, b, ch, 0x00, 0xEF]
        }
        BleVariant::Triones | BleVariant::MagicHome => {
            vec![0x56, a, b, ch, 0x00, 0xF0, 0xAA]
        }
    }
}

#[derive(Clone, Debug)]
pub struct Found {
    pub address: u64,
    pub name: String,
    pub variant: BleVariant,
}

#[derive(Clone, Debug)]
pub struct NearbyBle {
    pub address: u64,
    pub address_str: String,
    pub name: String,
    pub matched_variant: Option<BleVariant>,
}

/// Listen for supported BLE light strips for `duration`.
pub fn scan(duration: Duration) -> Result<Vec<Found>> {
    let all = scan_all(duration)?;
    Ok(all
        .into_iter()
        .filter_map(|d| {
            d.matched_variant.map(|variant| Found {
                address: d.address,
                name: d.name,
                variant,
            })
        })
        .collect())
}

/// Listen for all named BLE advertisements (both recognized strips and other nearby peripherals).
pub fn scan_all(duration: Duration) -> Result<Vec<NearbyBle>> {
    let watcher = BluetoothLEAdvertisementWatcher::new()?;
    watcher.SetScanningMode(BluetoothLEScanningMode::Active)?;
    let found: Arc<Mutex<BTreeMap<u64, String>>> = Arc::default();
    let sink = found.clone();
    watcher.Received(&TypedEventHandler::new(
        move |_, args: Ref<BluetoothLEAdvertisementReceivedEventArgs>| {
            if let Some(args) = args.as_ref() {
                let name = args.Advertisement()?.LocalName()?.to_string_lossy();
                let trimmed = name.trim();
                if !trimmed.is_empty() {
                    sink.lock()
                        .unwrap()
                        .insert(args.BluetoothAddress()?, trimmed.to_string());
                }
            }
            Ok(())
        },
    ))?;
    watcher.Start()?;
    std::thread::sleep(duration);
    watcher.Stop()?;
    let found = found.lock().unwrap();
    Ok(found
        .iter()
        .map(|(&address, name)| NearbyBle {
            address,
            address_str: format_address(address),
            name: name.clone(),
            matched_variant: BleVariant::from_name(name),
        })
        .collect())
}

struct Link {
    _device: BluetoothLEDevice,
    write: GattCharacteristic,
}

impl Link {
    fn send(&self, bytes: &[u8]) -> Result<()> {
        let writer = DataWriter::new()?;
        writer.WriteBytes(bytes)?;
        let status = self
            .write
            .WriteValueWithOptionAsync(&writer.DetachBuffer()?, GattWriteOption::WriteWithoutResponse)?
            .join()?;
        if status != GattCommunicationStatus::Success {
            bail!("Bluetooth write failed ({status:?})");
        }
        Ok(())
    }
}

pub struct BleStrip {
    id: String,
    address: u64,
    name: String,
    brand: String,
    kind: DeviceKind,
    variant: BleVariant,
    custom_wired: bool,
    link: Option<Link>,
    last_attempt: Option<Instant>,
    powered: Option<bool>,
    shown: Option<Rgb>,
    order: ColourOrder,
}

impl BleStrip {
    pub fn new(found: Found) -> Self {
        Self {
            id: format!("ble-{:012X}", found.address),
            address: found.address,
            name: format!("Light strip ({})", found.name),
            brand: found.variant.label().into(),
            kind: DeviceKind::LightStrip,
            variant: found.variant,
            custom_wired: false,
            link: None,
            last_attempt: None,
            powered: None,
            shown: None,
            order: ColourOrder::default(),
        }
    }

    pub fn from_custom(
        id: String,
        name: String,
        brand: String,
        kind: DeviceKind,
        address: u64,
        variant: BleVariant,
        order: ColourOrder,
    ) -> Self {
        Self {
            id,
            address,
            name,
            brand,
            kind,
            variant,
            custom_wired: true,
            link: None,
            last_attempt: None,
            powered: None,
            shown: None,
            order,
        }
    }

    fn connect(&self) -> Result<Link> {
        let device = BluetoothLEDevice::FromBluetoothAddressAsync(self.address)?
            .join()
            .map_err(|e| anyhow!("{} is not reachable: {e}", self.name))?;
        let (svc_uuid, chr_uuid) = self.variant.uuids();
        let services = device.GetGattServicesForUuidAsync(svc_uuid)?.join()?;
        if services.Status()? != GattCommunicationStatus::Success {
            bail!(
                "{} did not answer (is the phone app connected to it?)",
                self.name
            );
        }
        let service = services
            .Services()?
            .into_iter()
            .next()
            .ok_or_else(|| anyhow!("{} has no light control service", self.name))?;
        let chars = service.GetCharacteristicsForUuidAsync(chr_uuid)?.join()?;
        if chars.Status()? != GattCommunicationStatus::Success {
            bail!(
                "{} refused its control channel ({:?}); another app may be holding it",
                self.name,
                chars.Status()?
            );
        }
        let write = chars
            .Characteristics()?
            .into_iter()
            .next()
            .ok_or_else(|| anyhow!("{} has no light control characteristic", self.name))?;
        let link = Link {
            _device: device,
            write,
        };
        if self.variant == BleVariant::Melk {
            link.send(&[0x7E, 0x07, 0x83])?;
            std::thread::sleep(Duration::from_secs(1));
            link.send(&[0x7E, 0x04, 0x04])?;
            std::thread::sleep(Duration::from_secs(1));
        }
        Ok(link)
    }

    fn send(&mut self, bytes: &[u8]) -> Result<()> {
        if self.link.is_none() {
            if self.last_attempt.is_some_and(|t| t.elapsed() < RETRY_AFTER) {
                bail!("{} is disconnected; retrying shortly", self.name);
            }
            self.last_attempt = Some(Instant::now());
            self.link = Some(self.connect()?);
            self.powered = None;
            self.shown = None;
        }
        let result = self.link.as_ref().unwrap().send(bytes);
        if result.is_err() {
            self.link = None;
            self.powered = None;
            self.shown = None;
        }
        result
    }

    fn power(&mut self, on: bool) -> Result<()> {
        if self.powered != Some(on) || self.link.is_none() {
            let cmd = power_cmd_variant(self.variant, on);
            self.send(&cmd)?;
            self.powered = Some(on);
        }
        Ok(())
    }

    fn show(&mut self, c: Rgb) -> Result<()> {
        self.power(true)?;
        if self.shown != Some(c) {
            let cmd = color_cmd_variant(self.variant, c, self.order);
            self.send(&cmd)?;
            self.shown = Some(c);
        }
        Ok(())
    }
}

impl RgbDevice for BleStrip {
    fn id(&self) -> String {
        self.id.clone()
    }
    fn name(&self) -> String {
        self.name.clone()
    }
    fn brand(&self) -> String {
        self.brand.clone()
    }
    fn transport(&self) -> Transport {
        Transport::Ble
    }
    fn model_key(&self) -> Option<String> {
        Some("light_strip".into())
    }
    fn kind(&self) -> DeviceKind {
        self.kind
    }
    fn capabilities(&self) -> DeviceCapabilities {
        DeviceCapabilities {
            direct_rgb: true,
            colour_order: true,
            custom_wired: self.custom_wired,
            identify_blink: true,
            ..Default::default()
        }
    }
    fn zones(&self) -> Vec<Zone> {
        vec![Zone {
            name: "Strip".into(),
            leds: 1,
        }]
    }
    fn set_leds(&mut self, colors: &[Rgb]) -> Result<()> {
        self.show(colors.first().copied().unwrap_or(Rgb::BLACK))
    }
    fn set_effect(&mut self, effect: Effect, speed: Speed) -> Result<()> {
        match effect {
            Effect::Off => {
                self.power(false)?;
                self.shown = None;
                Ok(())
            }
            Effect::Static(c) | Effect::Breathing(c) => self.show(c),
            other => self.show(crate::engine::frame(other, speed, 0.0, &[0.0])[0]),
        }
    }
    fn supports_colour_order(&self) -> bool {
        true
    }
    fn set_colour_order(&mut self, order: ColourOrder) {
        if order != self.order {
            self.order = order;
            self.shown = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_match_ble_protocol_variants() {
        assert_eq!(
            power_cmd_variant(BleVariant::Melk, true),
            vec![0x7E, 0x04, 0x04, 0xF0, 0x00, 0x01, 0xFF, 0x00, 0xEF]
        );
        assert_eq!(
            power_cmd_variant(BleVariant::ElkBledom, false),
            vec![0x7E, 0x00, 0x04, 0x00, 0x00, 0x00, 0xFF, 0x00, 0xEF]
        );
        assert_eq!(
            color_cmd_variant(BleVariant::ElkBledom, Rgb::new(1, 2, 3), ColourOrder::Rgb),
            vec![0x7E, 0x00, 0x05, 0x03, 1, 2, 3, 0x00, 0xEF]
        );
        assert_eq!(
            color_cmd_variant(BleVariant::ElkBledom, Rgb::new(1, 2, 3), ColourOrder::Grb)[4..7],
            [2, 1, 3]
        );
        assert_eq!(
            color_cmd_variant(BleVariant::Triones, Rgb::new(10, 20, 30), ColourOrder::Rgb),
            vec![0x56, 10, 20, 30, 0x00, 0xF0, 0xAA]
        );
        assert_eq!(BleVariant::from_name("melk-oa10"), Some(BleVariant::Melk));
        assert_eq!(BleVariant::from_name("Triones-AB12"), Some(BleVariant::Triones));
        assert_eq!(BleVariant::from_name("Galaxy Buds"), None);
        assert_eq!(format_address(parse_address("A4:C1:38:11:22:33").unwrap()), "A4:C1:38:11:22:33");
    }
}
