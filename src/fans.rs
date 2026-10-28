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

struct IsaLock(windows_sys::Win32::Foundation::HANDLE);
impl IsaLock {
    fn take() -> Self {
        use windows_sys::Win32::System::Threading::{CreateMutexA, WaitForSingleObject};
        let h = unsafe { CreateMutexA(std::ptr::null(), 0, ISA_MUTEX.as_ptr()) };
        if !h.is_null() {
            unsafe { WaitForSingleObject(h, 2000) };
        }
        Self(h)
    }
}
impl Drop for IsaLock {
    fn drop(&mut self) {
        use windows_sys::Win32::System::Threading::ReleaseMutex;
        if !self.0.is_null() {
            unsafe {
                ReleaseMutex(self.0);
                windows_sys::Win32::Foundation::CloseHandle(self.0);
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Reading {
    pub chip: String,
    pub fans: Vec<(String, u32)>,
    pub temps: Vec<(String, i32)>,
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
        }
        Ok(())
    }

    pub fn read(&self) -> Result<Reading> {
        let _l = IsaLock::take();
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
                    if count > 0x3F && count < 0xFFFF { 1_350_000 / (count * 2) } else { 0 }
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
        Ok(Reading { chip: format!("ITE IT{:04X}", self.chip_id), fans, temps })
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

/// Board labels for the ROG STRIX B450-F (LibreHardwareMonitor board config).
pub const FAN_NAMES: [&str; 6] = ["CPU fan", "Fan 2", "Fan 3", "Fan 4", "Fan 5", "Fan 6"];
pub const TEMP_NAMES: [&str; 6] = ["CPU", "Motherboard", "Chipset", "Temp 4", "Temp 5", "Temp 6"];

/// Lowest manual duty allowed, per fan (CPU header usually carries the CPU cooler/pump).
pub fn min_duty(fan: usize) -> u8 {
    if fan == 0 { 60 } else { 30 }
}
pub const OVERHEAT_C: i32 = 85;
pub const COOLED_C: i32 = 75;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum FanMode {
    /// BIOS / Q-Fan controls this fan.
    Auto,
    /// Fixed duty in percent.
    Fixed(u8),
}

#[derive(Clone, Copy, Default)]
struct Saved {
    ctrl: u8,
    duty: u8,
    main: u8,
}

impl Ite {
    fn take_control(&self, fan: usize, saved: &mut BTreeMap<usize, Saved>) -> Result<()> {
        if saved.contains_key(&fan) {
            return Ok(());
        }
        let s = Saved {
            ctrl: self.reg(PWM_CTRL[fan])?.ok_or_else(|| anyhow::anyhow!("read failed"))?,
            duty: self.reg(PWM_DUTY[fan])?.unwrap_or(0xFF),
            main: self.reg(MAIN_CTRL)?.unwrap_or(0),
        };
        saved.insert(fan, s);
        if fan < 3 && s.main & (1 << fan) == 0 {
            self.write_reg(MAIN_CTRL, s.main | (1 << fan))?;
        }
        self.write_reg(PWM_CTRL[fan], s.ctrl & 0x7F)
    }

    fn set_duty(&self, fan: usize, pct: u8) -> Result<()> {
        let v = ((pct.min(100) as u32 * 255 + 50) / 100) as u8;
        self.write_reg(PWM_DUTY[fan], v)
    }

    fn restore(&self, fan: usize, saved: &mut BTreeMap<usize, Saved>) -> Result<()> {
        if let Some(s) = saved.remove(&fan) {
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
        }
        Ok(())
    }
}

pub enum FanCmd {
    Modes(BTreeMap<u8, FanMode>),
    /// Give every fan back to the BIOS, then stop (sent on quit).
    RestoreAll(Sender<()>),
}

#[derive(Clone, Default)]
pub struct Status {
    pub reading: Option<Result<Reading, String>>,
    pub overheat: bool,
}

/// Owns the chip on a background thread: reads every 2 s, applies fan modes.
pub struct FanPanel {
    tx: Option<Sender<FanCmd>>,
    rx: Option<Receiver<Status>>,
    pub status: Status,
    preview: bool,
}

impl Default for FanPanel {
    fn default() -> Self {
        Self { tx: None, rx: None, status: Status::default(), preview: false }
    }
}

fn worker(ctx: egui::Context, cmds: Receiver<FanCmd>, out: Sender<Status>) {
    let chip = Ite::open();
    let mut modes: BTreeMap<u8, FanMode> = BTreeMap::new();
    let mut saved: BTreeMap<usize, Saved> = BTreeMap::new();
    let mut overheat = false;
    loop {
        let mut restore_ack = None;
        while let Ok(c) = cmds.try_recv() {
            match c {
                FanCmd::Modes(m) => modes = m,
                FanCmd::RestoreAll(ack) => restore_ack = Some(ack),
            }
        }
        let chip = match &chip {
            Ok(c) => c,
            Err(e) => {
                let _ = out.send(Status { reading: Some(Err(e.to_string())), overheat: false });
                ctx.request_repaint();
                if let Some(ack) = restore_ack {
                    let _ = ack.send(());
                    return;
                }
                std::thread::sleep(Duration::from_secs(5));
                continue;
            }
        };
        let _l = IsaLock::take();
        if let Some(ack) = restore_ack {
            for fan in 0..6 {
                let _ = chip.restore(fan, &mut saved);
            }
            let _ = ack.send(());
            return;
        }
        let reading = chip.read_locked();
        let cpu = reading.as_ref().ok().and_then(|r| r.temps.iter().find(|t| t.0 == TEMP_NAMES[0]).map(|t| t.1));
        if let Some(t) = cpu {
            if t >= OVERHEAT_C {
                overheat = true;
            } else if t <= COOLED_C {
                overheat = false;
            }
        }
        for fan in 0..6usize {
            match modes.get(&(fan as u8)).copied().unwrap_or(FanMode::Auto) {
                FanMode::Auto => {
                    let _ = chip.restore(fan, &mut saved);
                }
                FanMode::Fixed(p) => {
                    let pct = if overheat { 100 } else { p.max(min_duty(fan)) };
                    if chip.take_control(fan, &mut saved).is_ok() {
                        let _ = chip.set_duty(fan, pct);
                    }
                }
            }
        }
        drop(_l);
        if out.send(Status { reading: Some(reading.map_err(|e| e.to_string())), overheat }).is_err() {
            // UI gone: hand the fans back before exiting.
            let _l = IsaLock::take();
            for fan in 0..6 {
                let _ = chip.restore(fan, &mut saved);
            }
            return;
        }
        ctx.request_repaint();
        // Sleep in small steps so a quit request is handled quickly.
        for _ in 0..20 {
            std::thread::sleep(Duration::from_millis(100));
            if let Ok(c) = cmds.try_recv() {
                match c {
                    FanCmd::Modes(m) => modes = m,
                    FanCmd::RestoreAll(ack) => {
                        let _l = IsaLock::take();
                        for fan in 0..6 {
                            let _ = chip.restore(fan, &mut saved);
                        }
                        let _ = ack.send(());
                        return;
                    }
                }
                break;
            }
        }
    }
}

impl FanPanel {
    /// Fixed sample readings for `--preview`; never touches the chip.
    pub fn preview() -> Self {
        let r = Reading {
            chip: "ITE IT8665 (preview)".into(),
            fans: (0..6).map(|i| (FAN_NAMES[i].to_string(), if i == 0 { 2140 } else { 0 })).collect(),
            temps: vec![(TEMP_NAMES[0].into(), 62), (TEMP_NAMES[1].into(), 41), (TEMP_NAMES[2].into(), 55)],
        };
        Self { tx: None, rx: None, status: Status { reading: Some(Ok(r)), overheat: false }, preview: true }
    }

    pub fn start(&mut self, ctx: &egui::Context, modes: &BTreeMap<u8, FanMode>) {
        if self.tx.is_some() || self.preview {
            return;
        }
        let (ctx_tx, ctx_rx) = channel();
        let (st_tx, st_rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || worker(ctx, ctx_rx, st_tx));
        let _ = ctx_tx.send(FanCmd::Modes(modes.clone()));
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

    pub fn set_modes(&self, modes: &BTreeMap<u8, FanMode>) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(FanCmd::Modes(modes.clone()));
        }
    }

    /// Blocks (up to 3 s) until every fan is back under BIOS control.
    pub fn shutdown(&mut self) {
        if let Some(tx) = self.tx.take() {
            let (ack_tx, ack_rx) = channel();
            if tx.send(FanCmd::RestoreAll(ack_tx)).is_ok() {
                let _ = ack_rx.recv_timeout(Duration::from_secs(3));
            }
        }
    }

    /// Returns true when the user changed a fan mode.
    pub fn ui(&mut self, ui: &mut egui::Ui, modes: &mut BTreeMap<u8, FanMode>) -> bool {
        use crate::style;
        use egui::{Color32, CornerRadius, RichText, Vec2};
        let mut changed = false;
        let r = match &self.status.reading {
            None => {
                style::card(ui, None, |ui| {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new("Reading sensors…").color(style::MUTED));
                    })
                });
                return false;
            }
            Some(Err(e)) => {
                style::card(ui, None, |ui| ui.label(RichText::new(e).color(style::BAD)));
                return false;
            }
            Some(Ok(r)) => r.clone(),
        };
        if self.status.overheat {
            egui::Frame::new()
                .fill(style::BAD.gamma_multiply(0.18))
                .stroke(egui::Stroke::new(1.0, style::BAD))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(format!(
                            "CPU at or above {OVERHEAT_C} °C: manual fans are at 100% until it drops to {COOLED_C} °C."
                        ))
                        .color(Color32::WHITE),
                    );
                });
            ui.add_space(12.0);
        }

        // Temperature gauges.
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(12.0, 12.0);
            for (n, t) in &r.temps {
                style::temp_gauge(ui, n, Some(*t));
            }
        });
        ui.add_space(16.0);

        style::card(ui, Some("Fan headers"), |ui| {
            for (i, (n, rpm)) in r.fans.iter().enumerate() {
                let mode = modes.get(&(i as u8)).copied().unwrap_or(FanMode::Auto);
                let connected = *rpm > 0;
                ui.horizontal(|ui| {
                    let (tile, _) = ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::hover());
                    ui.painter().rect_filled(
                        tile,
                        CornerRadius::same(10),
                        if connected { style::ACCENT.gamma_multiply(0.18) } else { style::CARD_HI },
                    );
                    style::icon(ui.painter(), tile.shrink(8.0), style::Icon::Fan, if connected { style::SOFT } else { style::MUTED });
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(RichText::new(n.as_str()).font(style::heading_font(15.0)).color(Color32::WHITE));
                        if connected {
                            ui.label(RichText::new(format!("{rpm} RPM")).font(style::mono(14.0)).color(style::TEXT));
                        } else {
                            ui.label(RichText::new("Not connected").small().color(style::MUTED));
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !connected && matches!(mode, FanMode::Auto) {
                            return;
                        }
                        let mut manual = matches!(mode, FanMode::Fixed(_));
                        if let FanMode::Fixed(mut p) = mode {
                            if ui.add(egui::Slider::new(&mut p, min_duty(i)..=100).suffix(" %")).changed() {
                                modes.insert(i as u8, FanMode::Fixed(p));
                                changed = true;
                            }
                        } else {
                            ui.label(RichText::new("BIOS control").small().color(style::MUTED));
                        }
                        ui.add_space(8.0);
                        if style::toggle(ui, &mut manual, "Manual").changed() {
                            let m = if manual { FanMode::Fixed(70.max(min_duty(i))) } else { FanMode::Auto };
                            modes.insert(i as u8, m);
                            changed = true;
                        }
                    });
                });
                if i + 1 < r.fans.len() {
                    ui.add_space(4.0);
                    ui.separator();
                    ui.add_space(4.0);
                }
            }
        });
        style::hint(
            ui,
            &format!(
                "{} · Manual floors: {}% CPU fan, 30% others · Fans return to BIOS control when you quit. Hub fans have no speed signal here.",
                r.chip,
                min_duty(0)
            ),
        );
        changed
    }
}

/// For the --detect self-test.
pub fn probe_text() -> String {
    match Ite::open().and_then(|c| c.read()) {
        Ok(r) => format!(
            "Sensors: {} | {} | {}",
            r.chip,
            r.fans.iter().map(|(n, v)| format!("{n}={v}")).collect::<Vec<_>>().join(" "),
            r.temps.iter().map(|(n, v)| format!("{n}={v}C")).collect::<Vec<_>>().join(" ")
        ),
        Err(e) => format!("Sensors: {e}"),
    }
}
