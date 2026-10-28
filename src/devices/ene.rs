//! ENE (ASUS Aura) SMBus lighting controllers: motherboard, RAM sticks and ASUS GPUs.
//! Ported from OpenRGB ENESMBusController / ENESMBusControllerDetect.

use super::{DeviceKind, Effect, RgbDevice, Speed, Zone};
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
    pub version: String,
    direct_reg: u16,
    effect_reg: u16,
    zones: Vec<Zone>,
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
        for z in 0..8 {
            let n = cfg[3 + z] as usize;
            if n == 0 {
                continue;
            }
            let name = channel_name(cfg[channel_cfg + z]);
            match zones.iter_mut().find(|x| x.name == name) {
                Some(x) => x.leds += n,
                None => zones.push(Zone { name: name.into(), leds: n }),
            }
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
    fn kind(&self) -> DeviceKind {
        self.kind
    }
    fn zones(&self) -> Vec<Zone> {
        self.zones.clone()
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
