//! Commercial Devices hub (Falchion Ace, Gladius III Wireless, TUF Gaming H3 Wireless).
//! Every device transaction runs serialized through its owning worker — zero ASUS background services.
use super::*;
use crate::devices::peripheral::{Action, MacroStep, NativeLighting, Snapshot, BUTTONS};
use eframe::egui::{Align2, CornerRadius, FontId, Rect, RichText, Sense, Stroke, Vec2};
use std::sync::mpsc::{Receiver, TryRecvError};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum DeviceSubTab {
    #[default]
    Primary,
    Secondary,
    Lighting,
    Power,
}

pub struct Panel {
    launcher: Option<crate::launcher::Launcher>,
    launch_slot: usize,
    pub(super) live: Option<crate::live_lighting::LiveInput>,
    stop_live: std::cell::Cell<bool>,
    pub(super) live_device: String,
    pub(super) live_mode: crate::live_lighting::Mode,
    pub(super) temperature_low: f32,
    pub(super) temperature_high: f32,
    last_frame: Option<std::time::Instant>,
    device: String,
    subtab: DeviceSubTab,
    snapshot: Option<Snapshot>,
    pending: Option<(Action, Receiver<Result<Snapshot, String>>)>,
    message: String,
    lighting: NativeLighting,
    slot: u8,
    destination: u16,
    source: u8,
    target: u16,
    combo: usize,
    custom_combo: [u16; 4],
    combo_len: usize,
    macro_steps: Vec<MacroStep>,
    macro_add_key: u16,
    macro_add_delay: u16,
    profile: u8,
    stage: u8,
    dpi: u16,
    polling: u8,
    debounce: u8,
    angle: bool,
    high: bool,
    calibration_confirmed: bool,
    sleep: u8,
    warning: u8,
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            stop_live: std::cell::Cell::new(false),
            launcher: None,
            launch_slot: 0,
            live: None,
            live_device: String::new(),
            live_mode: Default::default(),
            temperature_low: 40.0,
            temperature_high: 80.0,
            last_frame: None,
            device: String::new(),
            subtab: DeviceSubTab::Primary,
            snapshot: None,
            pending: None,
            message: String::new(),
            lighting: NativeLighting::default(),
            slot: 3,
            destination: 0x68,
            source: 0x4b,
            target: 0x2b,
            combo: 0,
            custom_combo: [0x3a, 0x30, 0x2c, 0x20],
            combo_len: 2,
            macro_steps: vec![
                MacroStep { key: 0x3a, press: true, delay_ms: 15 },
                MacroStep { key: 0x30, press: true, delay_ms: 25 },
                MacroStep { key: 0x30, press: false, delay_ms: 15 },
                MacroStep { key: 0x3a, press: false, delay_ms: 0 },
            ],
            macro_add_key: 0x1f, // A
            macro_add_delay: 20,
            profile: 0,
            stage: 1,
            dpi: 800,
            polling: 3,
            debounce: 2,
            angle: false,
            high: false,
            calibration_confirmed: false,
            sleep: 3,
            warning: 20,
        }
    }
}

const KEYBOARD_SOURCES: &[(u16, &str)] = &[
    (0x6e, "Esc"),
    (2, "1"),
    (3, "2"),
    (4, "3"),
    (5, "4"),
    (6, "5"),
    (7, "6"),
    (8, "7"),
    (9, "8"),
    (10, "9"),
    (11, "0"),
    (0x0c, "-"),
    (0x0d, "="),
    (0x0f, "Backspace"),
    (0x4b, "Insert"),
    (0x10, "Tab"),
    (0x11, "Q"),
    (0x12, "W"),
    (0x13, "E"),
    (0x14, "R"),
    (0x15, "T"),
    (0x16, "Y"),
    (0x17, "U"),
    (0x18, "I"),
    (0x19, "O"),
    (0x1a, "P"),
    (0x1b, "["),
    (0x1c, "]"),
    (0x1d, "\\"),
    (0x4c, "Delete"),
    (0x1e, "Caps Lock"),
    (0x1f, "A"),
    (0x20, "S"),
    (0x21, "D"),
    (0x22, "F"),
    (0x23, "G"),
    (0x24, "H"),
    (0x25, "J"),
    (0x26, "K"),
    (0x27, "L"),
    (0x28, ";"),
    (0x29, "'"),
    (0x2b, "Enter"),
    (0x55, "Page Up"),
    (0x2c, "Left Shift"),
    (0x2e, "Z"),
    (0x2f, "X"),
    (0x30, "C"),
    (0x31, "V"),
    (0x32, "B"),
    (0x33, "N"),
    (0x34, "M"),
    (0x35, ","),
    (0x36, "."),
    (0x37, "/"),
    (0x39, "Right Shift"),
    (0x53, "Up"),
    (0x56, "Page Down"),
    (0x3a, "Left Ctrl"),
    (0x3b, "Win"),
    (0x3c, "Left Alt"),
    (0x3d, "Space"),
    (0x3e, "Right Alt"),
    (0x40, "Right Ctrl"),
    (0x4f, "Left"),
    (0x54, "Down"),
    (0x59, "Right"),
];

const KEYBOARD_EXTRA: &[(u16, &str)] = &[
    (0x01, "`"),
    (0x70, "F1"),
    (0x71, "F2"),
    (0x72, "F3"),
    (0x73, "F4"),
    (0x74, "F5"),
    (0x75, "F6"),
    (0x76, "F7"),
    (0x77, "F8"),
    (0x78, "F9"),
    (0x79, "F10"),
    (0x7a, "F11"),
    (0x7b, "F12"),
    (0x7c, "Print Screen"),
    (0x7d, "Scroll Lock"),
    (0x7e, "Pause"),
    (0x50, "Home"),
    (0x51, "End"),
    (0x41, "Menu"),
    (0x80, "Right Win"),
    (0xb7, "Play / pause"),
    (0xb6, "Stop"),
    (0xb5, "Next track"),
    (0xb4, "Previous track"),
    (0xb8, "Mute"),
    (0xbb, "Volume up"),
    (0xbc, "Volume down"),
];

const COMBOS: &[(&str, &[u8])] = &[
    ("Copy", &[0x3a, 0x30]),
    ("Paste", &[0x3a, 0x31]),
    ("Cut", &[0x3a, 0x2f]),
    ("Undo", &[0x3a, 0x2e]),
    ("Select all", &[0x3a, 0x1f]),
    ("Alt + Tab", &[0x3c, 0x10]),
    ("Show desktop", &[0x3b, 0x21]),
    ("Screenshot", &[0x7c]),
    ("Snipping Tool", &[0x3b, 0x2c, 0x20]),
    ("Task Manager", &[0x3a, 0x2c, 0x6e]),
];

fn key_name(code: u8) -> &'static str {
    KEYBOARD_SOURCES
        .iter()
        .chain(KEYBOARD_EXTRA.iter())
        .find(|(c, _)| *c == code as u16)
        .map(|(_, n)| *n)
        .unwrap_or("Key")
}

/// Map a Falchion visual keycap label + horizontal position to its remap action code.
fn remap_code_for_key(label: &str, x: f32) -> Option<u8> {
    let norm = match label {
        "Bksp" | "Bs" => "Backspace",
        "Ins" => "Insert",
        "Del" => "Delete",
        "Caps" => "Caps Lock",
        "PgUp" | "PgU" => "Page Up",
        "PgDn" | "PgD" => "Page Down",
        "Shift" if x > 8.0 => "Right Shift",
        "Shift" => "Left Shift",
        "Ctrl" if x > 8.0 => "Right Ctrl",
        "Ctrl" => "Left Ctrl",
        "Alt" if x > 8.0 => "Right Alt",
        "Alt" => "Left Alt",
        "Fn" => return None,
        other => other,
    };
    KEYBOARD_SOURCES
        .iter()
        .find(|(_, name)| name.eq_ignore_ascii_case(norm))
        .map(|(code, _)| *code as u8)
}

fn pick(ui: &mut egui::Ui, id: &str, value: &mut u16, items: &[(u16, &str)]) {
    let label = items
        .iter()
        .find(|x| x.0 == *value)
        .map(|x| x.1.to_string())
        .unwrap_or_else(|| "Custom".into());
    egui::ComboBox::from_id_salt(id)
        .selected_text(label)
        .width(155.0)
        .show_ui(ui, |ui| {
            for (v, n) in items {
                ui.selectable_value(value, *v, *n);
            }
        });
}

fn mouse_targets() -> Vec<(u16, String)> {
    let mut v: Vec<(u16, String)> = BUTTONS
        .iter()
        .map(|(code, name)| (*code, (*name).to_string()))
        .collect();
    v.extend([
        (0x0000, "Disabled".into()),
        (0x01e7, "DPI cycle".into()),
    ]);
    for c in 0x04..=0x1du16 {
        v.push((c, ((b'A' + (c - 4) as u8) as char).to_string()));
    }
    for (i, label) in ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"].iter().enumerate() {
        v.push((0x1e + i as u16, (*label).into()));
    }
    for n in 1..=12u16 {
        v.push((0x3a + n - 1, format!("F{n}")));
    }
    for n in 13..=24u16 {
        v.push((0x68 + n - 13, format!("F{n}")));
    }
    for (code, name) in [
        (0x28, "Enter"),
        (0x29, "Escape"),
        (0x2a, "Backspace"),
        (0x2b, "Tab"),
        (0x2c, "Space"),
        (0x49, "Insert"),
        (0x4a, "Home"),
        (0x4b, "Page Up"),
        (0x4c, "Delete"),
        (0x4d, "End"),
        (0x4e, "Page Down"),
        (0x4f, "Right"),
        (0x50, "Left"),
        (0x51, "Down"),
        (0x52, "Up"),
        (0xe0, "Left Ctrl"),
        (0xe1, "Left Shift"),
        (0xe2, "Left Alt"),
        (0xe3, "Left Win"),
        (0xe4, "Right Ctrl"),
        (0xe5, "Right Shift"),
        (0xe6, "Right Alt"),
        (0xe7, "Right Win"),
        (0xf2, "Next track"),
        (0xf3, "Previous track"),
        (0xf1, "Stop"),
    ] {
        v.push((code, name.into()));
    }
    v.extend([
        (0x0f6, "Volume up".into()),
        (0x0f5, "Volume down".into()),
        (0x0f4, "Mute".into()),
        (0x0f0, "Play / pause".into()),
    ]);
    v
}

fn mouse_binding_label(value: u16) -> String {
    mouse_targets()
        .into_iter()
        .find(|(code, _)| *code == value)
        .map(|(_, name)| name)
        .unwrap_or_else(|| format!("Unknown 0x{value:04X}"))
}

fn initial_thumb_slot(bindings: &[u16; 8]) -> u8 {
    if bindings[3] == 0x28 && bindings[4] != 0x28 {
        4
    } else {
        3
    }
}

fn sleep_label(value: u8) -> &'static str {
    match value {
        0 => "1 min",
        1 => "2 min",
        2 => "3 min",
        3 => "5 min",
        4 => "10 min",
        255 => "Never",
        _ => "Unknown",
    }
}

fn mouse_editor(ui: &mut egui::Ui, p: &mut Panel, action: &mut Option<Action>) {
    let pal = style::palette();
    style::card(ui, Some("Button assignments"), |ui| {
        let bindings = p.snapshot.as_ref().and_then(|s| s.bindings);
        let profile = p.snapshot.as_ref().and_then(|s| s.profile);
        for (i, (_, name)) in BUTTONS.iter().enumerate() {
            let selected = p.slot as usize == i;
            let row_resp = ui
                .horizontal(|ui| {
                    let btn = ui.add(
                        egui::Button::new(
                            RichText::new(format!("Slot {i}  {name}"))
                                .color(if selected { pal.text } else { pal.muted }),
                        )
                        .fill(if selected { pal.accent_hi } else { pal.card_hi })
                        .stroke(Stroke::new(1.0, if selected { pal.accent } else { pal.border }))
                        .corner_radius(CornerRadius::same(7)),
                    );
                    if btn.clicked() {
                        p.slot = i as u8;
                        if let Some(b) = bindings {
                            p.destination = b[i];
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let current = bindings
                            .map(|b| mouse_binding_label(b[i]))
                            .unwrap_or_else(|| "Not read".into());
                        ui.label(RichText::new(current).color(pal.text));
                    });
                })
                .response;
            let _ = row_resp;
        }
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(BUTTONS[p.slot as usize].1).font(style::heading_font(13.5)).color(pal.text));
            let targets = mouse_targets();
            let refs: Vec<_> = targets.iter().map(|(a, b)| (*a, b.as_str())).collect();
            pick(ui, "mouse-target", &mut p.destination, &refs);
        });
        ui.add_space(8.0);
        let ready = profile.zip(bindings);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(ready.is_some(), egui::Button::new("Apply selected button"))
                .clicked()
            {
                let (profile, bindings) = ready.unwrap();
                *action = Some(Action::MouseBindingChecked {
                    slot: p.slot,
                    destination: p.destination,
                    profile,
                    bindings,
                });
            }
            let restore = p.snapshot.as_ref().is_some_and(|s| s.restore_available);
            if ui
                .add_enabled(ready.is_some() && restore, egui::Button::new("Restore previous"))
                .clicked()
            {
                let (profile, bindings) = ready.unwrap();
                *action = Some(Action::RestorePrevious { profile, bindings });
            }
        });
    });
}

fn battery_gauge(ui: &mut egui::Ui, battery: Option<u8>, charging: Option<bool>) {
    let pal = style::palette();
    ui.horizontal(|ui| {
        let (ic_box, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
        ui.painter().rect_filled(ic_box, CornerRadius::same(8), pal.card_hi);
        style::icon(ui, ic_box.shrink(7.0), style::Icon::Battery, pal.icon);
        ui.vertical(|ui| {
            let pct_text = battery.map(|b| format!("{b}%")).unwrap_or_else(|| "--".into());
            ui.horizontal(|ui| {
                ui.label(RichText::new(pct_text).font(style::mono(22.0)).color(pal.text));
                if charging == Some(true) {
                    ui.label(RichText::new("Charging").small().color(pal.ok));
                }
            });
            let w = ui.available_width().clamp(100.0, 260.0);
            let (bar, _) = ui.allocate_exact_size(Vec2::new(w, 6.0), Sense::hover());
            ui.painter().rect_filled(bar, CornerRadius::same(3), pal.card_hi);
            if let Some(b) = battery {
                let frac = (b as f32 / 100.0).clamp(0.0, 1.0);
                let fill = if b <= 20 { pal.bad } else if b <= 40 { pal.warn } else { pal.ok };
                ui.painter().rect_filled(
                    Rect::from_min_size(bar.min, Vec2::new(bar.width() * frac, bar.height())),
                    CornerRadius::same(3),
                    fill,
                );
            }
        });
    });
}

impl Panel {
    pub(super) fn cancel_live(&self) {
        self.stop_live.set(true);
    }
}

impl App {
    pub(super) fn tick_live_lighting(&mut self, ctx: &egui::Context) {
        let p = &mut self.peripherals;
        if p.stop_live.replace(false) {
            p.live = None;
        }
        let Some(live) = &p.live else {
            return;
        };
        if !self.lights_enabled {
            p.live = None;
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        if p.pending.is_some()
            || p.last_frame
                .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(100))
        {
            return;
        }
        p.last_frame = Some(std::time::Instant::now());
        match live.frame(self.fans.cpu_temperature()) {
            Ok(c) => {
                if let Some(e) = self.engine.lock().unwrap().as_ref() {
                    if p.live_device.is_empty() {
                        for d in &self.devices {
                            if d.led_count > 0 {
                                e.send(&d.id, Cmd::Leds(vec![c; d.led_count]));
                            }
                        }
                    } else if let Some(d) = self.devices.iter().find(|d| d.id == p.live_device) {
                        if d.led_count > 0 {
                            e.send(&d.id, Cmd::Leds(vec![c; d.led_count]));
                        }
                    }
                }
            }
            Err(e) => {
                p.message = e.to_string();
                p.live = None;
            }
        }
    }

    fn key_picker_board(&mut self, ui: &mut egui::Ui) {
        let pal = style::palette();
        let w = ui.available_width().clamp(260.0, 680.0);
        let unit = ((w - 16.0) / 16.0).max(15.0);
        let h = unit * 5.0 + 18.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(unit * 16.0 + 16.0, h), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, CornerRadius::same(10), pal.stage);
        painter.rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0, pal.stage_border), egui::StrokeKind::Inside);

        for (i, k) in self.keys.iter().enumerate() {
            let kr = Rect::from_min_size(
                rect.min + Vec2::new(8.0 + k.x * unit, 9.0 + k.y * unit),
                Vec2::new(k.w * unit, unit),
            )
            .shrink(1.8);
            let mapped = remap_code_for_key(k.label, k.x);
            let selected = mapped == Some(self.peripherals.source);
            let resp = ui.interact(kr, ui.scope_id().with(("kb-map", i)), Sense::click());
            let fill = if selected {
                pal.accent
            } else if mapped.is_none() {
                Color32::from_rgb(20, 24, 31)
            } else if resp.hovered() {
                Color32::from_rgb(44, 52, 66)
            } else {
                Color32::from_rgb(28, 34, 44)
            };
            painter.rect_filled(kr, CornerRadius::same(4), fill);
            painter.rect_stroke(
                kr,
                CornerRadius::same(4),
                Stroke::new(1.0, if selected { Color32::WHITE } else { Color32::from_rgb(56, 66, 82) }),
                egui::StrokeKind::Inside,
            );
            painter.text(
                kr.center(),
                Align2::CENTER_CENTER,
                k.label,
                FontId::proportional((unit * 0.27).clamp(8.0, 11.5)),
                if mapped.is_none() {
                    Color32::from_rgb(100, 110, 125)
                } else {
                    Color32::WHITE
                },
            );
            if let Some(code) = mapped {
                if resp.clicked() {
                    self.peripherals.source = code;
                }
                resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            }
        }
    }

    pub(super) fn tab_peripherals(&mut self, ui: &mut egui::Ui) {
        let pal = style::palette();
        style::page_header(ui, "Devices", "Hardware configuration for connected peripherals.");
        let devices: Vec<_> = self
            .devices
            .iter()
            .filter(|d| matches!(d.kind, DeviceKind::Keyboard | DeviceKind::Mouse | DeviceKind::Headset))
            .cloned()
            .collect();
        if devices.is_empty() {
            style::card(ui, Some("No peripherals found"), |ui| {
                ui.label("Connect your keyboard, mouse, or headset and refresh.");
            });
            return;
        }

        if self.peripherals.device.is_empty()
            || !devices.iter().any(|d| d.id == self.peripherals.device)
        {
            self.peripherals.device = devices
                .iter()
                .find(|d| d.id == self.selected)
                .unwrap_or(&devices[0])
                .id
                .clone();
        }
        let old = self.peripherals.device.clone();

        // Commercial device switcher cards
        let busy = self.peripherals.pending.is_some();
        ui.add_enabled_ui(!busy, |ui| {
            let cols = if ui.available_width() >= 600.0 {
                devices.len().min(3)
            } else {
                1
            };
            let w = ((ui.available_width() - 8.0 * (cols - 1) as f32) / cols as f32).max(140.0);
            for chunk in devices.chunks(cols) {
                ui.horizontal(|ui| {
                    for d in chunk {
                        let selected = d.id == self.peripherals.device;
                        let icon = match d.kind {
                            DeviceKind::Keyboard => style::Icon::Keyboard,
                            DeviceKind::Mouse => style::Icon::Mouse,
                            DeviceKind::Headset => style::Icon::Headset,
                            _ => style::Icon::Devices,
                        };
                        let resp = ui.add_sized(
                            Vec2::new(w, 54.0),
                            egui::Button::new("")
                                .fill(if selected { pal.accent_hi } else { pal.card })
                                .stroke(Stroke::new(1.0, if selected { pal.accent } else { pal.border }))
                                .corner_radius(CornerRadius::same(9)),
                        );
                        let rect = resp.rect;
                        let ic_bg = Rect::from_center_size(rect.left_center() + Vec2::new(24.0, 0.0), Vec2::splat(32.0));
                        ui.painter().rect_filled(
                            ic_bg,
                            CornerRadius::same(7),
                            if selected { pal.accent.gamma_multiply(0.18) } else { pal.card_hi },
                        );
                        style::icon(ui, ic_bg.shrink(6.0), icon, if selected { pal.accent } else { pal.icon });
                        let sub = match d.kind {
                            DeviceKind::Keyboard => "Keyboard",
                            DeviceKind::Mouse => "Mouse",
                            DeviceKind::Headset => "Headset",
                            _ => "Device",
                        };
                        ui.painter().text(
                            rect.min + Vec2::new(48.0, 10.0),
                            Align2::LEFT_TOP,
                            &d.name,
                            style::heading_font(13.0),
                            pal.text,
                        );
                        ui.painter().text(
                            rect.min + Vec2::new(48.0, 30.0),
                            Align2::LEFT_TOP,
                            sub,
                            FontId::proportional(11.0),
                            pal.muted,
                        );
                        if resp.clicked() {
                            self.peripherals.device = d.id.clone();
                        }
                        resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    }
                });
            }
        });

        if old != self.peripherals.device {
            self.peripherals.snapshot = None;
            self.peripherals.message.clear();
            self.peripherals.lighting = NativeLighting::default();
            self.peripherals.slot = 3;
            self.peripherals.subtab = DeviceSubTab::Primary;
        }
        let Some(device) = devices.iter().find(|d| d.id == self.peripherals.device).cloned() else {
            return;
        };

        // Preview synthetic snapshot
        if self.preview && self.peripherals.snapshot.is_none() && self.peripherals.message.is_empty() {
            let case = std::env::var("RGBIT_QA_CASE").unwrap_or_default();
            if case != "unread" && case != "rejected" {
                self.peripherals.snapshot = Some(match device.kind {
                    DeviceKind::Keyboard => Snapshot {
                        profile: Some(0),
                        profile_total: Some(6),
                        current_effect: Some(0),
                        ..Default::default()
                    },
                    DeviceKind::Mouse => Snapshot {
                        profile: Some(2),
                        bindings: Some([0x1f0, 0x1f1, 0x1f2, 0x28, 0x1e5, 0x1e6, 0x1e8, 0x1e9]),
                        dpi_stage: Some(2),
                        dpi: Some([400, 800, 1600, 3200]),
                        polling: Some(3),
                        debounce: Some(2),
                        battery: Some(74),
                        charging: Some(false),
                        sleep: Some(3),
                        warning: Some(20),
                        restore_available: true,
                        ..Default::default()
                    },
                    DeviceKind::Headset => Snapshot {
                        battery: Some(75),
                        charging: Some(false),
                        ..Default::default()
                    },
                    _ => Snapshot::default(),
                });
                if let Some(bindings) = self.peripherals.snapshot.as_ref().and_then(|s| s.bindings) {
                    self.peripherals.slot = initial_thumb_slot(&bindings);
                    self.peripherals.destination = bindings[self.peripherals.slot as usize];
                }
            } else if case == "rejected" {
                self.peripherals.message =
                    "Device rejected the query. Wake the device and try reading again.".into();
            }
        }

        // Poll pending HID worker reply
        if let Some((action, rx)) = &self.peripherals.pending {
            match rx.try_recv() {
                Ok(Ok(mut s)) => {
                    if !matches!(action, Action::Lighting(_)) {
                        if self.peripherals.snapshot.is_none() {
                            if let Some(bindings) = s.bindings {
                                self.peripherals.slot = initial_thumb_slot(&bindings);
                            }
                        }
                        if matches!(action, Action::MouseBindingChecked { .. } | Action::RestorePrevious { .. }) {
                            if let Some(mut previous) = self.peripherals.snapshot.clone() {
                                previous.profile = s.profile;
                                previous.bindings = s.bindings;
                                previous.restore_available = s.restore_available;
                                s = previous;
                            }
                        }
                        self.peripherals.profile = s.profile.unwrap_or(0);
                        self.peripherals.stage = s.dpi_stage.unwrap_or(1);
                        self.peripherals.dpi = s
                            .dpi
                            .map(|v| v[(self.peripherals.stage.saturating_sub(1)).min(3) as usize])
                            .unwrap_or(800);
                        self.peripherals.polling = s.polling.unwrap_or(3);
                        self.peripherals.angle = s.angle.unwrap_or(false);
                        self.peripherals.debounce = s.debounce.unwrap_or(2);
                        self.peripherals.high = s.lift_off == Some(1);
                        self.peripherals.sleep = s.sleep.unwrap_or(3);
                        self.peripherals.warning = s.warning.unwrap_or(20);
                        if let Some(bindings) = s.bindings {
                            self.peripherals.destination = bindings[self.peripherals.slot as usize];
                        }
                        self.peripherals.snapshot = Some(s);
                    }
                    self.peripherals.message = match action {
                        Action::Inspect => "Settings loaded.".into(),
                        Action::Lighting(_) => "Lighting updated.".into(),
                        _ => "Applied to device.".into(),
                    };
                    self.peripherals.pending = None;
                }
                Ok(Err(e)) => {
                    self.peripherals.message = e;
                    self.peripherals.snapshot = None;
                    self.peripherals.pending = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.peripherals.message = "Device worker disconnected.".into();
                    self.peripherals.snapshot = None;
                    self.peripherals.pending = None;
                }
                Err(TryRecvError::Empty) => {
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
                }
            }
        }

        ui.add_space(12.0);

        // Subtab bar + Read Settings CTA
        let mut action = None;
        let busy = self.peripherals.pending.is_some();
        ui.add_enabled_ui(!busy, |ui| {
            ui.horizontal_wrapped(|ui| {
                let tabs: &[(DeviceSubTab, &str)] = match device.kind {
                    DeviceKind::Keyboard => &[
                        (DeviceSubTab::Primary, "Key Mapping"),
                        (DeviceSubTab::Secondary, "Macros"),
                        (DeviceSubTab::Lighting, "Lighting"),
                        (DeviceSubTab::Power, "Profiles"),
                    ],
                    DeviceKind::Mouse => &[
                        (DeviceSubTab::Primary, "Buttons"),
                        (DeviceSubTab::Secondary, "Performance"),
                        (DeviceSubTab::Lighting, "Lighting"),
                        (DeviceSubTab::Power, "Power"),
                    ],
                    DeviceKind::Headset => &[(DeviceSubTab::Primary, "Power & Status")],
                    _ => &[],
                };
                for &(t, label) in tabs {
                    if style::pill(ui, label, self.peripherals.subtab == t) {
                        self.peripherals.subtab = t;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let read_label = if device.kind == DeviceKind::Headset {
                        "Read battery"
                    } else {
                        "Read device"
                    };
                    if style::primary(ui, read_label).clicked() {
                        action = Some(Action::Inspect);
                    }
                });
            });
            if !self.peripherals.message.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(&self.peripherals.message).small().color(pal.muted));
            }
            if let Some(s) = &self.peripherals.snapshot {
                for note in &s.notes {
                    ui.label(RichText::new(note).small().color(pal.warn));
                }
            }
            ui.add_space(10.0);

            match device.kind {
                DeviceKind::Keyboard => self.keyboard_device_tabs(ui, &mut action),
                DeviceKind::Mouse => self.mouse_device_tabs(ui, &mut action),
                DeviceKind::Headset => self.headset_device_tab(ui, &mut action),
                _ => {}
            }
        });

        if let Some(act) = action {
            if self.preview {
                self.peripherals.message = "Preview mode: no command sent.".into();
                return;
            }
            let guard = self.engine.lock().unwrap();
            if let Some(engine) = guard.as_ref() {
                if matches!(act, Action::Lighting(_) | Action::Profile(_)) {
                    self.peripherals.live = None;
                    engine.exclude_animation(&self.peripherals.device);
                }
                let (tx, rx) = std::sync::mpsc::channel();
                engine.send(&self.peripherals.device, Cmd::Peripheral(act.clone(), tx));
                self.peripherals.pending = Some((act, rx));
                self.peripherals.message = "Communicating with device…".into();
                ui.ctx().request_repaint();
            }
        }
    }

    fn keyboard_device_tabs(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        let pal = style::palette();
        let ready = self.peripherals.snapshot.as_ref().is_some_and(|s| s.profile.is_some());
        let targets: Vec<_> = KEYBOARD_SOURCES.iter().chain(KEYBOARD_EXTRA).copied().collect();

        match self.peripherals.subtab {
            DeviceSubTab::Primary => {
                style::card(ui, Some("Select key"), |ui| {
                    self.key_picker_board(ui);
                    ui.add_space(8.0);
                    let mut src = self.peripherals.source as u16;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Selected key").color(pal.muted));
                        pick(ui, "source-key", &mut src, KEYBOARD_SOURCES);
                        self.peripherals.source = src as u8;
                        ui.label(RichText::new("Remap to").color(pal.muted));
                        pick(ui, "target-key", &mut self.peripherals.target, &targets);
                    });
                    ui.add_space(8.0);
                    ui.add_enabled_ui(ready, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if style::primary(ui, "Apply key").clicked() {
                                *action = Some(Action::KeyboardBinding {
                                    source: self.peripherals.source,
                                    destination: self.peripherals.target,
                                });
                            }
                            if ui.button("Reset key").clicked() {
                                *action = Some(Action::KeyboardBinding {
                                    source: self.peripherals.source,
                                    destination: self.peripherals.source as u16,
                                });
                            }
                        });
                    });
                });

                style::card(ui, Some("Shortcuts"), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        egui::ComboBox::from_id_salt("combo")
                            .selected_text(COMBOS[self.peripherals.combo].0)
                            .width(155.0)
                            .show_ui(ui, |ui| {
                                for (i, (name, _)) in COMBOS.iter().enumerate() {
                                    ui.selectable_value(&mut self.peripherals.combo, i, *name);
                                }
                            });
                        if ui
                            .add_enabled(ready, egui::Button::new("Bind preset"))
                            .clicked()
                        {
                            *action = Some(Action::KeyboardCombo {
                                source: self.peripherals.source,
                                keys: COMBOS[self.peripherals.combo].1.to_vec(),
                            });
                        }
                    });
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Custom combo").color(pal.muted));
                        for k in 1..=4usize {
                            if style::pill(ui, &format!("{k} keys"), self.peripherals.combo_len == k) {
                                self.peripherals.combo_len = k;
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        for i in 0..self.peripherals.combo_len {
                            pick(ui, &format!("custom-key-{i}"), &mut self.peripherals.custom_combo[i], &targets);
                        }
                    });
                    let keys: Vec<_> = self.peripherals.custom_combo[..self.peripherals.combo_len]
                        .iter()
                        .map(|v| *v as u8)
                        .collect();
                    let unique = keys.iter().enumerate().all(|(i, k)| !keys[..i].contains(k));
                    ui.add_space(6.0);
                    if ui
                        .add_enabled(ready && unique, egui::Button::new("Bind custom combo"))
                        .clicked()
                    {
                        *action = Some(Action::KeyboardCombo {
                            source: self.peripherals.source,
                            keys,
                        });
                    }
                });

                style::card(ui, Some("Launch applications"), |ui| {
                    for (i, app) in self.cfg.launch_apps.iter_mut().enumerate() {
                        style::row(ui, &format!("Slot {}", i + 1), |ui| {
                            ui.add(
                                egui::TextEdit::singleline(app)
                                    .hint_text("Executable path (.exe)")
                                    .desired_width(ui.available_width().clamp(140.0, 320.0)),
                            );
                        });
                    }
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Save paths").clicked() {
                            self.peripherals.message = match self.cfg.try_save() {
                                Ok(()) => "Application paths saved.".into(),
                                Err(e) => e.to_string(),
                            };
                        }
                        if self.peripherals.launcher.is_none() {
                            if ui
                                .add_enabled(!self.preview, egui::Button::new("Enable listener"))
                                .clicked()
                            {
                                match crate::launcher::Launcher::start(self.cfg.launch_apps.clone()) {
                                    Ok(l) => {
                                        self.peripherals.launcher = Some(l);
                                        self.peripherals.message = "Launch listener active.".into();
                                    }
                                    Err(e) => self.peripherals.message = e.to_string(),
                                }
                            }
                        } else if ui.button("Disable listener").clicked() {
                            self.peripherals.launcher = None;
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        for s in 0..4usize {
                            if style::pill(ui, &format!("Slot {}", s + 1), self.peripherals.launch_slot == s) {
                                self.peripherals.launch_slot = s;
                            }
                        }
                        if ui
                            .add_enabled(
                                self.peripherals.launcher.is_some() && ready,
                                egui::Button::new("Bind selected key"),
                            )
                            .clicked()
                        {
                            *action = Some(Action::KeyboardCombo {
                                source: self.peripherals.source,
                                keys: vec![0x3a, 0x2c, 0x3c, 0x70 + self.peripherals.launch_slot as u8],
                            });
                        }
                    });
                    if let Some(l) = &self.peripherals.launcher {
                        while let Ok(e) = l.errors.try_recv() {
                            self.peripherals.message = e;
                        }
                    }
                });
            }
            DeviceSubTab::Secondary => {
                // Multi-step Macro editor (recovered 51 18 + 53 HID encoder)
                style::card(ui, Some("Macro editor"), |ui| {
                    let mut src = self.peripherals.source as u16;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Target key").color(pal.muted));
                        pick(ui, "macro-source", &mut src, KEYBOARD_SOURCES);
                        self.peripherals.source = src as u8;
                    });
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        pick(ui, "macro-add-key", &mut self.peripherals.macro_add_key, &targets);
                        ui.add(
                            egui::DragValue::new(&mut self.peripherals.macro_add_delay)
                                .range(0..=5000)
                                .suffix(" ms"),
                        );
                        if ui.button("+ Tap").clicked() && self.peripherals.macro_steps.len() <= 58 {
                            let k = self.peripherals.macro_add_key as u8;
                            let d = self.peripherals.macro_add_delay;
                            self.peripherals.macro_steps.push(MacroStep { key: k, press: true, delay_ms: d.max(5) });
                            self.peripherals.macro_steps.push(MacroStep { key: k, press: false, delay_ms: d });
                        }
                        if ui.button("+ Press").clicked() && self.peripherals.macro_steps.len() < 60 {
                            self.peripherals.macro_steps.push(MacroStep {
                                key: self.peripherals.macro_add_key as u8,
                                press: true,
                                delay_ms: self.peripherals.macro_add_delay,
                            });
                        }
                        if ui.button("+ Release").clicked() && self.peripherals.macro_steps.len() < 60 {
                            self.peripherals.macro_steps.push(MacroStep {
                                key: self.peripherals.macro_add_key as u8,
                                press: false,
                                delay_ms: self.peripherals.macro_add_delay,
                            });
                        }
                        if ui.button("Clear").clicked() {
                            self.peripherals.macro_steps.clear();
                        }
                    });
                    ui.add_space(10.0);
                    let mut remove_idx = None;
                    for (idx, step) in self.peripherals.macro_steps.iter_mut().enumerate() {
                        ui.push_id(("macro-step", idx), |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("{:>2}.", idx + 1)).font(style::mono(12.0)).color(pal.muted));
                                ui.label(
                                    RichText::new(if step.press { "Down" } else { "Up" })
                                        .color(if step.press { pal.ok } else { pal.warn }),
                                );
                                ui.label(RichText::new(key_name(step.key)).font(style::heading_font(13.0)).color(pal.text));
                                ui.add(egui::DragValue::new(&mut step.delay_ms).range(0..=5000).suffix(" ms"));
                                if ui.button("×").clicked() {
                                    remove_idx = Some(idx);
                                }
                            });
                        });
                    }
                    if let Some(i) = remove_idx {
                        self.peripherals.macro_steps.remove(i);
                    }
                    ui.add_space(10.0);
                    let can_apply = ready && !self.peripherals.macro_steps.is_empty();
                    if ui
                        .add_enabled(can_apply, egui::Button::new("Save macro to key"))
                        .clicked()
                    {
                        *action = Some(Action::KeyboardMacro {
                            source: self.peripherals.source,
                            steps: self.peripherals.macro_steps.clone(),
                        });
                    }
                });
            }
            DeviceSubTab::Lighting => {
                self.native_lighting_card(ui, true, action);
            }
            DeviceSubTab::Power => {
                style::card(ui, Some("Onboard profiles"), |ui| {
                    if let Some(s) = &self.peripherals.snapshot {
                        if let Some(prof) = s.profile {
                            ui.label(
                                RichText::new(format!("Active onboard profile: {}", prof + 1))
                                    .font(style::heading_font(14.0))
                                    .color(pal.text),
                            );
                            ui.add_space(8.0);
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        for idx in 0..6u8 {
                            if style::pill(ui, &format!("Profile {}", idx + 1), self.peripherals.profile == idx) {
                                self.peripherals.profile = idx;
                            }
                        }
                    });
                    ui.add_space(10.0);
                    if ui
                        .add_enabled(self.peripherals.snapshot.is_some(), egui::Button::new("Switch profile"))
                        .clicked()
                    {
                        *action = Some(Action::Profile(self.peripherals.profile));
                    }
                });
            }
        }
    }

    fn mouse_device_tabs(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        let pal = style::palette();
        let has_snap = self.peripherals.snapshot.is_some();

        match self.peripherals.subtab {
            DeviceSubTab::Primary => {
                mouse_editor(ui, &mut self.peripherals, action);
            }
            DeviceSubTab::Secondary => {
                style::card(ui, Some("DPI stages"), |ui| {
                    ui.add_enabled_ui(has_snap, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for st in 1..=4u8 {
                                let label = if let Some(dpis) = self.peripherals.snapshot.as_ref().and_then(|s| s.dpi) {
                                    format!("Stage {st} ({})", dpis[(st - 1) as usize])
                                } else {
                                    format!("Stage {st}")
                                };
                                if style::pill(ui, &label, self.peripherals.stage == st) {
                                    self.peripherals.stage = st;
                                    if let Some(dpis) = self.peripherals.snapshot.as_ref().and_then(|s| s.dpi) {
                                        self.peripherals.dpi = dpis[(st - 1) as usize];
                                    }
                                }
                            }
                        });
                        ui.add_space(8.0);
                        ui.add(egui::Slider::new(&mut self.peripherals.dpi, 100..=26000).step_by(50.0).text("DPI"));
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            if style::primary(ui, "Apply DPI").clicked() {
                                *action = Some(Action::Dpi {
                                    stage: self.peripherals.stage,
                                    value: self.peripherals.dpi,
                                });
                            }
                            if ui.button("Set active stage").clicked() {
                                *action = Some(Action::DpiStage(self.peripherals.stage));
                            }
                        });
                    });
                });

                style::card(ui, Some("Sensor & response"), |ui| {
                    ui.add_enabled_ui(has_snap, |ui| {
                        style::row(ui, "Polling rate", |ui| {
                            ui.horizontal_wrapped(|ui| {
                                for (v, label) in [(0, "125 Hz"), (1, "250 Hz"), (2, "500 Hz"), (3, "1000 Hz")] {
                                    if style::pill(ui, label, self.peripherals.polling == v) {
                                        self.peripherals.polling = v;
                                        *action = Some(Action::Polling(v));
                                    }
                                }
                            });
                        });
                        ui.add_space(4.0);
                        style::row(ui, "Button debounce", |ui| {
                            ui.horizontal_wrapped(|ui| {
                                for (v, label) in [(2, "12 ms"), (3, "16 ms"), (4, "20 ms"), (5, "24 ms"), (6, "28 ms"), (7, "32 ms")] {
                                    if style::pill(ui, label, self.peripherals.debounce == v) {
                                        self.peripherals.debounce = v;
                                        *action = Some(Action::Debounce(v));
                                    }
                                }
                            });
                        });
                        ui.add_space(4.0);
                        style::row(ui, "Angle snapping", |ui| {
                            if style::toggle(ui, &mut self.peripherals.angle, "").changed() {
                                *action = Some(Action::Angle(self.peripherals.angle));
                            }
                        });
                        ui.add_space(4.0);
                        style::row(ui, "Lift-off distance", |ui| {
                            ui.horizontal_wrapped(|ui| {
                                if style::pill(ui, "Low", !self.peripherals.high) {
                                    self.peripherals.high = false;
                                }
                                if style::pill(ui, "High", self.peripherals.high) {
                                    self.peripherals.high = true;
                                }
                            });
                        });
                        ui.checkbox(&mut self.peripherals.calibration_confirmed, "Reset surface calibration on apply");
                        if ui
                            .add_enabled(self.peripherals.calibration_confirmed, egui::Button::new("Apply lift-off"))
                            .clicked()
                        {
                            *action = Some(Action::LiftOff {
                                high: self.peripherals.high,
                                reset_calibration_confirmed: true,
                            });
                        }
                    });
                });

                style::card(ui, Some("Onboard profiles"), |ui| {
                    ui.add_enabled_ui(has_snap, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for idx in 0..5u8 {
                                if style::pill(ui, &format!("Profile {}", idx + 1), self.peripherals.profile == idx) {
                                    self.peripherals.profile = idx;
                                    *action = Some(Action::Profile(idx));
                                }
                            }
                        });
                    });
                });
            }
            DeviceSubTab::Lighting => {
                self.native_lighting_card(ui, false, action);
            }
            DeviceSubTab::Power => {
                style::card(ui, Some("Battery & sleep"), |ui| {
                    let state = self.peripherals.snapshot.as_ref();
                    battery_gauge(
                        ui,
                        state.and_then(|s| s.battery),
                        state.and_then(|s| s.charging),
                    );
                    ui.add_space(12.0);
                    let can_power = state.is_some_and(|s| {
                        s.profile.is_some() && s.bindings.is_some() && s.sleep.is_some() && s.warning.is_some()
                    });
                    ui.add_enabled_ui(can_power, |ui| {
                        style::row(ui, "Sleep timer", |ui| {
                            ui.horizontal_wrapped(|ui| {
                                for (v, label) in [(0, "1m"), (1, "2m"), (2, "3m"), (3, "5m"), (4, "10m"), (255, "Never")] {
                                    if style::pill(ui, label, self.peripherals.sleep == v) {
                                        self.peripherals.sleep = v;
                                    }
                                }
                            });
                        });
                        ui.add_space(6.0);
                        style::row(ui, "Low-battery alert", |ui| {
                            ui.add(egui::Slider::new(&mut self.peripherals.warning, 0..=50).step_by(5.0).suffix(" %"));
                        });
                        ui.add_space(8.0);
                        if style::primary(ui, "Apply power settings").clicked() {
                            *action = Some(Action::Power {
                                sleep: self.peripherals.sleep,
                                warning: self.peripherals.warning,
                            });
                        }
                    });
                    if let Some(sleep) = state.and_then(|s| s.sleep) {
                        ui.add_space(4.0);
                        ui.label(RichText::new(format!("Active sleep: {}", sleep_label(sleep))).small().color(pal.muted));
                    }
                });
            }
        }
    }

    fn headset_device_tab(&mut self, ui: &mut egui::Ui, _action: &mut Option<Action>) {
        let pal = style::palette();
        style::card(ui, Some("Battery & connection"), |ui| {
            let state = self.peripherals.snapshot.as_ref();
            battery_gauge(
                ui,
                state.and_then(|s| s.battery),
                state.and_then(|s| s.charging),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 4.0, pal.ok);
                ui.label(RichText::new("USB dongle connected").small().color(pal.muted));
            });
        });
    }

    fn native_lighting_card(&mut self, ui: &mut egui::Ui, keyboard: bool, action: &mut Option<Action>) {
        let pal = style::palette();
        let p = &mut self.peripherals;
        style::card(ui, Some("Hardware lighting"), |ui| {
            if let Some(s) = &p.snapshot {
                if !s.lighting.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        for l in &s.lighting {
                            let zname = match l.zone {
                                0 => "Logo",
                                1 => "Scroll wheel",
                                2 => "Underglow",
                                _ => "All zones",
                            };
                            if style::pill(ui, zname, p.lighting.zone == l.zone) {
                                p.lighting = l.clone();
                            }
                        }
                    });
                    ui.add_space(8.0);
                }
            }
            let modes: &[(u8, &str)] = if keyboard {
                &[
                    (0, "Static"),
                    (1, "Breathing"),
                    (2, "Color cycle"),
                    (3, "Reactive"),
                    (4, "Wave"),
                    (5, "Ripple"),
                    (6, "Starry night"),
                    (7, "Quicksand"),
                    (8, "Current"),
                    (9, "Rain drop"),
                ]
            } else {
                &[
                    (0, "Static"),
                    (1, "Breathing"),
                    (2, "Color cycle"),
                    (3, "Rainbow"),
                    (4, "Reactive"),
                    (5, "Comet"),
                    (6, "Battery"),
                ]
            };
            ui.horizontal_wrapped(|ui| {
                for &(m, label) in modes {
                    if style::pill(ui, label, p.lighting.mode == m) {
                        p.lighting.mode = m;
                    }
                }
            });
            ui.add_space(10.0);
            if !keyboard {
                style::row(ui, "Zone", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (z, label) in [(3, "All"), (0, "Logo"), (1, "Wheel"), (2, "Underglow")] {
                            if style::pill(ui, label, p.lighting.zone == z) {
                                p.lighting.zone = z;
                            }
                        }
                    });
                });
                if matches!(p.lighting.mode, 3 | 5) {
                    style::row(ui, "Direction", |ui| {
                        style::toggle(ui, &mut p.lighting.reverse, "Reverse");
                    });
                }
            }
            let color = !keyboard || matches!(p.lighting.mode, 0 | 1 | 3 | 6 | 8 | 9);
            let dual = keyboard && matches!(p.lighting.mode, 1 | 3 | 6 | 8 | 9);
            let background = keyboard && matches!(p.lighting.mode, 6 | 8 | 9);
            if color {
                style::row(ui, "Colour", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.color_edit_button_srgb(&mut p.lighting.colors[0]);
                        if dual {
                            ui.checkbox(&mut p.lighting.dual, "Secondary");
                            if p.lighting.dual {
                                ui.color_edit_button_srgb(&mut p.lighting.colors[1]);
                            }
                        }
                        if background {
                            ui.label(RichText::new("Background").color(pal.muted));
                            ui.color_edit_button_srgb(&mut p.lighting.colors[2]);
                        }
                    });
                });
            }
            if keyboard && color || !keyboard && p.lighting.mode == 5 {
                style::row(ui, "Random", |ui| {
                    style::toggle(ui, &mut p.lighting.random, "");
                });
            }
            style::row(ui, "Brightness", |ui| {
                ui.add(egui::Slider::new(&mut p.lighting.brightness, 0..=100).suffix(" %"));
            });
            if keyboard && p.lighting.mode != 0 || !keyboard && p.lighting.mode == 3 {
                style::row(ui, "Speed", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (s, label) in [(0, "Slow"), (1, "Medium"), (2, "Fast")] {
                            if style::pill(ui, label, p.lighting.speed == s) {
                                p.lighting.speed = s;
                            }
                        }
                    });
                });
            }
            let valid = keyboard || p.lighting.zone == 3 || matches!(p.lighting.mode, 0 | 1 | 2 | 4);
            if !valid {
                ui.label(RichText::new("Select All zones for this effect.").small().color(pal.warn));
            }
            ui.add_space(8.0);
            if ui
                .add_enabled(valid, egui::Button::new("Apply lighting"))
                .clicked()
            {
                *action = Some(Action::Lighting(p.lighting.clone()));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(
        ctx: &egui::Context,
        panel: &mut Panel,
        events: Vec<egui::Event>,
    ) -> (egui::FullOutput, Option<Action>) {
        let mut action = None;
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(650.0, 1200.0),
                )),
                events,
                ..Default::default()
            },
            |ui| mouse_editor(ui, panel, &mut action),
        );
        output.textures_delta.clear();
        (output, action)
    }

    #[test]
    fn mouse_editor_lists_eight_slots_and_emits_checked_apply_and_restore() {
        let ctx = egui::Context::default();
        style::apply_theme(&ctx, true);
        let bindings = [0x1f0, 0x1f1, 0x1f2, 0x28, 0x1e5, 0x1e6, 0x1e8, 0x1e9];
        let mut panel = Panel {
            slot: 4,
            destination: 0x68,
            snapshot: Some(Snapshot {
                profile: Some(2),
                bindings: Some(bindings),
                restore_available: true,
                ..Default::default()
            }),
            ..Default::default()
        };
        for _ in 0..3 {
            render(&ctx, &mut panel, Vec::new());
        }
        for (label, restore) in [("Apply selected button", false), ("Restore previous", true)] {
            let (output, _) = render(&ctx, &mut panel, Vec::new());
            let texts: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|s| {
                    if let egui::Shape::Text(t) = &s.shape {
                        Some(t)
                    } else {
                        None
                    }
                })
                .collect();
            for i in 0..8 {
                assert!(texts
                    .iter()
                    .any(|t| t.galley.job.text.starts_with(&format!("Slot {i} "))));
            }
            let t = texts.iter().find(|t| t.galley.job.text == label).unwrap();
            let pos = t.pos + t.galley.rect.center().to_vec2();
            render(
                &ctx,
                &mut panel,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            let (_, action) = render(
                &ctx,
                &mut panel,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            match action.unwrap() {
                Action::MouseBindingChecked {
                    slot,
                    destination,
                    profile,
                    bindings: b,
                } if !restore => {
                    assert_eq!((slot, destination, profile), (4, 0x68, 2));
                    assert_eq!(b, bindings);
                }
                Action::RestorePrevious {
                    profile,
                    bindings: b,
                } if restore => {
                    assert_eq!(profile, 2);
                    assert_eq!(b, bindings);
                }
                other => panic!("Unexpected action {other:?}"),
            }
        }
    }

    #[test]
    fn binding_choices_cover_extended_keys_and_use_separate_keyboard_codes() {
        let targets = mouse_targets();
        for n in 13..=24 {
            assert!(targets.contains(&(0x68 + n - 13, format!("F{n}"))));
        }
        assert_eq!(mouse_binding_label(0x28), "Enter");
        assert_eq!(mouse_binding_label(0xffff), "Unknown 0xFFFF");
        assert_eq!(KEYBOARD_SOURCES.len(), 67);
        assert!(KEYBOARD_SOURCES.contains(&(0x2b, "Enter")));
        assert!(KEYBOARD_EXTRA.contains(&(0x70, "F1")));
        assert_eq!(initial_thumb_slot(&[0, 0, 0, 0x28, 0x1e5, 0, 0, 0]), 4);
        assert_eq!(initial_thumb_slot(&[0, 0, 0, 0x1e4, 0x28, 0, 0, 0]), 3);
    }
}
