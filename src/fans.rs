//! Fan speeds, temperatures and fan control from the motherboard's ITE IT8665E
//! hardware monitor, through PawnIO's LpcIO module. Register map and the
//! manual-PWM / restore sequence follow LibreHardwareMonitor's IT87XX driver.
//!
//! Safety: fans start in BIOS control; manual duty has a floor (higher for the CPU
//! header); if the CPU passes OVERHEAT_C every manual fan goes to 100%; BIOS control
//! is restored on quit.

use crate::bus::pawnio::LpcIo;
use anyhow::{bail, Result};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

const ISA_MUTEX: &[u8] = b"Global\\Access_ISABUS.HTP.Method\0";

struct IsaLock {
    handle: windows_sys::Win32::Foundation::HANDLE,
    owned: bool,
}
impl IsaLock {
    fn take() -> Self {
        use windows_sys::Win32::System::Threading::{CreateMutexA, WaitForSingleObject};
        let handle = unsafe { CreateMutexA(std::ptr::null(), 0, ISA_MUTEX.as_ptr()) };
        let result = if handle.is_null() {
            u32::MAX
        } else {
            unsafe { WaitForSingleObject(handle, 2000) }
        };
        Self {
            handle,
            owned: result == 0 || result == 0x80,
        }
    }
    fn check(&self) -> Result<()> {
        anyhow::ensure!(
            self.owned,
            "The sensor bus is busy or unavailable. Close competing monitoring software and retry."
        );
        Ok(())
    }
}
impl Drop for IsaLock {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                if self.owned {
                    windows_sys::Win32::System::Threading::ReleaseMutex(self.handle);
                }
                windows_sys::Win32::Foundation::CloseHandle(self.handle);
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Reading {
    pub chip: String,
    pub fans: Vec<(String, u32)>,
    pub temps: Vec<(String, i32)>,
    /// True only when manual PWM writes are verified safe on this chip (ITE IT8665E).
    pub writable: bool,
}

/// Chip IDs supported by the ITE IT86xx/IT87xx Super I/O reader.
pub fn ite_is_supported(chip_id: u16) -> bool {
    matches!(chip_id, 0x8655 | 0x8665 | 0x8686 | 0x8688 | 0x8689 | 0x8728 | 0x8792)
}

/// Only IT8665E has verified manual PWM register mappings; all other chips are strictly read-only.
pub fn ite_is_writable(chip_id: u16) -> bool {
    chip_id == 0x8665
}

/// Model lookup for supported Nuvoton NCT67xx Super I/O chips (always strictly read-only).
pub fn nuvoton_chip_name(id: u16) -> Option<&'static str> {
    match id & 0xFFF0 {
        0xD420 => return Some("Nuvoton NCT6796D"),
        0xD450 => return Some("Nuvoton NCT6797D"),
        _ => {}
    }
    match (id >> 8) as u8 {
        0xB4 => Some("Nuvoton NCT6775F"),
        0xC3 => Some("Nuvoton NCT6776F"),
        0xC5 => Some("Nuvoton NCT6779D"),
        0xC8 => Some("Nuvoton NCT6791D"),
        0xC9 => Some("Nuvoton NCT6792D"),
        0xD1 => Some("Nuvoton NCT6793D"),
        0xD3 => Some("Nuvoton NCT6795D"),
        0xD4 => Some("Nuvoton NCT6796D"),
        0xD5 => Some("Nuvoton NCT6798D"),
        0xD8 => Some("Nuvoton NCT6799D"),
        _ => None,
    }
}

/// Decode a Nuvoton 16-bit big-endian direct RPM register pair.
/// Returns 0 for disconnected or invalid readings (`0x0000`, `0xFFFF`, or stopped-tach noise).
pub fn decode_nuvoton_rpm(hi: u8, lo: u8) -> u32 {
    let rpm = ((hi as u32) << 8) | (lo as u32);
    if rpm < 50 || rpm == 0xFFFF || rpm > 25_000 {
        0
    } else {
        rpm
    }
}

/// Decode a Nuvoton signed temperature register (`msb` signed °C, optional `lsb` bit 7 = +0.5 °C).
/// Rejects sensor open-circuit / sentinel readings (`-128 °C` / `127 °C` and out-of-range values).
pub fn decode_nuvoton_temp_c(msb: u8, lsb_half: Option<u8>) -> Option<f32> {
    if msb == 0x80 || msb == 0x7F {
        return None;
    }
    let whole = msb as i8 as i32;
    let half = match lsb_half {
        Some(b) if (b & 0x80) != 0 => 1,
        _ => 0,
    };
    let c = ((whole << 1) | half) as f32 * 0.5;
    if (-55.0..=125.0).contains(&c) {
        Some(c)
    } else {
        None
    }
}

/// Decode a Nuvoton temperature into a rounded operational motherboard reading (`1..125 °C`).
pub fn decode_nuvoton_temp_i32(msb: u8, lsb_half: Option<u8>) -> Option<i32> {
    let c = decode_nuvoton_temp_c(msb, lsb_half)?;
    let rounded = c.round() as i32;
    (1..125).contains(&rounded).then_some(rounded)
}

/// ITE IT87xx hardware monitor (IT8665E on the ROG STRIX B450-F).
pub struct Ite {
    io: LpcIo,
    base: u16,
    pub chip_id: u16,
}

impl Ite {
    pub fn open() -> Result<Self> {
        for slot in 0..2u8 {
            let port: u16 = if slot == 0 { 0x2E } else { 0x4E };
            let Ok(io) = LpcIo::open(slot) else { continue };
            let _l = IsaLock::take();
            // ITE "MB PnP mode" key.
            _l.check()?;
            for b in [0x87u8, 0x01, 0x55, if port == 0x2E { 0x55 } else { 0xAA }] {
                io.pio_outb(port, b)?;
            }
            let id = ((io.sio_inb(0x20)? as u16) << 8) | io.sio_inb(0x21)? as u16;
            if id >> 12 != 0x8 {
                // Not ITE; leave config mode alone (ITE exit doesn't apply).
                continue;
            }
            let _ = io.find_bars();
            io.sio_outb(0x07, 0x04)?; // logical device 4 = environment controller
            let base = ((io.sio_inb(0x60)? as u16) << 8) | io.sio_inb(0x61)? as u16;
            io.sio_outb(0x02, 0x02)?; // exit config mode
            anyhow::ensure!(
                ite_is_supported(id),
                "Unsupported ITE chip {id:04X}; fan control unavailable"
            );
            if base == 0 || base == 0xFFFF {
                bail!("ITE {id:04X}: no hardware monitor address");
            }
            return Ok(Self { io, base, chip_id: id });
        }
        bail!("no supported Super I/O chip found (ITE expected)")
    }

    /// Read a hardware-monitor register (index at base+5, data at base+6).
    /// Returns None if the chip didn't latch the index (another tool raced us).
    fn reg(&self, r: u8) -> Result<Option<u8>> {
        self.io.pio_outb(self.base + 5, r)?;
        let v = self.io.pio_inb(self.base + 6)?;
        Ok((self.io.pio_inb(self.base + 5)? == r).then_some(v))
    }

    fn write_reg(&self, r: u8, v: u8) -> Result<()> {
        self.io.pio_outb(self.base + 5, r)?;
        self.io.pio_outb(self.base + 6, v)?;
        let _ = self.io.pio_inb(self.base + 5)?;
        Ok(())
    }

    /// IT8665E needs bank 0 (bits 5-6 of register 0x06) before reading sensors.
    fn select_bank0(&self) -> Result<()> {
        if let Some(b) = self.reg(BANK_REG)? {
            if b & 0x60 != 0 {
                self.write_reg(BANK_REG, b & 0x9F)?;
            }
        } else {
            bail!("Sensor bank read was interrupted by another tool");
        }
        Ok(())
    }

    pub fn read(&self) -> Result<Reading> {
        let _l = IsaLock::take();
        _l.check()?;
        self.read_locked()
    }

    /// Caller holds the ISA bus lock.
    fn read_locked(&self) -> Result<Reading> {
        self.select_bank0()?;
        // Which tach inputs are enabled (fans 4-5 via 0x0C bits 4-5, fan 6 via 0x0B bit 3).
        let m0c = self.reg(0x0C)?.unwrap_or(0xFF);
        let m0b = self.reg(0x0B)?.unwrap_or(0xFF);
        let enabled = [true, true, true, m0c & 0x10 != 0, m0c & 0x20 != 0, m0b & 0x08 != 0];
        let mut fans = Vec::new();
        for i in 0..6 {
            let rpm = match (enabled[i], self.reg(FAN_LO[i])?, self.reg(FAN_HI[i])?) {
                (true, Some(lo), Some(hi)) => {
                    let count = lo as u32 | (hi as u32) << 8;
                    if count > 0x3F && count < 0xFFFF {
                        1_350_000 / (count * 2)
                    } else {
                        0
                    }
                }
                _ => 0,
            };
            fans.push((FAN_NAMES[i].to_string(), rpm));
        }
        let mut temps = Vec::new();
        for i in 0..6u8 {
            if let Some(v) = self.reg(TEMP_BASE + i)? {
                let t = v as i8 as i32;
                if t > 0 && t < 127 {
                    temps.push((TEMP_NAMES[i as usize].to_string(), t));
                }
            }
        }
        Ok(Reading {
            chip: format!("ITE IT{:04X}", self.chip_id),
            fans,
            temps,
            writable: ite_is_writable(self.chip_id),
        })
    }
}

/// Nuvoton NCT67xx hardware monitor (strictly read-only telemetry via PawnIO LpcIO).
pub struct Nuvoton {
    io: LpcIo,
    base: u16,
    pub chip_id: u16,
    pub chip_name: &'static str,
}

const NUVOTON_BANK_REG: u8 = 0x4E;
const NUVOTON_FAN_REGS_BANK4: [(u8, u8); 5] = [
    (0xC0, 0xC1),
    (0xC2, 0xC3),
    (0xC4, 0xC5),
    (0xC6, 0xC7),
    (0xC8, 0xC9),
];
const NUVOTON_FAN_REGS_BANK6: [(u8, u8); 5] = [
    (0x56, 0x57),
    (0x58, 0x59),
    (0x5A, 0x5B),
    (0x5C, 0x5D),
    (0x5E, 0x5F),
];

impl Nuvoton {
    pub fn open() -> Result<Self> {
        for slot in 0..2u8 {
            let port: u16 = if slot == 0 { 0x2E } else { 0x4E };
            let Ok(io) = LpcIo::open(slot) else { continue };
            let _l = IsaLock::take();
            _l.check()?;
            // Winbond / Nuvoton Extended Function Mode entry key: 0x87 twice.
            io.pio_outb(port, 0x87)?;
            io.pio_outb(port, 0x87)?;
            let id = match (io.sio_inb(0x20), io.sio_inb(0x21)) {
                (Ok(hi), Ok(lo)) => ((hi as u16) << 8) | (lo as u16),
                (Err(e), _) | (_, Err(e)) => {
                    let _ = io.pio_outb(port, 0xAA);
                    return Err(e);
                }
            };
            let Some(chip_name) = nuvoton_chip_name(id) else {
                if id != 0x0000 && id != 0xFFFF {
                    let _ = io.pio_outb(port, 0xAA);
                }
                continue;
            };
            let _ = io.find_bars();
            let base_res = io
                .sio_outb(0x07, 0x0B) // LDN 0x0B = Hardware Monitor
                .and_then(|_| Ok(((io.sio_inb(0x60)? as u16) << 8) | io.sio_inb(0x61)? as u16));
            let _ = io.pio_outb(port, 0xAA); // Exit Extended Function Mode
            let base = base_res?;
            if base == 0 || base == 0xFFFF {
                bail!("{chip_name}: no hardware monitor address");
            }
            return Ok(Self {
                io,
                base,
                chip_id: id,
                chip_name,
            });
        }
        bail!("no supported Nuvoton NCT67xx Super I/O chip found")
    }

    pub fn is_writable(&self) -> bool {
        false
    }

    fn select_bank(&self, bank: u8) -> Result<()> {
        self.io.pio_outb(self.base + 5, NUVOTON_BANK_REG)?;
        self.io.pio_outb(self.base + 6, bank)?;
        Ok(())
    }

    /// Read a bank-switched HWM register (index at base+5, data at base+6).
    /// Returns None if another tool raced the index register.
    fn read_bank_reg(&self, bank: u8, reg: u8) -> Result<Option<u8>> {
        self.select_bank(bank)?;
        self.io.pio_outb(self.base + 5, reg)?;
        let v = self.io.pio_inb(self.base + 6)?;
        Ok((self.io.pio_inb(self.base + 5)? == reg).then_some(v))
    }

    pub fn read(&self) -> Result<Reading> {
        let _l = IsaLock::take();
        _l.check()?;
        self.read_locked()
    }

    /// Caller holds the ISA bus lock. Strictly read-only: never writes PWM/control registers.
    fn read_locked(&self) -> Result<Reading> {
        let legacy_bank6 = matches!((self.chip_id >> 8) as u8, 0xB4 | 0xC3);
        let (fan_bank, fan_regs) = if legacy_bank6 {
            (6u8, &NUVOTON_FAN_REGS_BANK6)
        } else {
            (4u8, &NUVOTON_FAN_REGS_BANK4)
        };

        let mut fans = Vec::with_capacity(fan_regs.len());
        for (i, &(hi_reg, lo_reg)) in fan_regs.iter().enumerate() {
            let rpm = match (
                self.read_bank_reg(fan_bank, hi_reg)?,
                self.read_bank_reg(fan_bank, lo_reg)?,
            ) {
                (Some(hi), Some(lo)) => decode_nuvoton_rpm(hi, lo),
                _ => 0,
            };
            fans.push((FAN_NAMES[i].to_string(), rpm));
        }

        let mut temps = Vec::new();
        // Bank 1 0x50/0x51: CPUTIN (9-bit signed half-degree).
        let cpu_tin = match (
            self.read_bank_reg(1, 0x50)?,
            self.read_bank_reg(1, 0x51)?,
        ) {
            (Some(msb), lsb) => decode_nuvoton_temp_i32(msb, lsb),
            _ => None,
        };
        if let Some(t) = cpu_tin {
            temps.push((TEMP_NAMES[0].to_string(), t));
        }
        // Bank 0 0x27: SYSTIN (8-bit signed motherboard temperature).
        if let Some(msb) = self.read_bank_reg(0, 0x27)? {
            if let Some(t) = decode_nuvoton_temp_i32(msb, None) {
                temps.push((TEMP_NAMES[1].to_string(), t));
            }
        }
        // Bank 2 0x50/0x51: AUXTIN0 (9-bit signed half-degree).
        if let (Some(msb), lsb) = (
            self.read_bank_reg(2, 0x50)?,
            self.read_bank_reg(2, 0x51)?,
        ) {
            if let Some(t) = decode_nuvoton_temp_i32(msb, lsb) {
                temps.push((TEMP_NAMES[2].to_string(), t));
            }
        }
        // Bank 4 0x90: PECI/TSI sensor on NCT6779D+ (fallback for CPU or extra Temp 4).
        if !legacy_bank6 {
            if let Some(msb) = self.read_bank_reg(4, 0x90)? {
                if let Some(t) = decode_nuvoton_temp_i32(msb, None) {
                    if cpu_tin.is_none() {
                        temps.insert(0, (TEMP_NAMES[0].to_string(), t));
                    } else {
                        temps.push((TEMP_NAMES[3].to_string(), t));
                    }
                }
            }
        }

        // Leave the hardware monitor on Bank 0 for other monitoring tools.
        let _ = self.select_bank(0);

        Ok(Reading {
            chip: format!("{} (read-only)", self.chip_name),
            fans,
            temps,
            writable: false,
        })
    }
}

/// Supported motherboard Super I/O sensor backends.
pub enum SuperIo {
    Ite(Ite),
    Nuvoton(Nuvoton),
}

impl SuperIo {
    pub fn open() -> Result<Self> {
        match Ite::open() {
            Ok(ite) => Ok(Self::Ite(ite)),
            Err(ite_err) => match Nuvoton::open() {
                Ok(nuv) => Ok(Self::Nuvoton(nuv)),
                Err(_) => Err(ite_err),
            },
        }
    }

    pub fn is_writable(&self) -> bool {
        match self {
            Self::Ite(c) => ite_is_writable(c.chip_id),
            Self::Nuvoton(c) => c.is_writable(),
        }
    }

    pub fn chip_label(&self) -> String {
        match self {
            Self::Ite(c) => format!("ITE IT{:04X}", c.chip_id),
            Self::Nuvoton(c) => c.chip_name.to_string(),
        }
    }

    pub fn read(&self) -> Result<Reading> {
        match self {
            Self::Ite(c) => c.read(),
            Self::Nuvoton(c) => c.read(),
        }
    }

    fn read_locked(&self) -> Result<Reading> {
        match self {
            Self::Ite(c) => c.read_locked(),
            Self::Nuvoton(c) => c.read_locked(),
        }
    }

    fn take_control(&self, fan: usize, saved: &mut BTreeMap<usize, Saved>) -> Result<()> {
        match self {
            Self::Ite(c) => c.take_control(fan, saved),
            Self::Nuvoton(c) => bail!(
                "Read-only monitoring on {}; manual PWM is disabled for safety",
                c.chip_name
            ),
        }
    }

    fn set_duty(&self, fan: usize, pct: u8) -> Result<()> {
        match self {
            Self::Ite(c) => c.set_duty(fan, pct),
            Self::Nuvoton(c) => bail!(
                "Read-only monitoring on {}; manual PWM is disabled for safety",
                c.chip_name
            ),
        }
    }

    fn restore(&self, fan: usize, saved: &mut BTreeMap<usize, Saved>) -> Result<()> {
        match self {
            Self::Ite(c) => c.restore(fan, saved),
            Self::Nuvoton(_) => Ok(()),
        }
    }
}

const BANK_REG: u8 = 0x06;
const TEMP_BASE: u8 = 0x29;
// 16-bit tach counters (low, high). IT8665E uses the "alt" 6th-fan registers 0x93/0x94.
const FAN_LO: [u8; 6] = [0x0D, 0x0E, 0x0F, 0x80, 0x82, 0x93];
const FAN_HI: [u8; 6] = [0x18, 0x19, 0x1A, 0x81, 0x83, 0x94];

// Fan control registers (IT8665E).
const MAIN_CTRL: u8 = 0x13; // bits 0-2: PWM enable for fans 1-3
const PWM_CTRL: [u8; 6] = [0x15, 0x16, 0x17, 0x1E, 0x1F, 0x92]; // bit 7 set = automatic
const PWM_DUTY: [u8; 6] = [0x63, 0x6B, 0x73, 0x7B, 0xA3, 0xAB]; // 8-bit duty

/// Generic motherboard fan header labels (users can rename any header in Settings / Cooling).
pub const FAN_NAMES: [&str; 6] = [
    "CPU Fan",
    "Fan Header 2",
    "Fan Header 3",
    "Fan Header 4",
    "Fan Header 5",
    "Fan Header 6",
];
pub const TEMP_NAMES: [&str; 6] = ["CPU", "Motherboard", "Chipset", "Temp 4", "Temp 5", "Temp 6"];

/// Lowest manual duty allowed, per fan (CPU header usually carries the CPU cooler/pump).
pub fn min_duty(fan: usize) -> u8 {
    if fan == 0 {
        60
    } else {
        30
    }
}
pub const OVERHEAT_C: i32 = 85;
pub const COOLED_C: i32 = 75;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FanMode {
    /// BIOS / Q-Fan (or GPU VBIOS) controls this fan.
    Auto,
    /// Fixed duty in percent.
    Fixed(u8),
    /// 4-point temperature (°C) -> duty (%) curve evaluated every 2 s.
    Curve([(i32, u8); 4]),
}

pub const GPU_OVERHEAT_C: i32 = 83;
pub const GPU_COOLED_C: i32 = 73;

pub fn default_curve(fan: usize) -> [(i32, u8); 4] {
    let floor = min_duty(fan);
    [(35, floor), (55, (floor + 15).min(100)), (70, 88), (80, 100)]
}

pub fn aggressive_curve(fan: usize) -> [(i32, u8); 4] {
    let floor = min_duty(fan).max(70);
    [(30, floor), (45, 85), (60, 96), (72, 100)]
}

pub fn gpu_curve_balanced() -> [(i32, u8); 4] {
    [(40, 45), (55, 65), (68, 85), (78, 100)]
}

pub fn gpu_curve_aggressive() -> [(i32, u8); 4] {
    [(35, 60), (50, 80), (62, 95), (72, 100)]
}

/// Piecewise linear interpolation across 4 `(temp_c, duty_pct)` points.
pub fn eval_curve(points: &[(i32, u8); 4], temp_c: i32) -> u8 {
    let mut pts = *points;
    pts.sort_by_key(|(t, _)| *t);
    if temp_c <= pts[0].0 {
        return pts[0].1.min(100);
    }
    if temp_c >= pts[3].0 {
        return pts[3].1.min(100);
    }
    for w in pts.windows(2) {
        let (t0, d0) = w[0];
        let (t1, d1) = w[1];
        if temp_c <= t1 {
            if t1 <= t0 {
                return d1.min(100);
            }
            let frac = (temp_c - t0) as f32 / (t1 - t0) as f32;
            let duty = d0 as f32 + (d1 as f32 - d0 as f32) * frac;
            return duty.round().clamp(0.0, 100.0) as u8;
        }
    }
    pts[3].1.min(100)
}

#[derive(Clone, Copy, Default)]
struct Saved {
    ctrl: u8,
    duty: u8,
    main: u8,
}

impl Ite {
    fn take_control(&self, fan: usize, saved: &mut BTreeMap<usize, Saved>) -> Result<()> {
        anyhow::ensure!(
            ite_is_writable(self.chip_id),
            "Read-only monitoring on ITE IT{:04X}; manual PWM is disabled for safety",
            self.chip_id
        );
        if !saved.contains_key(&fan) {
            let original = Saved {
                ctrl: self
                    .reg(PWM_CTRL[fan])?
                    .ok_or_else(|| anyhow::anyhow!("PWM mode read was interrupted"))?,
                duty: self
                    .reg(PWM_DUTY[fan])?
                    .ok_or_else(|| anyhow::anyhow!("PWM duty read was interrupted"))?,
                main: self
                    .reg(MAIN_CTRL)?
                    .ok_or_else(|| anyhow::anyhow!("Fan enable read was interrupted"))?,
            };
            saved.insert(fan, original);
        }
        if fan < 3 {
            let main = self
                .reg(MAIN_CTRL)?
                .ok_or_else(|| anyhow::anyhow!("Fan enable read was interrupted"))?;
            self.write_reg(MAIN_CTRL, main | (1 << fan))?;
        }
        let ctrl = self
            .reg(PWM_CTRL[fan])?
            .ok_or_else(|| anyhow::anyhow!("PWM mode read was interrupted"))?;
        self.write_reg(PWM_CTRL[fan], ctrl & 0x7f)?;
        anyhow::ensure!(
            self.reg(PWM_CTRL[fan])?.is_some_and(|v| v & 0x80 == 0),
            "Manual fan control did not stick"
        );
        Ok(())
    }

    fn set_duty(&self, fan: usize, pct: u8) -> Result<()> {
        let v = ((pct.min(100) as u32 * 255 + 50) / 100) as u8;
        self.write_reg(PWM_DUTY[fan], v)?;
        anyhow::ensure!(
            self.reg(PWM_DUTY[fan])? == Some(v),
            "Fan header {}: PWM write did not stick",
            fan + 1
        );
        Ok(())
    }

    fn restore(&self, fan: usize, saved: &mut BTreeMap<usize, Saved>) -> Result<()> {
        if let Some(s) = saved.get(&fan).copied() {
            self.write_reg(PWM_CTRL[fan], s.ctrl)?;
            if fan < 3 {
                if let Some(cur) = self.reg(MAIN_CTRL)? {
                    let want = (cur & !(1 << fan)) | (s.main & (1 << fan));
                    if want != cur {
                        self.write_reg(MAIN_CTRL, want)?;
                    }
                }
            }
            self.write_reg(PWM_DUTY[fan], s.duty)?;
            anyhow::ensure!(
                self.reg(PWM_CTRL[fan])? == Some(s.ctrl),
                "Fan header {}: could not restore BIOS mode",
                fan + 1
            );
            saved.remove(&fan);
        }
        Ok(())
    }
}

pub enum FanCmd {
    Modes {
        board: BTreeMap<u8, FanMode>,
        gpu: BTreeMap<u32, FanMode>,
    },
    /// Give every fan (motherboard + GPU) back to BIOS/VBIOS control, then stop.
    RestoreAll(Sender<std::result::Result<(), String>>),
}

#[derive(Clone, Default)]
pub struct Status {
    pub reading: Option<Result<Reading, String>>,
    pub gpu: Option<crate::bus::nvapi::GpuCoolingStatus>,
    pub gpus: Vec<crate::bus::nvapi::GpuCoolingStatus>,
    pub overheat: bool,
    pub gpu_overheat: bool,
    pub control_errors: Vec<String>,
}

/// Owns the chip on a background thread: reads every 2 s, applies motherboard + GPU fan modes.
pub struct FanPanel {
    tx: Option<Sender<FanCmd>>,
    rx: Option<Receiver<Status>>,
    pub status: Status,
    preview: bool,
}

impl Default for FanPanel {
    fn default() -> Self {
        Self {
            tx: None,
            rx: None,
            status: Status::default(),
            preview: false,
        }
    }
}

fn worker(wake: Box<dyn Fn() + Send>, cmds: Receiver<FanCmd>, out: Sender<Status>) {
    let chip = SuperIo::open();
    let mut modes: BTreeMap<u8, FanMode> = BTreeMap::new();
    let mut gpu_modes: BTreeMap<u32, FanMode> = BTreeMap::new();
    let mut saved: BTreeMap<usize, Saved> = BTreeMap::new();
    let mut gpu_taken: std::collections::BTreeSet<u32> = std::collections::BTreeSet::new();
    let mut overheat = false;
    let mut gpu_overheat = false;
    loop {
        let mut restore_ack = None;
        while let Ok(c) = cmds.try_recv() {
            match c {
                FanCmd::Modes { board, gpu } => {
                    modes = board;
                    gpu_modes = gpu;
                }
                FanCmd::RestoreAll(ack) => restore_ack = Some(ack),
            }
        }
        let gpus = crate::bus::nvapi::all_gpu_cooling_statuses().unwrap_or_default();
        let gpu_status = gpus.first().cloned();
        let gpu_temp = gpu_status.as_ref().and_then(|g| g.temp_c);
        if let Some(gt) = gpu_temp {
            if gt >= GPU_OVERHEAT_C {
                gpu_overheat = true;
            } else if gt <= GPU_COOLED_C {
                gpu_overheat = false;
            }
        }

        let mut control_errors = Vec::new();
        let mut apply_gpu = |errors: &mut Vec<String>| {
            if let Some(ref gs) = gpu_status {
                for fan in &gs.fans {
                    let cid = fan.cooler_id;
                    let mode = gpu_modes.get(&cid).cloned().unwrap_or(FanMode::Auto);
                    match mode {
                        FanMode::Auto => {
                            if gpu_taken.remove(&cid) {
                                if let Err(e) = crate::bus::nvapi::set_fan_level(cid, None) {
                                    errors.push(format!("GPU Fan {cid}: {e}"));
                                }
                            }
                        }
                        FanMode::Fixed(p) => {
                            let target = if gpu_overheat || gpu_temp.is_none() {
                                100
                            } else {
                                p.clamp(fan.min_level.clamp(30, 100) as u8, 100)
                            };
                            if let Err(e) = crate::bus::nvapi::set_fan_level(cid, Some(target)) {
                                errors.push(format!("GPU Fan {cid}: {e}"));
                            } else {
                                gpu_taken.insert(cid);
                            }
                        }
                        FanMode::Curve(pts) => {
                            let target = match gpu_temp {
                                Some(t) if !gpu_overheat => {
                                    eval_curve(&pts, t).clamp(fan.min_level.clamp(30, 100) as u8, 100)
                                }
                                _ => 100,
                            };
                            if let Err(e) = crate::bus::nvapi::set_fan_level(cid, Some(target)) {
                                errors.push(format!("GPU Fan {cid}: {e}"));
                            } else {
                                gpu_taken.insert(cid);
                            }
                        }
                    }
                }
            }
        };

        let chip = match &chip {
            Ok(c) => c,
            Err(e) => {
                if let Some(ack) = restore_ack {
                    let res = if gpu_taken.is_empty() {
                        Ok(())
                    } else {
                        gpu_taken.clear();
                        crate::bus::nvapi::restore_all_fans().map_err(|err| err.to_string())
                    };
                    let _ = ack.send(res);
                    return;
                }
                apply_gpu(&mut control_errors);
                let _ = out.send(Status {
                    reading: Some(Err(e.to_string())),
                    gpu: gpu_status,
                    gpus,
                    overheat: false,
                    gpu_overheat,
                    control_errors,
                });
                wake();
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
        };
        let _l = IsaLock::take();
        if let Err(e) = _l.check() {
            apply_gpu(&mut control_errors);
            let _ = out.send(Status {
                reading: Some(Err(e.to_string())),
                gpu: gpu_status,
                gpus,
                overheat,
                gpu_overheat,
                control_errors,
            });
            wake();
            if let Some(ack) = restore_ack {
                let _ = ack.send(Err(e.to_string()));
            }
            std::thread::sleep(Duration::from_millis(500));
            continue;
        }
        if let Some(ack) = restore_ack {
            let mut result = restore_saved(chip, &mut saved);
            if !gpu_taken.is_empty() {
                gpu_taken.clear();
                if let Err(e) = crate::bus::nvapi::restore_all_fans() {
                    result = match result {
                        Ok(()) => Err(e.to_string()),
                        Err(prev) => Err(format!("{prev}; {e}")),
                    };
                }
            }
            let success = result.is_ok();
            let _ = ack.send(result);
            if success {
                return;
            } else {
                continue;
            }
        }
        let reading = chip.read_locked();
        let cpu = reading
            .as_ref()
            .ok()
            .and_then(|r| r.temps.iter().find(|t| t.0 == TEMP_NAMES[0]).map(|t| t.1));
        if let Some(t) = cpu {
            if t >= OVERHEAT_C {
                overheat = true;
            } else if t <= COOLED_C {
                overheat = false;
            }
        }
        if !chip.is_writable() {
            if modes.values().any(|m| !matches!(m, FanMode::Auto)) {
                control_errors.push(format!(
                    "Read-only monitoring on {}; manual PWM is disabled for safety",
                    chip.chip_label()
                ));
            }
        } else {
            for fan in 0..6usize {
                match modes.get(&(fan as u8)).cloned().unwrap_or(FanMode::Auto) {
                    FanMode::Auto => {
                        if let Err(e) = chip.restore(fan, &mut saved) {
                            control_errors.push(e.to_string());
                        }
                    }
                    FanMode::Fixed(p) => {
                        let pct = safe_duty(fan, p, cpu, overheat);
                        if let Err(e) = chip.take_control(fan, &mut saved).and_then(|_| chip.set_duty(fan, pct)) {
                            control_errors.push(format!("Header {}: {e}", fan + 1));
                        }
                    }
                    FanMode::Curve(pts) => {
                        let target = cpu.map(|t| eval_curve(&pts, t)).unwrap_or(100);
                        let pct = safe_duty(fan, target, cpu, overheat);
                        if let Err(e) = chip.take_control(fan, &mut saved).and_then(|_| chip.set_duty(fan, pct)) {
                            control_errors.push(format!("Header {}: {e}", fan + 1));
                        }
                    }
                }
            }
        }
        drop(_l);
        apply_gpu(&mut control_errors);
        if out
            .send(Status {
                reading: Some(reading.map_err(|e| e.to_string())),
                gpu: gpu_status,
                gpus,
                overheat,
                gpu_overheat,
                control_errors,
            })
            .is_err()
        {
            let _l = IsaLock::take();
            if _l.check().is_ok() {
                let _ = restore_saved(chip, &mut saved);
            }
            if !gpu_taken.is_empty() {
                let _ = crate::bus::nvapi::restore_all_fans();
            }
            return;
        }
        wake();
        for _ in 0..20 {
            std::thread::sleep(Duration::from_millis(100));
            if let Ok(c) = cmds.try_recv() {
                match c {
                    FanCmd::Modes { board, gpu } => {
                        modes = board;
                        gpu_modes = gpu;
                    }
                    FanCmd::RestoreAll(ack) => {
                        let _l = IsaLock::take();
                        let mut result = _l
                            .check()
                            .map_err(|e| e.to_string())
                            .and_then(|_| restore_saved(chip, &mut saved));
                        if !gpu_taken.is_empty() {
                            gpu_taken.clear();
                            if let Err(e) = crate::bus::nvapi::restore_all_fans() {
                                result = match result {
                                    Ok(()) => Err(e.to_string()),
                                    Err(prev) => Err(format!("{prev}; {e}")),
                                };
                            }
                        }
                        let success = result.is_ok();
                        let _ = ack.send(result);
                        if success {
                            return;
                        } else {
                            break;
                        }
                    }
                }
                break;
            }
        }
    }
}

fn restore_saved(chip: &SuperIo, saved: &mut BTreeMap<usize, Saved>) -> std::result::Result<(), String> {
    if !chip.is_writable() {
        saved.clear();
        return Ok(());
    }
    let mut errors = Vec::new();
    for fan in 0..6 {
        if let Err(e) = chip.restore(fan, saved) {
            errors.push(e.to_string());
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

fn draw_curve_chart(
    ui: &mut egui::Ui,
    points: &[(i32, u8); 4],
    live_temp: Option<i32>,
    floor: u8,
) {
    use crate::style;
    use egui::{Align2, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Vec2};
    let w = ui.available_width().clamp(160.0, 380.0);
    let h = 112.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let p = ui.painter_at(rect);
    let pal = style::palette();
    p.rect_filled(rect, CornerRadius::same(8), pal.bg);
    p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, pal.border), egui::StrokeKind::Inside);

    let plot = Rect::from_min_max(rect.min + Vec2::new(34.0, 12.0), rect.max - Vec2::new(12.0, 22.0));
    let to_pt = |t: i32, d: u8| -> Pos2 {
        let tx = ((t as f32 - 20.0) / 80.0).clamp(0.0, 1.0);
        let dy = (d as f32 / 100.0).clamp(0.0, 1.0);
        Pos2::new(plot.left() + plot.width() * tx, plot.bottom() - plot.height() * dy)
    };
    for pct in [0u8, 50, 100] {
        let y = to_pt(20, pct).y;
        p.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], Stroke::new(1.0, pal.border));
        p.text(
            Pos2::new(plot.left() - 5.0, y),
            Align2::RIGHT_CENTER,
            format!("{pct}%"),
            FontId::proportional(9.5),
            pal.muted,
        );
    }
    for temp in [20, 40, 60, 80, 100] {
        let x = to_pt(temp, 0).x;
        p.text(
            Pos2::new(x, plot.bottom() + 4.0),
            Align2::CENTER_TOP,
            format!("{temp}°"),
            FontId::proportional(9.5),
            pal.muted,
        );
    }
    // Safety floor line
    if floor > 0 {
        let fy = to_pt(20, floor).y;
        p.line_segment(
            [Pos2::new(plot.left(), fy), Pos2::new(plot.right(), fy)],
            Stroke::new(1.0, pal.warn.gamma_multiply(0.5)),
        );
    }
    let mut sorted = *points;
    sorted.sort_by_key(|(t, _)| *t);
    let mut poly = Vec::with_capacity(6);
    poly.push(to_pt(20, sorted[0].1.max(floor)));
    for &(t, d) in &sorted {
        poly.push(to_pt(t, d.max(floor)));
    }
    poly.push(to_pt(100, sorted[3].1.max(floor)));
    p.add(egui::Shape::line(poly, Stroke::new(2.0, pal.accent)));
    for &(t, d) in &sorted {
        let pt = to_pt(t, d.max(floor));
        p.circle_filled(pt, 4.0, pal.accent);
        p.circle_stroke(pt, 4.0, Stroke::new(1.2, pal.card));
    }
    if let Some(t) = live_temp {
        let duty = eval_curve(&sorted, t).max(floor);
        let pt = to_pt(t, duty);
        p.line_segment(
            [Pos2::new(pt.x, plot.top()), Pos2::new(pt.x, plot.bottom())],
            Stroke::new(1.0, pal.ok.gamma_multiply(0.65)),
        );
        p.circle_filled(pt, 4.5, pal.ok);
    }
}

impl FanPanel {
    pub fn cpu_temperature(&self) -> Option<f32> {
        self.status
            .reading
            .as_ref()?
            .as_ref()
            .ok()?
            .temps
            .iter()
            .find(|(name, _)| name == "CPU")
            .map(|(_, t)| *t as f32)
    }

    /// Fixed sample readings for `--preview`; never touches the chip.
    pub fn preview() -> Self {
        let r = Reading {
            chip: "ITE IT8665 (preview)".into(),
            fans: (0..6)
                .map(|i| (FAN_NAMES[i].to_string(), if i == 0 { 2140 } else { 0 }))
                .collect(),
            temps: vec![
                (TEMP_NAMES[0].into(), 62),
                (TEMP_NAMES[1].into(), 41),
                (TEMP_NAMES[2].into(), 55),
            ],
            writable: true,
        };
        let gpu = crate::bus::nvapi::GpuCoolingStatus {
            gpu_index: 0,
            gpu_name: Some("NVIDIA GeForce RTX".into()),
            temp_c: Some(52),
            fans: vec![
                crate::bus::nvapi::GpuFanReading {
                    gpu_index: 0,
                    cooler_id: 1,
                    rpm: 1120,
                    level: 53,
                    min_level: 30,
                    max_level: 100,
                },
                crate::bus::nvapi::GpuFanReading {
                    gpu_index: 0,
                    cooler_id: 2,
                    rpm: 1105,
                    level: 53,
                    min_level: 30,
                    max_level: 100,
                },
            ],
        };
        Self {
            tx: None,
            rx: None,
            status: Status {
                reading: Some(Ok(r)),
                gpu: Some(gpu.clone()),
                gpus: vec![gpu],
                overheat: false,
                gpu_overheat: false,
                control_errors: Vec::new(),
            },
            preview: true,
        }
    }

    pub fn start(
        &mut self,
        ctx: &egui::Context,
        modes: &BTreeMap<u8, FanMode>,
        gpu_modes: &BTreeMap<u32, FanMode>,
    ) {
        let ctx = ctx.clone();
        self.start_with_wake(Box::new(move || ctx.request_repaint()), modes, gpu_modes);
    }

    pub fn start_with_wake(
        &mut self,
        wake: Box<dyn Fn() + Send>,
        modes: &BTreeMap<u8, FanMode>,
        gpu_modes: &BTreeMap<u32, FanMode>,
    ) {
        if self.tx.is_some() || self.preview {
            return;
        }
        let (ctx_tx, ctx_rx) = channel();
        let (st_tx, st_rx) = channel();
        std::thread::spawn(move || worker(wake, ctx_rx, st_tx));
        let _ = ctx_tx.send(FanCmd::Modes {
            board: modes.clone(),
            gpu: gpu_modes.clone(),
        });
        self.tx = Some(ctx_tx);
        self.rx = Some(st_rx);
    }

    pub fn poll(&mut self) {
        if let Some(rx) = &self.rx {
            while let Ok(s) = rx.try_recv() {
                self.status = s;
            }
        }
    }

    pub fn set_modes(&self, modes: &BTreeMap<u8, FanMode>, gpu_modes: &BTreeMap<u32, FanMode>) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(FanCmd::Modes {
                board: modes.clone(),
                gpu: gpu_modes.clone(),
            });
        }
    }

    /// Blocks (up to 4 s) until every fan is back under BIOS/VBIOS control.
    pub fn shutdown(&mut self) -> std::result::Result<(), String> {
        if let Some(tx) = &self.tx {
            let (ack_tx, ack_rx) = channel();
            if tx.send(FanCmd::RestoreAll(ack_tx)).is_ok() {
                ack_rx
                    .recv_timeout(Duration::from_secs(4))
                    .map_err(|_| "Fan restoration timed out; RGBit is still running".to_string())??;
            }
        }
        self.tx = None;
        Ok(())
    }

    /// Returns true when the user changed a motherboard or GPU fan mode.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        modes: &mut BTreeMap<u8, FanMode>,
        gpu_modes: &mut BTreeMap<u32, FanMode>,
    ) -> bool {
        use crate::style;
        use egui::{CornerRadius, RichText, Vec2};
        let pal = style::palette();
        let mut changed = false;

        let board_writable = self
            .status
            .reading
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .map_or(true, |r| r.writable);

        ui.horizontal_wrapped(|ui| {
            if style::primary(ui, "Max cooling").clicked() {
                if board_writable {
                    for fan in 0..6 {
                        modes.insert(fan, FanMode::Fixed(100));
                    }
                }
                if let Some(ref g) = self.status.gpu {
                    for f in &g.fans {
                        gpu_modes.insert(f.cooler_id, FanMode::Fixed(100));
                    }
                }
                changed = true;
            }
            if ui.button("Aggressive curves").clicked() {
                if board_writable {
                    for fan in 0..6 {
                        modes.insert(fan, FanMode::Curve(aggressive_curve(fan as usize)));
                    }
                }
                if let Some(ref g) = self.status.gpu {
                    for f in &g.fans {
                        gpu_modes.insert(f.cooler_id, FanMode::Curve(gpu_curve_aggressive()));
                    }
                }
                changed = true;
            }
            if ui.button("Restore Auto").clicked() {
                modes.clear();
                gpu_modes.clear();
                changed = true;
            }
        });
        ui.add_space(12.0);
        for error in &self.status.control_errors {
            ui.colored_label(pal.bad, error);
        }

        let gpu_temp = self.status.gpu.as_ref().and_then(|g| g.temp_c);
        let reading_opt = match &self.status.reading {
            None => {
                style::card(ui, None, |ui| {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new("Reading sensors…").color(pal.muted));
                    })
                });
                return changed;
            }
            Some(Err(e)) => {
                style::card(ui, None, |ui| ui.label(RichText::new(e).color(pal.bad)));
                None
            }
            Some(Ok(r)) => Some(r.clone()),
        };

        if self.status.overheat || self.status.gpu_overheat {
            egui::Frame::new()
                .fill(pal.bad.gamma_multiply(0.16))
                .stroke(egui::Stroke::new(1.0, pal.bad))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(format!(
                            "High temperature detected: forcing 100% cooling until temperatures drop below {COOLED_C} °C."
                        ))
                        .color(pal.bad),
                    );
                });
            ui.add_space(12.0);
        }

        // Combined temperature tiles (Motherboard sensors + GPU)
        let mut tiles: Vec<(String, i32, String)> = Vec::new();
        if let Some(ref r) = reading_opt {
            for (name, val) in &r.temps {
                tiles.push((name.clone(), *val, "Motherboard".into()));
            }
        }
        if let Some(gt) = gpu_temp {
            let gpu_src = self
                .status
                .gpu
                .as_ref()
                .and_then(|g| g.gpu_name.clone())
                .unwrap_or_else(|| "GPU".into());
            tiles.push(("GPU".into(), gt, gpu_src));
        }
        if !tiles.is_empty() {
            let cols = if ui.available_width() < 500.0 {
                1
            } else if ui.available_width() < 760.0 {
                tiles.len().min(2)
            } else {
                tiles.len().min(4)
            };
            for row in tiles.chunks(cols) {
                if row.len() == 1 {
                    let (n, v, src) = &row[0];
                    style::temp_gauge_sub(ui, n, Some(*v), src);
                } else {
                    ui.columns(row.len(), |columns| {
                        for (col, (n, v, src)) in columns.iter_mut().zip(row) {
                            style::temp_gauge_sub(col, n, Some(*v), src);
                        }
                    });
                }
                ui.add_space(8.0);
            }
            ui.add_space(8.0);
        }

        // GPU Fan Control Card (RTX 3060 via NvAPI)
        if let Some(gpu) = self.status.gpu.clone() {
            if !gpu.fans.is_empty() {
                style::card(ui, Some("Graphics card cooling"), |ui| {
                    for (idx, fan) in gpu.fans.iter().enumerate() {
                        let cid = fan.cooler_id;
                        let mode = gpu_modes.get(&cid).cloned().unwrap_or(FanMode::Auto);
                        let floor = fan.min_level.clamp(30, 100) as u8;
                        ui.push_id(("gpu-fan", cid), |ui| {
                            ui.horizontal(|ui| {
                                let (tile, _) = ui.allocate_exact_size(Vec2::splat(34.0), egui::Sense::hover());
                                ui.painter().rect_filled(tile, CornerRadius::same(8), pal.card_hi);
                                style::icon(ui, tile.shrink(7.0), style::Icon::Gpu, pal.icon);
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(format!("GPU Fan {}", idx + 1))
                                            .font(style::heading_font(14.0))
                                            .color(pal.text),
                                    );
                                    ui.label(
                                        RichText::new(format!("{} RPM  ·  {}%", fan.rpm, fan.level))
                                            .font(style::mono(12.0))
                                            .color(pal.muted),
                                    );
                                });
                            });
                            ui.add_space(6.0);
                            let mut cur = match &mode {
                                FanMode::Auto => 0,
                                FanMode::Curve(_) => 1,
                                FanMode::Fixed(_) => 2,
                            };
                            ui.horizontal_wrapped(|ui| {
                                for (k, label) in [(0, "Auto"), (1, "Curve"), (2, "Fixed")] {
                                    if style::pill(ui, label, cur == k) && cur != k {
                                        cur = k;
                                        let next = match k {
                                            0 => FanMode::Auto,
                                            1 => FanMode::Curve(gpu_curve_balanced()),
                                            _ => FanMode::Fixed(80.max(floor)),
                                        };
                                        gpu_modes.insert(cid, next);
                                        changed = true;
                                    }
                                }
                                if cur == 1 {
                                    if ui.button("Balanced").clicked() {
                                        gpu_modes.insert(cid, FanMode::Curve(gpu_curve_balanced()));
                                        changed = true;
                                    }
                                    if ui.button("Aggressive").clicked() {
                                        gpu_modes.insert(cid, FanMode::Curve(gpu_curve_aggressive()));
                                        changed = true;
                                    }
                                }
                            });
                            match gpu_modes.get(&cid).cloned().unwrap_or(FanMode::Auto) {
                                FanMode::Fixed(mut value) => {
                                    ui.add_space(4.0);
                                    ui.spacing_mut().slider_width = (ui.available_width() - 80.0).clamp(90.0, 240.0);
                                    if ui.add(egui::Slider::new(&mut value, floor..=100).suffix(" %")).changed() {
                                        gpu_modes.insert(cid, FanMode::Fixed(value));
                                        changed = true;
                                    }
                                }
                                FanMode::Curve(mut pts) => {
                                    ui.add_space(6.0);
                                    draw_curve_chart(ui, &pts, gpu_temp, floor);
                                    ui.add_space(4.0);
                                    let mut edited = false;
                                    ui.horizontal_wrapped(|ui| {
                                        for (pi, (t, d)) in pts.iter_mut().enumerate() {
                                            ui.push_id(pi, |ui| {
                                                ui.add(egui::DragValue::new(t).range(25..=90).suffix("°C"));
                                                ui.add(egui::DragValue::new(d).range(floor..=100).suffix("%"));
                                            });
                                        }
                                    });
                                    if pts != match gpu_modes.get(&cid) {
                                        Some(FanMode::Curve(orig)) => *orig,
                                        _ => pts,
                                    } {
                                        edited = true;
                                    }
                                    if edited {
                                        gpu_modes.insert(cid, FanMode::Curve(pts));
                                        changed = true;
                                    }
                                }
                                FanMode::Auto => {}
                            }
                        });
                        if idx + 1 < gpu.fans.len() {
                            ui.add_space(8.0);
                            ui.separator();
                            ui.add_space(8.0);
                        }
                    }
                });
            }
        }

        // Motherboard Fan Headers (ITE / read-only Nuvoton)
        if let Some(ref r) = reading_opt {
            let cpu_temp = r.temps.iter().find(|t| t.0 == TEMP_NAMES[0]).map(|t| t.1);
            let card_title = if r.writable {
                "Motherboard fans"
            } else {
                "Motherboard fans (read-only)"
            };
            style::card(ui, Some(card_title), |ui| {
                for (i, (name, rpm)) in r.fans.iter().enumerate() {
                    let mode = modes.get(&(i as u8)).cloned().unwrap_or(FanMode::Auto);
                    let connected = *rpm > 0;
                    let floor = min_duty(i);
                    ui.push_id(i, |ui| {
                        ui.horizontal(|ui| {
                            let (tile, _) = ui.allocate_exact_size(Vec2::splat(34.0), egui::Sense::hover());
                            ui.painter().rect_filled(tile, CornerRadius::same(8), pal.card_hi);
                            style::icon(
                                ui,
                                tile.shrink(7.0),
                                style::Icon::Fan,
                                if connected { pal.icon } else { pal.muted },
                            );
                            ui.vertical(|ui| {
                                ui.label(RichText::new(name).font(style::heading_font(14.0)).color(pal.text));
                                ui.label(
                                    RichText::new(if connected {
                                        format!("{rpm} RPM")
                                    } else {
                                        "No tachometer signal".into()
                                    })
                                    .font(style::mono(12.0))
                                    .color(pal.muted),
                                );
                            });
                        });
                        if r.writable && (connected || !matches!(mode, FanMode::Auto)) {
                            ui.add_space(6.0);
                            let mut cur = match &mode {
                                FanMode::Auto => 0,
                                FanMode::Curve(_) => 1,
                                FanMode::Fixed(_) => 2,
                            };
                            ui.horizontal_wrapped(|ui| {
                                for (k, label) in [(0, "Auto"), (1, "Curve"), (2, "Fixed")] {
                                    if style::pill(ui, label, cur == k) && cur != k {
                                        cur = k;
                                        let next = match k {
                                            0 => FanMode::Auto,
                                            1 => FanMode::Curve(default_curve(i)),
                                            _ => FanMode::Fixed(75.max(floor)),
                                        };
                                        modes.insert(i as u8, next);
                                        changed = true;
                                    }
                                }
                                if cur == 1 {
                                    if ui.button("Balanced").clicked() {
                                        modes.insert(i as u8, FanMode::Curve(default_curve(i)));
                                        changed = true;
                                    }
                                    if ui.button("Aggressive").clicked() {
                                        modes.insert(i as u8, FanMode::Curve(aggressive_curve(i)));
                                        changed = true;
                                    }
                                }
                            });
                            match modes.get(&(i as u8)).cloned().unwrap_or(FanMode::Auto) {
                                FanMode::Fixed(mut value) => {
                                    ui.add_space(4.0);
                                    ui.spacing_mut().slider_width = (ui.available_width() - 80.0).clamp(90.0, 240.0);
                                    if ui.add(egui::Slider::new(&mut value, floor..=100).suffix(" %")).changed() {
                                        modes.insert(i as u8, FanMode::Fixed(value));
                                        changed = true;
                                    }
                                }
                                FanMode::Curve(mut pts) => {
                                    ui.add_space(6.0);
                                    draw_curve_chart(ui, &pts, cpu_temp, floor);
                                    ui.add_space(4.0);
                                    ui.horizontal_wrapped(|ui| {
                                        for (pi, (t, d)) in pts.iter_mut().enumerate() {
                                            ui.push_id(pi, |ui| {
                                                ui.add(egui::DragValue::new(t).range(25..=90).suffix("°C"));
                                                ui.add(egui::DragValue::new(d).range(floor..=100).suffix("%"));
                                            });
                                        }
                                    });
                                    if Some(&FanMode::Curve(pts)) != modes.get(&(i as u8)) {
                                        modes.insert(i as u8, FanMode::Curve(pts));
                                        changed = true;
                                    }
                                }
                                FanMode::Auto => {}
                            }
                        }
                    });
                    if i + 1 < r.fans.len() {
                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(8.0);
                    }
                }
            });
        }
        changed
    }
}

fn safe_duty(fan: usize, requested: u8, cpu: Option<i32>, overheat: bool) -> u8 {
    if overheat || cpu.is_none() {
        100
    } else {
        requested.clamp(min_duty(fan), 100)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cooling_floors_limits_and_sensor_loss_are_safe() {
        assert_eq!(safe_duty(0, 0, Some(40), false), 60);
        assert_eq!(safe_duty(1, 0, Some(40), false), 30);
        assert_eq!(safe_duty(1, 255, Some(40), false), 100);
        assert_eq!(safe_duty(0, 60, None, false), 100);
        assert_eq!(safe_duty(1, 30, Some(95), true), 100);
    }

    #[test]
    fn fan_curve_interpolates_and_clamps_endpoints() {
        let curve = [(30, 60), (50, 70), (70, 90), (80, 100)];
        assert_eq!(eval_curve(&curve, 20), 60);
        assert_eq!(eval_curve(&curve, 40), 65);
        assert_eq!(eval_curve(&curve, 60), 80);
        assert_eq!(eval_curve(&curve, 75), 95);
        assert_eq!(eval_curve(&curve, 95), 100);
    }

    #[test]
    fn sensor_tiles_and_manual_controls_stay_within_narrow_content() {
        for width in [540.0, 640.0, 792.0] {
            let ctx = egui::Context::default();
            crate::style::apply_theme(&ctx, true);
            let mut panel = FanPanel::preview();
            panel.status.overheat = true;
            let mut modes = BTreeMap::from([(0, FanMode::Curve(default_curve(0))), (1, FanMode::Fixed(60))]);
            let mut gpu_modes = BTreeMap::from([(1, FanMode::Curve(gpu_curve_balanced()))]);
            for _ in 0..2 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::Vec2::new(width, 1800.0),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        panel.ui(ui, &mut modes, &mut gpu_modes);
                    },
                );
                output.textures_delta.clear();
                for shape in &output.shapes {
                    if let egui::Shape::Text(t) = &shape.shape {
                        let bounds = t.galley.rect.translate(t.pos.to_vec2());
                        assert!(
                            bounds.right() <= width + 1.0,
                            "text overflows {width}px: {:?}, {bounds:?}",
                            t.galley.job.text
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn nuvoton_chip_name_matches_known_models_and_rejects_unknown() {
        assert_eq!(nuvoton_chip_name(0xB473), Some("Nuvoton NCT6775F"));
        assert_eq!(nuvoton_chip_name(0xC333), Some("Nuvoton NCT6776F"));
        assert_eq!(nuvoton_chip_name(0xC562), Some("Nuvoton NCT6779D"));
        assert_eq!(nuvoton_chip_name(0xC803), Some("Nuvoton NCT6791D"));
        assert_eq!(nuvoton_chip_name(0xC911), Some("Nuvoton NCT6792D"));
        assert_eq!(nuvoton_chip_name(0xD121), Some("Nuvoton NCT6793D"));
        assert_eq!(nuvoton_chip_name(0xD352), Some("Nuvoton NCT6795D"));
        assert_eq!(nuvoton_chip_name(0xD423), Some("Nuvoton NCT6796D"));
        assert_eq!(nuvoton_chip_name(0xD451), Some("Nuvoton NCT6797D"));
        assert_eq!(nuvoton_chip_name(0xD592), Some("Nuvoton NCT6798D"));
        assert_eq!(nuvoton_chip_name(0xD802), Some("Nuvoton NCT6799D"));

        assert_eq!(nuvoton_chip_name(0x0000), None);
        assert_eq!(nuvoton_chip_name(0xFFFF), None);
        assert_eq!(nuvoton_chip_name(0x8665), None);
        assert_eq!(nuvoton_chip_name(0x1234), None);
    }

    #[test]
    fn nuvoton_rpm_decoding_handles_valid_and_disconnected_fans() {
        assert_eq!(decode_nuvoton_rpm(0x04, 0xB0), 1200);
        assert_eq!(decode_nuvoton_rpm(0x09, 0x60), 2400);
        assert_eq!(decode_nuvoton_rpm(0x00, 0x00), 0);
        assert_eq!(decode_nuvoton_rpm(0xFF, 0xFF), 0);
        // Stopped-tach artifacts below the noise floor report 0 RPM.
        assert_eq!(decode_nuvoton_rpm(0x00, 0x14), 0);
    }

    #[test]
    fn nuvoton_temp_decoding_handles_signed_half_degree_and_invalid_values() {
        assert_eq!(decode_nuvoton_temp_c(42, None), Some(42.0));
        assert_eq!(decode_nuvoton_temp_c(45, Some(0x00)), Some(45.0));
        assert_eq!(decode_nuvoton_temp_c(45, Some(0x80)), Some(45.5));
        assert_eq!(decode_nuvoton_temp_c((-5i8) as u8, Some(0x00)), Some(-5.0));
        assert_eq!(decode_nuvoton_temp_c((-6i8) as u8, Some(0x80)), Some(-5.5));
        assert_eq!(decode_nuvoton_temp_c(0x80, Some(0x00)), None);
        assert_eq!(decode_nuvoton_temp_c(0x7F, Some(0x00)), None);

        assert_eq!(decode_nuvoton_temp_i32(45, Some(0x80)), Some(46));
        assert_eq!(decode_nuvoton_temp_i32(0x00, None), None);
        assert_eq!(decode_nuvoton_temp_i32((-5i8) as u8, None), None);
        assert_eq!(decode_nuvoton_temp_i32(0x80, None), None);
        assert_eq!(decode_nuvoton_temp_i32(0x7F, None), None);
    }

    #[test]
    fn ite_and_nuvoton_writable_gating_invariants() {
        // Supported ITE chips include all 7 known IDs, but only IT8665E allows PWM writes.
        let supported_ite = [0x8655u16, 0x8665, 0x8686, 0x8688, 0x8689, 0x8728, 0x8792];
        for id in supported_ite {
            assert!(ite_is_supported(id), "expected ITE {id:04X} to be supported");
            assert_eq!(ite_is_writable(id), id == 0x8665);
        }
        assert!(!ite_is_supported(0x8613));
        assert!(!ite_is_writable(0x8613));

        // No Nuvoton NCT67xx ID is ever treated as writable.
        for id in [0xB473u16, 0xC333, 0xC562, 0xC803, 0xC911, 0xD121, 0xD352, 0xD423, 0xD451, 0xD592, 0xD802] {
            assert!(nuvoton_chip_name(id).is_some());
            assert!(!ite_is_writable(id));
        }
    }
}

/// For the --detect self-test.
pub fn probe_text() -> String {
    match SuperIo::open().and_then(|c| c.read()) {
        Ok(r) => format!(
            "Sensors: {} | {} | {}",
            r.chip,
            r.fans
                .iter()
                .map(|(n, v)| format!("{n}={v}"))
                .collect::<Vec<_>>()
                .join(" "),
            r.temps
                .iter()
                .map(|(n, v)| format!("{n}={v}C"))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        Err(e) => format!("Sensors: {e}"),
    }
}
