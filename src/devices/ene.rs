//! ENE (ASUS Aura) SMBus lighting controllers: motherboard, RAM sticks and ASUS GPUs.
//! Ported from OpenRGB ENESMBusController / ENESMBusControllerDetect.

use super::{DeviceCapabilities, DeviceKind, Effect, RgbDevice, RgbHeader, Speed, Transport, Zone};
use crate::bus::SmBus;
use crate::color::Rgb;
use anyhow::{bail, Result};
use parking_lot::FairMutex;
use std::sync::Arc;
use std::time::Duration;

/// Fair lock: devices on the same bus get turns in order, so none is starved.
pub type SharedBus = Arc<FairMutex<Box<dyn SmBus>>>;

const REG_DEVICE_NAME: u16 = 0x1000;
const REG_MICRON_CHECK: u16 = 0x1030;
const REG_CONFIG_TABLE: u16 = 0x1C00;
const REG_COLORS_DIRECT: u16 = 0x8000;
const REG_COLORS_EFFECT: u16 = 0x8010;
const REG_DIRECT: u16 = 0x8020;
const REG_MODE: u16 = 0x8021;
const REG_SPEED: u16 = 0x8022;
const REG_DIRECTION: u16 = 0x8023;
const REG_APPLY: u16 = 0x80A0;
const REG_SLOT_INDEX: u16 = 0x80F8;
const REG_I2C_ADDRESS: u16 = 0x80F9;
const REG_COLORS_DIRECT_V2: u16 = 0x8100;
const REG_COLORS_EFFECT_V2: u16 = 0x8160;
const APPLY: u8 = 0x01;

const MODE_OFF: u8 = 0;
const MODE_BREATHING: u8 = 2;
const MODE_SPECTRUM: u8 = 4;
const MODE_RAINBOW: u8 = 5;

/// Free addresses the RAM controllers get moved to (all sticks start at 0x77).
pub const RAM_ADDRESSES: [u8; 16] =
    [0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x4F, 0x66, 0x67, 0x39, 0x3A, 0x3B, 0x3C, 0x3D];
pub const MOBO_ADDRESSES: [u8; 3] = [0x40, 0x4E, 0x4F];

fn reg_word(reg: u16) -> u16 {
    reg.swap_bytes()
}

fn read_reg(bus: &mut dyn SmBus, addr: u8, reg: u16) -> Result<u8> {
    bus.write_word_data(addr, 0x00, reg_word(reg))?;
    bus.read_byte_data(addr, 0x81)
}

fn write_reg(bus: &mut dyn SmBus, addr: u8, reg: u16, val: u8) -> Result<()> {
    bus.write_word_data(addr, 0x00, reg_word(reg))?;
    bus.write_byte_data(addr, 0x01, val)
}

fn write_block(bus: &mut dyn SmBus, addr: u8, reg: u16, data: &[u8]) -> Result<()> {
    bus.write_word_data(addr, 0x00, reg_word(reg))?;
    if bus.write_block_data(addr, 0x03, data).is_err() {
        for b in data {
            bus.write_byte_data(addr, 0x01, *b)?;
        }
    }
    Ok(())
}

/// True if an ENE controller answers at `addr` (identity register pattern A0..AF = 0..F).
pub fn probe(bus: &mut dyn SmBus, addr: u8) -> bool {
    if bus.read_byte(addr).is_err() && bus.read_byte_data(addr, 0x00).is_err() {
        return false;
    }
    for i in 0xA0u8..0xB0 {
        match bus.read_byte_data(addr, i) {
            Ok(v) if v == i - 0xA0 => {}
            _ => return false,
        }
    }
    let micron: Vec<u8> = (0..6).filter_map(|i| read_reg(bus, addr, REG_MICRON_CHECK + i).ok()).collect();
    micron != b"Micron"
}

/// Give each RAM stick's controller its own address (they all power up at 0x77).
/// Same sequence as OpenRGB; does nothing if 0x77 is empty (already remapped this boot).
pub fn remap_ram(bus: &mut dyn SmBus) {
    let mut idx: usize = 0;
    for slot in 0..8u8 {
        if bus.read_byte(0x77).is_err() {
            break;
        }
        // Next address with nothing on it.
        while idx < RAM_ADDRESSES.len() && bus.read_byte(RAM_ADDRESSES[idx]).is_ok() {
            idx += 1;
        }
        if idx >= RAM_ADDRESSES.len() {
            break;
        }
        let _ = write_reg(bus, 0x77, REG_SLOT_INDEX, slot);
        let _ = write_reg(bus, 0x77, REG_I2C_ADDRESS, RAM_ADDRESSES[idx] << 1);
        idx += 1;
    }
}

fn channel_name(ch: u8) -> &'static str {
    match ch {
        0x84 => "Audio",
        0x88 => "Backplate",
        0x85 => "Back I/O",
        0x82 | 0x83 => "Center",
        0x8A | 0x05 | 0x0E => "DRAM",
        0x8B => "PCIe",
        0x86 | 0x91 => "RGB Header",
        0x87 => "RGB Header 2",
        _ => "Lights",
    }
}

pub struct Ene {
    bus: SharedBus,
    bus_name: String,
    addr: u8,
    kind: DeviceKind,
    name: String,
    #[allow(dead_code)]
    pub version: String,
    direct_reg: u16,
    effect_reg: u16,
    zones: Vec<Zone>,
    rgb_headers: Vec<RgbHeader>,
    led_count: usize,
    in_direct: bool,
}

impl Ene {
    pub fn open(bus: SharedBus, addr: u8, kind: DeviceKind, name: String) -> Result<Self> {
        let (version, cfg, bus_name) = {
            let mut b = bus.lock();
            let mut v = Vec::new();
            for i in 0..16 {
                v.push(read_reg(b.as_mut(), addr, REG_DEVICE_NAME + i)?);
            }
            let version: String =
                v.iter().take_while(|&&c| c != 0).map(|&c| c as char).collect::<String>().trim().to_string();
            let mut cfg = [0u8; 64];
            for (i, c) in cfg.iter_mut().enumerate() {
                *c = read_reg(b.as_mut(), addr, REG_CONFIG_TABLE + i as u16)?;
            }
            (version, cfg, b.name())
        };

        // Register layout per controller generation (OpenRGB ENESMBusController ctor).
        let (direct_reg, effect_reg, channel_cfg, mut led_count) = match version.as_str() {
            "LED-0116" | "DIMM_LED-0102" | "DIMM_LED-0103" | "AUMA0-E8K4-0101" => {
                (REG_COLORS_DIRECT, REG_COLORS_EFFECT, 0x13, cfg[2])
            }
            "AUDA0-E6K5-0101" => (REG_COLORS_DIRECT_V2, REG_COLORS_EFFECT_V2, 0x13, cfg[2]),
            "AUMA0-E6K5-0104" | "AUMA0-E6K5-0105" | "AUMA0-E6K5-0106" => {
                (REG_COLORS_DIRECT_V2, REG_COLORS_EFFECT_V2, 0x1B, cfg[2])
            }
            "AUMA0-E6K5-0107" | "AUMA0-E6K5-1110" | "AUMA0-E6K5-1111" | "AUMA0-E6K5-1107"
            | "AUMA0-E6K5-1113" | "AUMA0-E6K5-1114" => {
                (REG_COLORS_DIRECT_V2, REG_COLORS_EFFECT_V2, 0x1B, cfg[3])
            }
            "AUMA0-E6K5-0008" => (REG_COLORS_DIRECT_V2, REG_COLORS_EFFECT_V2, 0x13, cfg[3]),
            // Unknown chip: refuse to drive it rather than write to unknown registers.
            other => bail!("unknown ENE controller '{other}' at 0x{addr:02X}"),
        };

        let mut zones: Vec<Zone> = Vec::new();
        let mut rgb_headers = Vec::new();
        let mut led_offset = 0;
        for z in 0..8 {
            let n = cfg[3 + z] as usize;
            if n == 0 {
                continue;
            }
            let ch = cfg[channel_cfg + z];
            if kind == DeviceKind::Motherboard && matches!(ch, 0x86 | 0x87 | 0x91) {
                for led_index in led_offset..led_offset + n {
                    if led_count != 0 && led_index >= led_count as usize {
                        break;
                    }
                    let number = rgb_headers.len() + 1;
                    rgb_headers.push(RgbHeader { number, led_index });
                    zones.push(Zone { name: format!("RGB Header {number}"), leds: 1 });
                }
            } else {
                let name = channel_name(ch);
                match zones.iter_mut().find(|x| x.name == name) {
                    Some(x) => x.leds += n,
                    None => zones.push(Zone { name: name.into(), leds: n }),
                }
            }
            led_offset += n;
        }
        let zone_total: usize = zones.iter().map(|z| z.leds).sum();
        if led_count == 0 {
            led_count = zone_total as u8;
        }
        if led_count == 0 {
            bail!("ENE controller at 0x{addr:02X} reports no LEDs");
        }
        if zones.is_empty() {
            zones.push(Zone { name: "Lights".into(), leds: led_count as usize });
        }
        Ok(Self {
            bus,
            bus_name,
            addr,
            kind,
            name,
            version,
            direct_reg,
            effect_reg,
            zones,
            rgb_headers,
            led_count: led_count as usize,
            in_direct: false,
        })
    }

    fn write(&self, reg: u16, val: u8) -> Result<()> {
        write_reg(self.bus.lock().as_mut(), self.addr, reg, val)
    }

    fn colors_to(&self, base: u16, colors: &[Rgb]) -> Result<()> {
        // ENE stores R, B, G.
        let mut bytes = Vec::with_capacity(self.led_count * 3);
        for i in 0..self.led_count {
            let c = colors.get(i).copied().unwrap_or_default();
            bytes.extend_from_slice(&[c.r, c.b, c.g]);
        }
        let mut b = self.bus.lock();
        for (i, chunk) in bytes.chunks(3).enumerate() {
            write_block(b.as_mut(), self.addr, base + (i * 3) as u16, chunk)?;
        }
        Ok(())
    }

    fn set_direct(&mut self, on: bool) -> Result<()> {
        self.write(REG_DIRECT, on as u8)?;
        self.write(REG_APPLY, APPLY)?;
        self.in_direct = on;
        Ok(())
    }
}

impl RgbDevice for Ene {
    fn id(&self) -> String {
        format!("ene-{}-{:02x}", self.bus_name.replace(' ', "").to_lowercase(), self.addr)
    }
    fn name(&self) -> String {
        self.name.clone()
    }
    fn brand(&self) -> String {
        let inferred = super::vendors::infer_brand_from_name(&self.name);
        if inferred != "Generic" {
            inferred
        } else if self.kind == DeviceKind::Gpu {
            "NVIDIA".into()
        } else {
            "ASUS".into()
        }
    }
    fn transport(&self) -> Transport {
        if self.kind == DeviceKind::Gpu {
            Transport::NvApi
        } else {
            Transport::SmBus
        }
    }
    fn model_key(&self) -> Option<String> {
        let u = self.name.to_ascii_uppercase();
        if self.kind == DeviceKind::Motherboard && u.contains("B450-F") {
            Some("b450f".into())
        } else if self.kind == DeviceKind::Gpu {
            Some("rtx3060".into())
        } else if self.kind == DeviceKind::Ram {
            Some("tridentz".into())
        } else {
            None
        }
    }
    fn kind(&self) -> DeviceKind {
        self.kind
    }
    fn capabilities(&self) -> DeviceCapabilities {
        DeviceCapabilities {
            direct_rgb: true,
            hardware_effects: true,
            identify_blink: true,
            ..Default::default()
        }
    }
    fn zones(&self) -> Vec<Zone> {
        self.zones.clone()
    }
    fn rgb_headers(&self) -> Vec<RgbHeader> {
        self.rgb_headers.clone()
    }
    fn led_count(&self) -> usize {
        self.led_count
    }

    fn set_leds(&mut self, colors: &[Rgb]) -> Result<()> {
        if !self.in_direct {
            self.set_direct(true)?;
        }
        self.colors_to(self.direct_reg, colors)
    }

    fn set_effect(&mut self, effect: Effect, speed: Speed) -> Result<()> {
        let speed = 4 - speed.min(4); // ENE: 0 = fastest .. 4 = slowest
        let (mode, color) = match effect {
            Effect::Static(c) => return self.set_leds(&vec![c; self.led_count]),
            Effect::Off => (MODE_OFF, None),
            Effect::Breathing(c) => (MODE_BREATHING, Some(c)),
            Effect::Spectrum => (MODE_SPECTRUM, None),
            Effect::Wave => (MODE_RAINBOW, None),
            // No hardware mode: the engine animates these; hold the base colour.
            other @ (Effect::Strobe(_)
            | Effect::Jump
            | Effect::Fade
            | Effect::StarryNight(_)
            | Effect::Comet(_)
            | Effect::FlashDash(_)) => {
                return self.set_leds(&vec![other.still_color(); self.led_count])
            }
        };
        if let Some(c) = color {
            self.colors_to(self.effect_reg, &vec![c; self.led_count])?;
            self.write(REG_APPLY, APPLY)?;
        }
        self.write(REG_MODE, mode)?;
        self.write(REG_SPEED, speed)?;
        self.write(REG_DIRECTION, 0)?;
        self.write(REG_APPLY, APPLY)?;
        std::thread::sleep(Duration::from_millis(1));
        self.set_direct(false)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::bus::{SmbusData, BLOCK_DATA, BYTE_DATA, READ, WORD_DATA, WRITE};
    use std::collections::BTreeMap;

    struct ConfigBus {
        pointer: u16,
        registers: BTreeMap<u16, u8>,
    }

    impl SmBus for ConfigBus {
        fn name(&self) -> String {
            "PIIX4 port 1".into()
        }

        fn xfer(&mut self, _addr: u8, rw: u8, cmd: u8, size: u8, data: &mut SmbusData) -> Result<()> {
            match (rw, cmd, size) {
                (WRITE, 0x00, WORD_DATA) => {
                    self.pointer = u16::from_be_bytes([data[0], data[1]]);
                }
                (READ, 0x81, BYTE_DATA) => {
                    data[0] = self.registers.get(&self.pointer).copied().unwrap_or(0);
                }
                (WRITE, 0x01, BYTE_DATA) => {
                    self.registers.insert(self.pointer, data[0]);
                    self.pointer += 1;
                }
                (WRITE, 0x03, BLOCK_DATA) => {
                    for byte in &data[1..=data[0] as usize] {
                        self.registers.insert(self.pointer, *byte);
                        self.pointer += 1;
                    }
                }
                _ => bail!("unexpected fixture transfer"),
            }
            Ok(())
        }
    }

    fn motherboard() -> Ene {
        let mut registers = BTreeMap::new();
        for (i, byte) in b"AUMA0-E6K5-0106".iter().enumerate() {
            registers.insert(REG_DEVICE_NAME + i as u16, *byte);
        }
        let mut cfg = [0u8; 64];
        cfg[2] = 5;
        cfg[3..6].copy_from_slice(&[3, 1, 1]);
        cfg[0x1B..0x1E].copy_from_slice(&[0x85, 0x86, 0x91]);
        for (i, byte) in cfg.iter().enumerate() {
            registers.insert(REG_CONFIG_TABLE + i as u16, *byte);
        }
        let bus: SharedBus = Arc::new(FairMutex::new(Box::new(ConfigBus { pointer: 0, registers })));
        Ene::open(bus, 0x4E, DeviceKind::Motherboard, "ROG STRIX B450-F GAMING".into()).unwrap()
    }

    pub(crate) fn motherboard_with_bus() -> (Ene, SharedBus) {
        let board = motherboard();
        let bus = board.bus.clone();
        (board, bus)
    }

    #[test]
    fn motherboard_exposes_both_rgb_headers_separately() {
        let board = motherboard();
        let zones: Vec<_> = board.zones().into_iter().map(|z| (z.name, z.leds)).collect();
        assert_eq!(zones, vec![("Back I/O".into(), 3), ("RGB Header 1".into(), 1), ("RGB Header 2".into(), 1)]);
        assert_eq!(board.led_count(), 5);
        assert_eq!(board.rgb_headers(), vec![RgbHeader { number: 1, led_index: 3 }, RgbHeader { number: 2, led_index: 4 }]);
    }

    #[test]
    #[ignore = "requires administrator privileges and PawnIO files; reads controller state without changing lighting"]
    fn live_rgb_header_state_readonly() -> Result<()> {
        use crate::bus::pawnio::Piix4;
        anyhow::ensure!(crate::detect::board_name() == "ROG STRIX B450-F GAMING", "this check is for the B450-F only");
        let bus: SharedBus = Arc::new(FairMutex::new(Box::new(Piix4::open(1)?)));
        let board = Ene::open(bus, 0x4E, DeviceKind::Motherboard, "ROG STRIX B450-F GAMING".into())?;
        println!("Controller={} LEDs={} Headers={:?}", board.version, board.led_count, board.rgb_headers);
        let mut bus = board.bus.lock();
        let cfg = (0..64).map(|i| read_reg(bus.as_mut(), board.addr, REG_CONFIG_TABLE + i)).collect::<Result<Vec<_>>>()?;
        println!("Configuration={cfg:02X?}");
        // ASUS SDK 2.03's Ec3572 backend exposes legacy channel metadata at
        // 0x80C0 and selects Direct separately at 0x8020 + channel * 0x10.
        // Read these without assuming that this firmware still uses them.
        let legacy = (0..32).map(|i| read_reg(bus.as_mut(), board.addr, 0x80C0 + i)).collect::<Result<Vec<_>>>()?;
        println!("ASUS SDK legacy configuration 0x80C0={legacy:02X?}");
        for channel in 0..8u16 {
            let base = REG_DIRECT + channel * 0x10;
            let state = (0..4).map(|i| read_reg(bus.as_mut(), board.addr, base + i)).collect::<Result<Vec<_>>>()?;
            println!("ASUS SDK channel {channel} controls 0x{base:04X}={state:02X?}");
        }
        for reg in [REG_DIRECT, REG_MODE, REG_SPEED, REG_DIRECTION] {
            println!("Register 0x{reg:04X}=0x{:02X}", read_reg(bus.as_mut(), board.addr, reg)?);
        }
        for base in [board.direct_reg, board.effect_reg] {
            for slot in 0..board.led_count {
                let reg = base + slot as u16 * 3;
                let r = read_reg(bus.as_mut(), board.addr, reg)?;
                let b = read_reg(bus.as_mut(), board.addr, reg + 1)?;
                let g = read_reg(bus.as_mut(), board.addr, reg + 2)?;
                println!("Bank 0x{base:04X} slot {slot}: RGB({r},{g},{b})");
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires administrator privileges, PawnIO files, an idle B450-F controller, and visual observation"]
    fn live_rgb_header_direct_vs_static_and_restore() -> Result<()> {
        use crate::bus::pawnio::Piix4;
        anyhow::ensure!(crate::detect::board_name() == "ROG STRIX B450-F GAMING", "this check is for the B450-F only");
        let bus: SharedBus = Arc::new(FairMutex::new(Box::new(Piix4::open(1)?)));
        let board = Ene::open(bus, 0x4E, DeviceKind::Motherboard, "ROG STRIX B450-F GAMING".into())?;
        anyhow::ensure!(board.version == "AUMA0-E6K5-0106" && board.rgb_headers.len() == 2 && board.led_count == 5, "unexpected controller configuration");
        let read_bank = |base: u16| -> Result<Vec<Rgb>> {
            let mut bus = board.bus.lock();
            (0..board.led_count).map(|slot| {
                let reg = base + slot as u16 * 3;
                let r = read_reg(bus.as_mut(), board.addr, reg)?;
                let b = read_reg(bus.as_mut(), board.addr, reg + 1)?;
                let g = read_reg(bus.as_mut(), board.addr, reg + 2)?;
                Ok(Rgb::new(r, g, b))
            }).collect()
        };
        let original_direct = read_bank(board.direct_reg)?;
        let original_effect = read_bank(board.effect_reg)?;
        let sdk_channels = std::env::var_os("RGBIT_ASUS_CHANNEL_TEST").is_some();
        let mut mode_regs = vec![REG_DIRECT, REG_MODE, REG_SPEED, REG_DIRECTION];
        if sdk_channels {
            let mut bus = board.bus.lock();
            anyhow::ensure!(read_reg(bus.as_mut(), board.addr, 0x80C1)? == 5, "unexpected ASUS SDK channel count");
            for channel in 0..5u16 {
                anyhow::ensure!(read_reg(bus.as_mut(), board.addr, 0x80C8 + channel)? == 0x31, "unexpected ASUS SDK channel layout");
                if channel != 0 {
                    mode_regs.push(REG_DIRECT + channel * 0x10);
                }
            }
        }
        let original_mode = mode_regs.into_iter().map(|reg| {
            read_reg(board.bus.lock().as_mut(), board.addr, reg).map(|value| (reg, value))
        }).collect::<Result<Vec<_>>>()?;
        let check = (|| -> Result<()> {
            if sdk_channels {
                for (name, color) in [
                    ("RED", Rgb::new(255, 0, 0)),
                    ("GREEN", Rgb::new(0, 255, 0)),
                    ("BLUE", Rgb::new(0, 0, 255)),
                ] {
                    board.colors_to(board.direct_reg, &vec![color; board.led_count])?;
                    for channel in 0..5u16 {
                        board.write(REG_DIRECT + channel * 0x10, 1)?;
                    }
                    board.write(REG_APPLY, APPLY)?;
                    anyhow::ensure!(read_bank(board.direct_reg)? == vec![color; board.led_count], "ASUS per-channel {name}: color register mismatch");
                    println!("ASUS PER-CHANNEL DIRECT: motherboard and both headers {name}, hold 8 seconds. Observe fan LEDs.");
                    std::thread::sleep(Duration::from_secs(8));
                    let mut bus = board.bus.lock();
                    for channel in 0..5u16 {
                        anyhow::ensure!(read_reg(bus.as_mut(), board.addr, REG_DIRECT + channel * 0x10)? == 1, "ASUS per-channel enable changed");
                    }
                }
                return Ok(());
            }
            if let Some(exe) = std::env::var_os("RGBIT_REFERENCE_EXE") {
                use std::os::windows::process::CommandExt;
                let config = std::env::var_os("RGBIT_REFERENCE_CONFIG").ok_or_else(|| anyhow::anyhow!("missing reference config"))?;
                for (name, hex, color) in [
                    ("RED", "FF0000", Rgb::new(255, 0, 0)),
                    ("BLUE", "0000FF", Rgb::new(0, 0, 255)),
                ] {
                    let output = std::process::Command::new(&exe)
                        .arg("--config").arg(&config)
                        .args(["--noautoconnect", "--loglevel", "6", "--device", "ROG STRIX B450-F GAMING", "--mode", "Static", "--color", hex])
                        .creation_flags(0x0800_0000)
                        .output()?;
                    anyhow::ensure!(output.status.success(), "OpenRGB reference command failed: {:?}", output.status);
                    anyhow::ensure!(read_bank(board.effect_reg)? == vec![color; board.led_count], "OpenRGB did not write {name} to the controller");
                    let mut bus = board.bus.lock();
                    anyhow::ensure!(read_reg(bus.as_mut(), board.addr, REG_DIRECT)? == 0 && read_reg(bus.as_mut(), board.addr, REG_MODE)? == 1, "OpenRGB did not select hardware Static mode");
                    drop(bus);
                    println!("OFFICIAL OPENRGB: motherboard and both headers {name}, hold 10 seconds. Observe fan LEDs.");
                    std::thread::sleep(Duration::from_secs(10));
                }
                return Ok(());
            }
            for (direct, label) in [(true, "DIRECT"), (false, "HARDWARE STATIC")] {
                for (name, color) in [
                    ("RED", Rgb::new(255, 0, 0)),
                    ("GREEN", Rgb::new(0, 255, 0)),
                    ("BLUE", Rgb::new(0, 0, 255)),
                ] {
                    let mut colors = original_direct.clone();
                    for header in &board.rgb_headers {
                        colors[header.led_index] = color;
                    }
                    let base = if direct { board.direct_reg } else { board.effect_reg };
                    board.colors_to(base, &colors)?;
                    if !direct {
                        board.write(REG_MODE, 1)?;
                        board.write(REG_SPEED, 2)?;
                        board.write(REG_DIRECTION, 0)?;
                    }
                    board.write(REG_DIRECT, direct as u8)?;
                    board.write(REG_APPLY, APPLY)?;
                    anyhow::ensure!(read_bank(base)? == colors, "{label} {name}: color register mismatch");
                    println!("{label}: both headers {name}, hold 6 seconds");
                    std::thread::sleep(Duration::from_secs(6));
                    anyhow::ensure!(read_bank(base)? == colors, "{label} {name}: colors were overwritten");
                    let mut bus = board.bus.lock();
                    anyhow::ensure!(read_reg(bus.as_mut(), board.addr, REG_DIRECT)? == direct as u8, "{label}: direct mode changed");
                    if !direct {
                        anyhow::ensure!(read_reg(bus.as_mut(), board.addr, REG_MODE)? == 1, "hardware static mode changed");
                    }
                }
            }
            Ok(())
        })();
        let restore = (|| -> Result<()> {
            board.colors_to(board.direct_reg, &original_direct)?;
            board.colors_to(board.effect_reg, &original_effect)?;
            for &(reg, value) in &original_mode {
                board.write(reg, value)?;
            }
            board.write(REG_APPLY, APPLY)?;
            anyhow::ensure!(read_bank(board.direct_reg)? == original_direct, "direct bank restore failed");
            anyhow::ensure!(read_bank(board.effect_reg)? == original_effect, "effect bank restore failed");
            for &(reg, value) in &original_mode {
                anyhow::ensure!(read_reg(board.bus.lock().as_mut(), board.addr, reg)? == value, "mode register restore failed");
            }
            Ok(())
        })();
        restore?;
        println!("Both color banks and all original mode registers restored. Physical light response requires user observation.");
        check
    }

    #[test]
    #[ignore = "requires administrator privileges, PawnIO files, and the B450-F lighting controller idle"]
    fn live_rgb_header_registers_roundtrip_and_restore() -> Result<()> {
        use crate::bus::pawnio::Piix4;
        anyhow::ensure!(crate::detect::board_name() == "ROG STRIX B450-F GAMING", "this check is for the B450-F only");
        let bus: SharedBus = Arc::new(FairMutex::new(Box::new(Piix4::open(1)?)));
        anyhow::ensure!(probe(bus.lock().as_mut(), 0x4E), "no ENE controller at port 1, address 0x4E");
        let mut board = Ene::open(bus.clone(), 0x4E, DeviceKind::Motherboard, "ROG STRIX B450-F GAMING".into())?;
        anyhow::ensure!(board.rgb_headers.len() == 2 && board.led_count == 5, "unexpected controller configuration");
        let read_colors = |board: &Ene| -> Result<Vec<Rgb>> {
            let mut bus = board.bus.lock();
            (0..board.led_count).map(|i| {
                let reg = board.direct_reg + (i * 3) as u16;
                let r = read_reg(bus.as_mut(), board.addr, reg)?;
                let b = read_reg(bus.as_mut(), board.addr, reg + 1)?;
                let g = read_reg(bus.as_mut(), board.addr, reg + 2)?;
                Ok(Rgb::new(r, g, b))
            }).collect()
        };
        let was_direct = read_reg(board.bus.lock().as_mut(), board.addr, REG_DIRECT)? != 0;
        let original_mode = [REG_MODE, REG_SPEED, REG_DIRECTION].into_iter().map(|reg| {
            read_reg(board.bus.lock().as_mut(), board.addr, reg).map(|value| (reg, value))
        }).collect::<Result<Vec<_>>>()?;
        let original = read_colors(&board)?;
        let device = Ene::open(bus, 0x4E, DeviceKind::Motherboard, board.name())?;
        let (engine, worker) = crate::engine::Engine::with_test_device(Box::new(device));
        let info = engine.devices().remove(0);
        let wait_for_colors = |expected: &[Rgb]| -> Result<()> {
            let deadline = std::time::Instant::now() + Duration::from_secs(3);
            loop {
                if read_colors(&board)? == expected {
                    return Ok(());
                }
                if let Some(error) = info.last_error.lock().unwrap().as_ref() {
                    bail!("motherboard worker: {error}");
                }
                anyhow::ensure!(std::time::Instant::now() < deadline, "RGB header registers did not match {expected:?}");
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        let check = (|| -> Result<()> {
            for (first, second) in [
                (Rgb::new(255, 0, 0), Rgb::new(0, 0, 255)),
                (Rgb::BLACK, Rgb::new(0, 255, 0)),
                (Rgb::new(0, 0, 255), Rgb::BLACK),
            ] {
                let mut expected = original.clone();
                expected[board.rgb_headers[0].led_index] = first;
                expected[board.rgb_headers[1].led_index] = second;
                engine.send(&info.id, crate::engine::Cmd::Board(crate::engine::BoardLighting {
                    effect: Effect::Off,
                    brightness: 1.0,
                    speed: 2,
                    leds: Some(original.clone()),
                    headers: board.rgb_headers.iter().zip([first, second]).map(|(header, color)| {
                        crate::engine::HeaderLighting {
                            led_index: header.led_index,
                            effect: Effect::Static(color),
                            speed: 2,
                        }
                    }).collect(),
                }));
                wait_for_colors(&expected)?;
                anyhow::ensure!(read_reg(board.bus.lock().as_mut(), board.addr, REG_DIRECT)? == 1, "direct output mode not enabled");
                println!("Live worker -> {}: header 1={first:?}, header 2={second:?}; onboard colors unchanged", board.version);
                std::thread::sleep(Duration::from_secs(2));
                wait_for_colors(&expected)?;
            }
            engine.send(&info.id, crate::engine::Cmd::Effect(Effect::Off, 0));
            let deadline = std::time::Instant::now() + Duration::from_secs(3);
            loop {
                let mut bus = board.bus.lock();
                if read_reg(bus.as_mut(), board.addr, REG_DIRECT)? == 0 && read_reg(bus.as_mut(), board.addr, REG_MODE)? == MODE_OFF {
                    break;
                }
                drop(bus);
                anyhow::ensure!(std::time::Instant::now() < deadline, "Lights off did not reach the controller");
                std::thread::sleep(Duration::from_millis(10));
            }
            println!("Live Lights off command verified in controller mode registers");
            Ok(())
        })();
        drop(engine);
        let worker_stopped = worker.join();
        let restore = (|| -> Result<()> {
            board.colors_to(board.direct_reg, &original)?;
            for &(reg, value) in &original_mode {
                board.write(reg, value)?;
            }
            board.set_direct(was_direct)
        })();
        restore?;
        anyhow::ensure!(read_colors(&board)? == original, "original RGB values were not restored");
        anyhow::ensure!((read_reg(board.bus.lock().as_mut(), board.addr, REG_DIRECT)? != 0) == was_direct, "original mode was not restored");
        for (reg, value) in original_mode {
            anyhow::ensure!(read_reg(board.bus.lock().as_mut(), board.addr, reg)? == value, "original register 0x{reg:04X} was not restored");
        }
        println!("Original motherboard colors and mode restored");
        anyhow::ensure!(worker_stopped.is_ok(), "motherboard worker panicked");
        check
    }
}
