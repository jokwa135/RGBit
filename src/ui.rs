use crate::color::{Gain, Rgb};
use crate::config::{Config, DeviceSettings, Lighting};
use crate::devices::{falchion, DeviceKind, Effect};
use crate::engine::{BoardLighting, Cmd, DeviceInfo, Engine, HeaderLighting};
use crate::style::{self, Icon};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const TASK_NAME: &str = "RGBit";
mod color_well;
mod workspace;
mod peripherals;

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Lighting,
    Keyboard,
    Peripherals,
    Fans,

    Settings,
}

#[derive(Default)]
struct TrayFlags {
    show: AtomicBool,
    off: AtomicBool,
    quit: AtomicBool,
    notice: Mutex<Option<String>>,
}

pub struct App {
    peripherals: peripherals::Panel,
    selected: String,
    lights_enabled: bool,
    preview: bool,
    notice: String,
    cfg: Config,
    engine: Arc<Mutex<Option<Engine>>>,
    devices: Vec<DeviceInfo>,
    log: Vec<String>,
    started: bool,
    tab: Tab,
    brush: [u8; 3],
    calib_code: u8,
    white_test: bool,
    new_profile: String,
    autostart: bool,
    flags: Arc<TrayFlags>,
    allow_close: bool,
    _tray: Option<crate::tray::TrayIcon>,
    keys: Vec<falchion::Key>,
    fans: crate::fans::FanPanel,
}

fn to_c32(c: Rgb) -> Color32 {
    style::c32(c)
}

const SWATCHES: [Rgb; 10] = [
    Rgb::new(255, 255, 255),
    Rgb::new(255, 0, 0),
    Rgb::new(255, 96, 0),
    Rgb::new(255, 200, 0),
    Rgb::new(0, 255, 64),
    Rgb::new(0, 220, 255),
    Rgb::new(0, 80, 255),
    Rgb::new(140, 0, 255),
    Rgb::new(255, 0, 160),
    Rgb::new(255, 40, 80),
];

/// Row of preset colour dots; returns the clicked one.
fn swatch_row(ui: &mut egui::Ui, current: Rgb) -> Option<Rgb> {
    let pal = style::palette();
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for c in SWATCHES {
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
            let sel = c == current;
            let p = ui.painter();
            if sel {
                p.circle_stroke(rect.center(), 11.5, Stroke::new(2.0, pal.text));
            } else if resp.hovered() {
                p.circle_stroke(rect.center(), 11.5, Stroke::new(1.5, pal.muted));
            }
            p.circle_filled(rect.center(), 9.0, to_c32(c));
            if !sel && !resp.hovered() {
                p.circle_stroke(rect.center(), 9.0, Stroke::new(1.0, pal.border));
            }
            if resp.clicked() {
                picked = Some(c);
            }
            resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
    });
    picked
}

fn task_exists() -> bool {
    std::process::Command::new("schtasks")
        .args(["/Query", "/TN", TASK_NAME])
        .creation_flags_hidden()
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn open_external_url(url: &str) {
    let open_w: Vec<u16> = "open\0".encode_utf16().collect();
    let url_w: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            std::ptr::null_mut(),
            open_w.as_ptr(),
            url_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        );
    }
}

trait HiddenWindow {
    fn creation_flags_hidden(&mut self) -> &mut Self;
}
impl HiddenWindow for std::process::Command {
    fn creation_flags_hidden(&mut self) -> &mut Self {
        use std::os::windows::process::CommandExt;
        self.creation_flags(0x0800_0000) // CREATE_NO_WINDOW
    }
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = cc.egui_ctx.clone();
        let args: Vec<String> = std::env::args().collect();
        let preview = args.iter().any(|a| a == "--preview");
        let mut cfg = Config::load();
        if let Some(theme) = args.iter().find_map(|a| a.strip_prefix("--theme=")) {
            cfg.dark_mode = theme != "light";
        }
        style::apply_theme(&ctx, cfg.dark_mode);
        let flags = Arc::new(TrayFlags::default());

        // Native Win32 tray icon + single-instance wakeup window.
        let tray = if preview {
            None
        } else {
            let flags = flags.clone();
            let ctx = ctx.clone();
            crate::tray::create(Box::new(move |action| {
                match action {
                    crate::tray::TrayAction::Show => flags.show.store(true, Ordering::SeqCst),
                    crate::tray::TrayAction::LightsOff => flags.off.store(true, Ordering::SeqCst),
                    crate::tray::TrayAction::Quit => flags.quit.store(true, Ordering::SeqCst),
                }
                ctx.request_repaint();
            }))
        };

        // Detect devices off the UI thread (SMBus probing takes a few seconds).
        let tab = match args.iter().find_map(|a| a.strip_prefix("--tab=")) {
            Some("peripherals") => Tab::Peripherals,
            Some("keyboard") => Tab::Keyboard,
            Some("fans") => Tab::Fans,

            Some("settings") => Tab::Settings,
            _ => Tab::Lighting,
        };
        let engine = Arc::new(Mutex::new(if preview { Some(Engine::preview()) } else { None }));
        if !preview {
            let engine = engine.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let e = Engine::start();
                *engine.lock().unwrap() = Some(e);
                ctx.request_repaint();
            });
        }

        let mut notice = cfg.load_error.clone().unwrap_or_default();
        let mut fans = if preview {
            crate::fans::FanPanel::preview()
        } else {
            crate::fans::FanPanel::default()
        };
        if preview {
            if let Some(zoom) = args
                .iter()
                .find_map(|a| a.strip_prefix("--zoom="))
                .and_then(|v| v.parse::<f32>().ok())
                .filter(|v| (0.75..=2.0).contains(v))
            {
                ctx.set_zoom_factor(zoom);
            }
            match std::env::var("RGBIT_QA_CASE").as_deref() {
                Ok("hot") => {
                    fans.status.overheat = true;
                    if let Some(Ok(reading)) = &mut fans.status.reading {
                        reading.temps[0].1 = 91;
                    }
                    cfg.fan_modes.insert(0, crate::fans::FanMode::Fixed(100));
                }
                Ok("manual") => {
                    cfg.fan_modes.insert(0, crate::fans::FanMode::Fixed(70));
                }
                Ok("sensor-error") => {
                    fans.status.reading = Some(Err(
                        "Synthetic QA error: sensor bus is busy. Existing cooling settings are unchanged.".into(),
                    ));
                }
                Ok("save-error") => {
                    notice="Synthetic QA: could not save settings because the destination is read-only. Existing configuration is preserved.".into();
                }
                Ok("long-profile") => {
                    let profile = cfg.profile().clone();
                    let name =
                        "A long profile name for testing narrow-window truncation and dropdown behavior".to_string();
                    cfg.profiles.insert(name.clone(), profile);
                    cfg.active_profile = name;
                }
                _ => {}
            }
        }
        Self {
            selected: args
                .iter()
                .find_map(|a| a.strip_prefix("--device="))
                .unwrap_or_default()
                .to_string(),
            lights_enabled: true,
            peripherals: peripherals::Panel::default(),
            preview,
            notice,
            cfg,
            engine,
            devices: Vec::new(),
            log: Vec::new(),
            started: false,
            tab,
            brush: [255, 255, 255],
            calib_code: 0x08,
            white_test: false,
            new_profile: String::new(),
            autostart: !preview && task_exists(),
            flags,
            allow_close: false,
            _tray: tray,
            keys: falchion::layout(),
            fans,
        }
    }

    fn settings(&self, id: &str) -> DeviceSettings {
        self.cfg.profile().devices.get(id).cloned().unwrap_or(DeviceSettings {
            synced: true,
            ..Default::default()
        })
    }

    fn settings_mut(&mut self, id: &str) -> &mut DeviceSettings {
        self.cfg
            .profile_mut()
            .devices
            .entry(id.to_string())
            .or_insert(DeviceSettings {
                synced: true,
                ..Default::default()
            })
    }

    /// Correction actually sent to the keyboard: per-key gain x keyboard brightness.
    fn keyboard_gains(&self) -> std::collections::BTreeMap<u8, Gain> {
        let b = self.cfg.keyboard_brightness.clamp(0.0, 1.0);
        self.keys
            .iter()
            .map(|k| {
                let g = self.cfg.keyboard_gains.get(&k.code).copied().unwrap_or_default();
                (
                    k.code,
                    Gain {
                        r: g.r * b,
                        g: g.g * b,
                        b: g.b * b,
                    },
                )
            })
            .collect()
    }

    /// Push the current settings to every device. Devices following "All devices"
    /// with an animated effect are driven frame-by-frame by the app so they stay in sync.
    fn apply_all(&self) {
        self.peripherals.cancel_live();
        let guard = self.engine.lock().unwrap();
        let Some(engine) = guard.as_ref() else { return };
        if !self.lights_enabled {
            engine.set_animation(None);
            for info in &self.devices {
                engine.send(&info.id, Cmd::Effect(Effect::Off, 0));
            }
            return;
        }
        let global = self.cfg.profile().global.clone();
        let mut animated_ids = Vec::new();
        for info in &self.devices {
            if info.kind == DeviceKind::Keyboard {
                engine.send(&info.id, Cmd::Gains(self.keyboard_gains()));
                if self.white_test {
                    engine.send(&info.id, Cmd::Leds(vec![Rgb::WHITE; info.led_count]));
                    continue;
                }
            }
            let mut s = self.settings(&info.id);
            if info.colour_order {
                engine.send(&info.id, Cmd::ColourOrder(s.colour_order));
            }
            if !info.rgb_headers.is_empty() {
                let level = self.cfg.profile().brightness * s.brightness;
                s.init_rgb_headers(&info.rgb_headers);
                let lighting = if s.synced { &global } else { &s.lighting };
                let independent = level != 1.0
                    || (!s.synced && s.leds.is_some())
                    || info.rgb_headers.iter().any(|header| {
                        let settings = &s.rgb_headers[&header.number];
                        let header_lighting = if settings.synced { &global } else { &settings.lighting };
                        header_lighting.effect != lighting.effect || header_lighting.speed != lighting.speed
                    });
                if independent {
                    let headers = info
                        .rgb_headers
                        .iter()
                        .map(|header| {
                            let settings = &s.rgb_headers[&header.number];
                            let lighting = if settings.synced { &global } else { &settings.lighting };
                            HeaderLighting {
                                led_index: header.led_index,
                                effect: lighting.effect,
                                speed: lighting.speed,
                            }
                        })
                        .collect();
                    engine.send(
                        &info.id,
                        Cmd::Board(BoardLighting {
                            effect: lighting.effect,
                            speed: lighting.speed,
                            leds: if s.synced { None } else { s.leds.clone() },
                            headers,
                            brightness: level,
                        }),
                    );
                    continue;
                }
            }
            let level = self.cfg.profile().brightness * s.brightness;
            if level != 1.0 {
                let lighting = if s.synced { &global } else { &s.lighting };
                engine.send(
                    &info.id,
                    Cmd::Board(BoardLighting {
                        effect: lighting.effect,
                        speed: lighting.speed,
                        leds: if s.synced { None } else { s.leds.clone() },
                        headers: Vec::new(),
                        brightness: level,
                    }),
                );
            } else if !s.synced {
                let cmd = match &s.leds {
                    Some(l) => Cmd::Leds(l.clone()),
                    // No device runs these itself: its worker animates them.
                    None if crate::engine::is_software(s.lighting.effect) => Cmd::Board(BoardLighting {
                        effect: s.lighting.effect,
                        speed: s.lighting.speed,
                        leds: None,
                        headers: Vec::new(),
                        brightness: level,
                    }),
                    None => Cmd::Effect(s.lighting.effect, s.lighting.speed),
                };
                engine.send(&info.id, cmd);
            } else if crate::engine::is_animated(global.effect) {
                animated_ids.push(info.id.clone());
            } else {
                // Shared static/off: each device holds it in hardware.
                engine.send(&info.id, Cmd::Effect(global.effect, global.speed));
            }
        }
        engine.set_animation((!animated_ids.is_empty()).then_some(crate::engine::Animation {
            effect: global.effect,
            speed: global.speed,
            device_ids: animated_ids,
        }));
    }

    fn apply_device(&self, _info: &DeviceInfo) {
        self.apply_all();
    }

    fn lights_off(&mut self) {
        self.lights_enabled = false;
        if !self.preview {
            if let Some(name) = self.cfg.ir_off_button.clone() {
                let flags = self.flags.clone();
                std::thread::spawn(move || {
                    let result = std::env::current_exe().and_then(|exe| {
                        std::process::Command::new(exe.with_file_name("rgbit-ir.exe"))
                            .args(["send", &name])
                            .creation_flags_hidden()
                            .output()
                    });
                    let message = match result {
                        Ok(output) if output.status.success() => {
                            "IR audio sent; receiving device response is not observable by RGBit.".to_string()
                        }
                        Ok(output) => format!("IR send failed: {}", String::from_utf8_lossy(&output.stderr).trim()),
                        Err(e) => format!("Could not start RGBit Remote: {e}"),
                    };
                    *flags.notice.lock().unwrap() = Some(message);
                });
            }
        }
        if let Some(engine) = self.engine.lock().unwrap().as_ref() {
            engine.set_animation(None);
            for d in &self.devices {
                engine.send(&d.id, Cmd::Effect(Effect::Off, 0));
            }
        }
    }

    fn save_and_apply(&mut self) {
        self.notice = self
            .cfg
            .try_save()
            .err()
            .map(|e| format!("Could not save settings: {e}"))
            .unwrap_or_default();
        self.apply_all();
    }

    // ---------- widgets ----------

    fn effect_editor(ui: &mut egui::Ui, l: &mut Lighting) -> bool {
        let mut changed = false;
        let names = ["Off", "Static", "Breathing", "Spectrum", "Wave", "Strobe", "Jump RGB", "Fade RGB"];
        let cur = match l.effect {
            Effect::Off => 0,
            Effect::Static(_) => 1,
            Effect::Breathing(_) => 2,
            Effect::Spectrum => 3,
            Effect::Wave => 4,
            Effect::Strobe(_) => 5,
            Effect::Jump => 6,
            Effect::Fade | Effect::StarryNight(_) | Effect::Comet(_) | Effect::FlashDash(_) => 7,
        };
        let color = match l.effect {
            Effect::Static(c)
            | Effect::Breathing(c)
            | Effect::Strobe(c)
            | Effect::StarryNight(c)
            | Effect::Comet(c)
            | Effect::FlashDash(c) => c,
            _ => Rgb::new(0, 120, 255),
        };
        let pal = style::palette();
        // Deliberate fixed-row effect chooser, no text-dependent wrapping.
        for range in [0..3, 3..6, 6..8] {
            let count = range.len();
            let width = (ui.available_width() - 6.0 * (count - 1) as f32) / count as f32;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.spacing_mut().button_padding.x = 4.0;
                for i in range {
                    let selected = i == cur;
                    let label = names[i];
                    let response = ui.add_sized(
                        Vec2::new(width, 44.0),
                        egui::Button::new(egui::RichText::new(label).size(12.5).color(if selected {
                            pal.text
                        } else {
                            pal.muted
                        }))
                        .fill(if selected { pal.accent_hi } else { pal.card_hi })
                        .stroke(Stroke::new(
                            1.0,
                            if selected { pal.accent } else { pal.border },
                        ))
                        .corner_radius(CornerRadius::same(7)),
                    );
                    let band = response.rect.shrink2(Vec2::new(9.0, 6.0));
                    for n in 0..12 {
                        let c = match i {
                            0 => Rgb::new(55, 62, 73),
                            1 => color,
                            2 => color.scale(0.15 + 0.85 * (n as f32 / 11.0 * std::f32::consts::PI).sin()),
                            5 if n % 3 == 0 => color,
                            5 => Rgb::new(55, 62, 73),
                            6 => crate::engine::frame(Effect::Jump, 0, n as f32, &[0.0])[0],
                            7 => crate::engine::frame(Effect::Fade, 0, n as f32, &[0.0])[0],
                            _ => Rgb::from_hue(n as f32 / 12.0 * 360.0),
                        };
                        let x = band.left() + band.width() * n as f32 / 12.0;
                        ui.painter().rect_filled(
                            Rect::from_min_size(Pos2::new(x, band.top()), Vec2::new(band.width() / 12.0 + 0.5, 3.0)),
                            CornerRadius::ZERO,
                            to_c32(c),
                        );
                    }
                    if response.clicked() && !selected {
                        l.effect = match i {
                            0 => Effect::Off,
                            1 => Effect::Static(color),
                            2 => Effect::Breathing(color),
                            3 => Effect::Spectrum,
                            4 => Effect::Wave,
                            5 => Effect::Strobe(color),
                            6 => Effect::Jump,
                            _ => Effect::Fade,
                        };
                        changed = true;
                    }
                }
            });
        }
        if let Effect::Static(c)
        | Effect::Breathing(c)
        | Effect::Strobe(c)
        | Effect::StarryNight(c)
        | Effect::Comet(c)
        | Effect::FlashDash(c) = &mut l.effect
        {
            ui.add_space(2.0);
            if ui.available_width() < 400.0 {
                changed |= color_well::show(ui, c);
                if let Some(p) = swatch_row(ui, *c) {
                    *c = p;
                    changed = true;
                }
            } else {
                style::row(ui, "Colour", |ui| {
                    let mut rgb = [c.r, c.g, c.b];
                    if egui::color_picker::color_edit_button_srgb(ui, &mut rgb).changed() {
                        *c = Rgb::new(rgb[0], rgb[1], rgb[2]);
                        changed = true;
                    }
                    ui.add_space(6.0);
                    if let Some(p) = swatch_row(ui, *c) {
                        *c = p;
                        changed = true;
                    }
                });
            }
        }
        if crate::engine::is_animated(l.effect) {
            style::row(ui, "Speed", |ui| {
                ui.label(egui::RichText::new("Slow").small().color(pal.muted));
                changed |= ui
                    .add(egui::Slider::new(&mut l.speed, 0..=4).show_value(false))
                    .changed();
                ui.label(egui::RichText::new("Fast").small().color(pal.muted));
            });
        }
        changed
    }

    /// Keyboard drawn as keycaps on a dark plate. Returns the clicked/dragged key.
    fn keyboard_view(&mut self, ui: &mut egui::Ui, colors: &[Rgb], paint: bool) -> Option<usize> {
        let pal = style::palette();
        let width = ui.available_width().min(820.0);
        let pad = 12.0;
        let unit = (width - pad * 2.0) / 16.0;
        let (plate, resp) = ui.allocate_exact_size(Vec2::new(width, unit * 5.0 + pad * 2.0), Sense::click_and_drag());
        let p = ui.painter_at(plate.expand(4.0));
        p.rect_filled(plate, CornerRadius::same(12), pal.stage);
        p.rect_stroke(
            plate,
            CornerRadius::same(12),
            Stroke::new(1.0, pal.stage_border),
            egui::StrokeKind::Inside,
        );
        let origin = plate.min + Vec2::splat(pad);
        let pointer = resp.interact_pointer_pos();
        let hover = resp.hover_pos();
        let mut hit = None;
        let cap_body = Color32::from_rgb(28, 34, 44);
        for (i, k) in self.keys.iter().enumerate() {
            let r = Rect::from_min_size(
                Pos2::new(origin.x + k.x * unit, origin.y + k.y * unit),
                Vec2::new(k.w * unit, unit),
            )
            .shrink(2.5);
            let c = colors.get(i).copied().unwrap_or(Rgb::BLACK);
            let lit = c.r as u32 + c.g as u32 + c.b as u32 > 30;
            // Glow under the key, shadow, cap body, lit top face.
            if lit {
                p.rect_filled(r.expand(2.5), CornerRadius::same(7), to_c32(c).gamma_multiply(0.22));
            }
            p.rect_filled(
                r.translate(Vec2::new(0.0, 2.0)),
                CornerRadius::same(6),
                Color32::from_black_alpha(160),
            );
            p.rect_filled(r, CornerRadius::same(6), cap_body);
            let face = r.shrink2(Vec2::new(2.5, 2.0)).translate(Vec2::new(0.0, -1.0));
            let face_col = if lit {
                style::lerp_color(cap_body, to_c32(c), 0.85)
            } else {
                Color32::from_rgb(38, 44, 54)
            };
            p.rect_filled(face, CornerRadius::same(5), face_col);
            let hovered = hover.is_some_and(|h| r.contains(h));
            let selected = !paint || k.code == self.calib_code;
            if k.code == self.calib_code && self.tab == Tab::Keyboard {
                p.rect_stroke(
                    r.expand(1.0),
                    CornerRadius::same(7),
                    Stroke::new(2.0, Color32::WHITE),
                    egui::StrokeKind::Outside,
                );
            } else if hovered {
                p.rect_stroke(
                    r,
                    CornerRadius::same(6),
                    Stroke::new(1.5, Color32::from_white_alpha(140)),
                    egui::StrokeKind::Outside,
                );
            }
            let _ = selected;
            let text = style::contrast_ink(face_col);
            p.text(
                face.center(),
                egui::Align2::CENTER_CENTER,
                k.label,
                egui::FontId::proportional(11.5),
                text,
            );
            if (resp.clicked() || (paint && resp.dragged())) && pointer.is_some_and(|q| r.contains(q)) {
                hit = Some(i);
            }
        }
        if hover.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        hit
    }

    // ---------- pages ----------

    fn device_details(&mut self, ui: &mut egui::Ui) {
        let selected: Vec<_> = self
            .devices
            .iter()
            .filter(|d| d.id == self.selected || (self.selected == "memory" && d.kind == DeviceKind::Ram))
            .cloned()
            .collect();
        let pal = style::palette();
        for info in selected {
            let mut s = self.settings(&info.id);
            s.init_rgb_headers(&info.rgb_headers);
            let mut changed = false;
            ui.push_id(&info.id, |ui| {
                style::card(ui, None, |ui| {
                    ui.label(egui::RichText::new(&info.name).font(style::heading_font(15.0)).color(pal.text));
                    if let Some(error) = info.last_error.lock().unwrap().as_ref() {
                        ui.colored_label(pal.bad, error);
                    }
                    ui.label(
                        egui::RichText::new(format!("{} LEDs · {} zones", info.led_count, info.zones.len()))
                            .small()
                            .color(pal.muted),
                    );
                    changed |= style::toggle(ui, &mut s.synced, "Follow all").changed();
                    if s.synced {
                        s.leds = None;
                    }
                    if !s.synced && s.leds.is_none() {
                        changed |= Self::effect_editor(ui, &mut s.lighting);
                    } else if !s.synced {
                        style::hint(ui, "Using per-key colours.");
                    }
                });
                if info.colour_order {
                    style::card(ui, Some("Colour order"), |ui| {
                        for row in crate::devices::ColourOrder::ALL.chunks(3) {
                            let width = (ui.available_width() - 6.0 * 2.0) / 3.0;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                for &order in row {
                                    let selected = order == s.colour_order;
                                    let response = ui.add_sized(
                                        Vec2::new(width, 30.0),
                                        egui::Button::new(egui::RichText::new(order.label()).size(12.0).color(
                                            if selected { pal.text } else { pal.muted },
                                        ))
                                        .fill(if selected { pal.accent_hi } else { pal.card_hi })
                                        .stroke(Stroke::new(
                                            1.0,
                                            if selected { pal.accent } else { pal.border },
                                        ))
                                        .corner_radius(CornerRadius::same(7)),
                                    );
                                    if response.clicked() && !selected {
                                        s.colour_order = order;
                                        changed = true;
                                    }
                                }
                            });
                        }
                    });
                }
                for header in &info.rgb_headers {
                    let settings = s.rgb_headers.get_mut(&header.number).unwrap();
                    let label = format!("RGB Header {}", header.number);
                    ui.push_id(header.number, |ui| {
                        style::card(ui, None, |ui| {
                            ui.label(
                                egui::RichText::new(format!("12V RGB Header {}", header.number))
                                    .small()
                                    .color(pal.muted),
                            );
                            changed |= ui
                                .add(
                                    egui::TextEdit::singleline(&mut settings.name)
                                        .hint_text(&label)
                                        .desired_width(ui.available_width())
                                        .char_limit(80),
                                )
                                .changed();
                            changed |= style::toggle(ui, &mut settings.synced, "Follow all").changed();
                            if !settings.synced {
                                changed |= Self::effect_editor(ui, &mut settings.lighting);
                            }
                        });
                    });
                }
            });
            if changed {
                *self.settings_mut(&info.id) = s;
                self.save_and_apply();
            }
        }
    }

    fn tab_keyboard(&mut self, ui: &mut egui::Ui) {
        style::page_header(ui, "Keyboard", "");
        let Some(kb) = self.devices.iter().find(|d| d.kind == DeviceKind::Keyboard).cloned() else {
            style::card(ui, None, |ui| ui.label("Keyboard not found."));
            return;
        };
        let mut s = self.settings(&kb.id);
        let per_key = !s.synced && s.leds.is_some();
        let mut changed = false;

        let preview: Vec<Rgb> = match (&s.leds, self.white_test) {
            (_, true) => vec![Rgb::WHITE; kb.led_count],
            (Some(l), _) if per_key => l.clone(),
            _ => {
                let fx = if s.synced {
                    self.cfg.profile().global.effect
                } else {
                    s.lighting.effect
                };
                let c = match fx {
                    Effect::Static(c) | Effect::Breathing(c) => c,
                    Effect::Off => Rgb::BLACK,
                    _ => Rgb::new(150, 150, 160),
                };
                vec![c; kb.led_count]
            }
        };

        style::card(ui, Some("Per-key colours"), |ui| {
            ui.horizontal(|ui| {
                let mut on = per_key;
                if style::toggle(ui, &mut on, "Paint individual keys").changed() {
                    if on {
                        let base = match self.cfg.profile().global.effect {
                            Effect::Static(c) | Effect::Breathing(c) => c,
                            _ => Rgb::WHITE,
                        };
                        s.synced = false;
                        s.leds = Some(vec![base; kb.led_count]);
                    } else {
                        s.leds = None;
                        s.synced = true;
                    }
                    changed = true;
                }
            });
            if per_key {
                style::row(ui, "Brush", |ui| {
                    egui::color_picker::color_edit_button_srgb(ui, &mut self.brush);
                    let cur = Rgb::new(self.brush[0], self.brush[1], self.brush[2]);
                    if let Some(p) = swatch_row(ui, cur) {
                        self.brush = [p.r, p.g, p.b];
                    }
                    ui.add_space(8.0);
                    if ui.button("Fill all").clicked() {
                        s.leds = Some(vec![
                            Rgb::new(self.brush[0], self.brush[1], self.brush[2]);
                            kb.led_count
                        ]);
                        changed = true;
                    }
                });
            }
            ui.add_space(4.0);
            if let Some(i) = self.keyboard_view(ui, &preview, per_key) {
                if per_key {
                    if let Some(l) = s.leds.as_mut() {
                        let b = Rgb::new(self.brush[0], self.brush[1], self.brush[2]);
                        if l[i] != b {
                            l[i] = b;
                            changed = true;
                        }
                    }
                } else {
                    self.calib_code = self.keys[i].code;
                }
            }
        });
        if changed {
            *self.settings_mut(&kb.id) = s;
            self.cfg.save();
            self.apply_device(&kb);
        }

        let mut apply = false;
        style::card(ui, Some("Colour correction"), |ui| {
            style::row(ui, "White test", |ui| {
                if style::toggle(ui, &mut self.white_test, "White test").changed() {
                    apply = true;
                }
            });
            style::row(ui, "Key", |ui| {
                let label = self
                    .keys
                    .iter()
                    .find(|k| k.code == self.calib_code)
                    .map(|k| k.label)
                    .unwrap_or("?");
                egui::ComboBox::from_id_salt("calib-key")
                    .selected_text(label)
                    .show_ui(ui, |ui| {
                        for k in &self.keys {
                            let mark = if self.cfg.keyboard_gains.contains_key(&k.code) {
                                "  (corrected)"
                            } else {
                                ""
                            };
                            ui.selectable_value(&mut self.calib_code, k.code, format!("{}{}", k.label, mark));
                        }
                    });
            });
            let mut gain = self
                .cfg
                .keyboard_gains
                .get(&self.calib_code)
                .copied()
                .unwrap_or_default();
            let mut gchanged = false;
            for (name, v) in [("Red", &mut gain.r), ("Green", &mut gain.g), ("Blue", &mut gain.b)] {
                let mut pct = (*v * 100.0).round() as i32;
                style::row(ui, name, |ui| {
                    if ui.add(egui::Slider::new(&mut pct, 0..=100).suffix(" %")).changed() {
                        *v = pct as f32 / 100.0;
                        gchanged = true;
                    }
                });
            }
            style::row(ui, "", |ui| {
                if ui.button("Reset this key").clicked() {
                    gain = Gain::default();
                    gchanged = true;
                }
            });
            if gchanged {
                if gain.is_identity() {
                    self.cfg.keyboard_gains.remove(&self.calib_code);
                } else {
                    self.cfg.keyboard_gains.insert(self.calib_code, gain);
                }
                self.cfg.save();
                apply = true;
            }
            ui.separator();
            style::row(ui, "Keyboard brightness", |ui| {
                let mut pct = (self.cfg.keyboard_brightness * 100.0).round() as i32;
                if ui.add(egui::Slider::new(&mut pct, 10..=100).suffix(" %")).changed() {
                    self.cfg.keyboard_brightness = pct as f32 / 100.0;
                    self.cfg.save();
                    apply = true;
                }
            });
        });
        if apply {
            self.apply_device(&kb);
        }
    }

    fn tab_settings(&mut self, ui: &mut egui::Ui) {
        style::page_header(ui, "Settings", "");
        let pal = style::palette();
        let ver = env!("CARGO_PKG_VERSION");
        style::card(ui, Some("About"), |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                ui.painter().rect_filled(r, CornerRadius::same(8), pal.accent);
                for (i, h) in [16.0f32, 22.0, 14.0].iter().enumerate() {
                    let a = r.min + Vec2::new(7.5 + i as f32 * 8.0, 29.0 - *h);
                    ui.painter().rect_filled(
                        Rect::from_min_size(a, Vec2::new(5.0, *h)),
                        CornerRadius::same(2),
                        Color32::WHITE,
                    );
                }
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("RGBit").font(style::heading_font(18.0)).color(pal.text));
                    ui.label(egui::RichText::new(format!("v{ver}")).small().color(pal.muted));
                });
            });
            ui.add_space(10.0);
            for (k, v) in [
                ("Version", format!("v{ver}")),
                ("Author", "jokwa135".into()),
                ("License", "GPL-3.0".into()),
                ("Source", "github.com/jokwa135/RGBit".into()),
            ] {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(k).color(pal.muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(v).font(style::heading_font(13.0)).color(pal.text));
                    });
                });
            }
            ui.separator();
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Star on GitHub").clicked() && !self.preview {
                    open_external_url("https://github.com/jokwa135/RGBit");
                }
                if ui.button("Buy Me a Coffee").clicked() && !self.preview {
                    open_external_url("https://buymeacoffee.com/jokwa135");
                }
            });
        });
        style::card(ui, Some("Profiles"), |ui| {
            style::row(ui, "Active profile", |ui| {
                let names: Vec<String> = self.cfg.profiles.keys().cloned().collect();
                let mut active = self.cfg.active_profile.clone();
                egui::ComboBox::from_id_salt("profile")
                    .selected_text(&active)
                    .show_ui(ui, |ui| {
                        for n in &names {
                            ui.selectable_value(&mut active, n.clone(), n);
                        }
                    });
                if active != self.cfg.active_profile {
                    self.cfg.active_profile = active;
                    self.save_and_apply();
                }
                if self.cfg.profiles.len() > 1 && ui.button("Delete").clicked() {
                    let n = self.cfg.active_profile.clone();
                    self.cfg.profiles.remove(&n);
                    self.cfg.active_profile = self.cfg.profiles.keys().next().cloned().unwrap_or_default();
                    self.save_and_apply();
                }
            });
            style::row(ui, "New profile", |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_profile)
                        .hint_text("Name")
                        .desired_width(180.0),
                );
                if style::primary(ui, "Save current").clicked() && !self.new_profile.trim().is_empty() {
                    let p = self.cfg.profile().clone();
                    let n = self.new_profile.trim().to_string();
                    self.cfg.profiles.insert(n.clone(), p);
                    self.cfg.active_profile = n;
                    self.new_profile.clear();
                    self.cfg.save();
                }
            });
        });

        style::card(ui, Some("Appearance"), |ui| {
            style::row(ui, "Theme", |ui| {
                ui.horizontal_wrapped(|ui| {
                    if style::pill(ui, "Dark", self.cfg.dark_mode) && !self.cfg.dark_mode {
                        self.cfg.dark_mode = true;
                        style::apply_theme(ui.ctx(), true);
                        self.cfg.save();
                    }
                    if style::pill(ui, "Light", !self.cfg.dark_mode) && self.cfg.dark_mode {
                        self.cfg.dark_mode = false;
                        style::apply_theme(ui.ctx(), false);
                        self.cfg.save();
                    }
                });
            });
            ui.add_space(4.0);
            if style::toggle(ui, &mut self.cfg.reduce_motion, "Reduce interface motion").changed() {
                self.cfg.save();
            }
        });

        style::card(ui, Some("Startup"), |ui| {
            let mut auto = self.autostart;
            if style::toggle(ui, &mut auto, "Start with Windows").changed() {
                let exe = std::env::current_exe().unwrap_or_default();
                let _ = if auto {
                    std::process::Command::new("schtasks")
                        .args([
                            "/Create", "/TN", TASK_NAME, "/SC", "ONLOGON", "/RL", "HIGHEST", "/F", "/TR",
                        ])
                        .arg(format!("\"{}\" --tray", exe.display()))
                        .creation_flags_hidden()
                        .status()
                } else {
                    std::process::Command::new("schtasks")
                        .args(["/Delete", "/TN", TASK_NAME, "/F"])
                        .creation_flags_hidden()
                        .status()
                };
                self.autostart = task_exists();
            }
            if style::toggle(ui, &mut self.cfg.start_minimized, "Start hidden in tray").changed() {
                self.cfg.save();
            }
        });

        style::card(ui, Some("Infrared remote"), |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Open RGBit Remote").clicked() && !self.preview {
                    let result = std::env::current_exe()
                        .and_then(|exe| std::process::Command::new(exe.with_file_name("rgbit-ir.exe")).spawn());
                    if let Err(e) = result {
                        self.notice = format!("Could not open RGBit Remote: {e}");
                    }
                }
            });
            ui.add_space(6.0);
            let mut button = self.cfg.ir_off_button.clone().unwrap_or_default();
            style::row(ui, "Lights-off IR button", |ui| {
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut button)
                            .hint_text("Remote/Button")
                            .char_limit(161),
                    )
                    .changed()
                {
                    self.cfg.ir_off_button = (!button.trim().is_empty()).then(|| button.trim().to_string());
                    self.cfg.save();
                }
            });
        });

        let pal = style::palette();
        style::card(ui, None, |ui| {
            egui::CollapsingHeader::new("Diagnostics").show(ui, |ui| {
                egui::Frame::new()
                    .fill(pal.bg)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        for l in &self.log {
                            ui.label(egui::RichText::new(l).monospace().color(pal.muted));
                        }
                    });
            });
        });
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(message) = self.flags.notice.lock().unwrap().take() {
            self.notice = message;
        }
        if !self.started {
            let ready = self
                .engine
                .lock()
                .unwrap()
                .as_ref()
                .map(|e| (e.devices(), e.log.clone()));
            if let Some((devices, log)) = ready {
                self.devices = devices;
                if self.preview && std::env::var("RGBIT_QA_CASE").as_deref() == Ok("empty") {
                    self.devices.clear();
                }
                self.log = log;
                self.started = true;
                self.apply_all();
            }
        }
        if self.flags.show.swap(false, Ordering::SeqCst) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if self.flags.off.swap(false, Ordering::SeqCst) {
            self.lights_off();
        }
        // Hiding to the tray also ends the white test.
        if self.white_test && ctx.input(|i| i.viewport().close_requested()) {
            self.white_test = false;
            self.apply_all();
        }
        if self.flags.quit.swap(false, Ordering::SeqCst) {
            self.cfg.save();
            if let Err(error) = self.fans.shutdown() {
                self.notice = format!("Could not restore fan control: {error}. RGBit has not quit.");
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                return;
            }
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        // Closing the window hides it to the tray instead of quitting.
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close && !self.preview {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        // Fan thread runs all the time so fan curves and overheat failsafes
        // keep working while the window is hidden.
        self.fans.start(ctx, &self.cfg.fan_modes, &self.cfg.gpu_fan_modes);
        self.fans.poll();
        self.tick_live_lighting(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Err(e) = self.fans.shutdown() {
            crate::engine::log_line(&format!("Fan restoration failed on exit: {e}"));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw_ui(ui);
    }
}

impl App {
    fn draw_ui(&mut self, ui: &mut egui::Ui) {
        if style::is_dark() != self.cfg.dark_mode {
            style::apply_theme(ui.ctx(), self.cfg.dark_mode);
        }
        let pal = style::palette();
        let compact = ui.max_rect().width() < 1120.0;
        let active_theme = if self.cfg.dark_mode {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        ui.ctx().style_mut_of(active_theme, |s| {
            s.animation_time = if self.cfg.reduce_motion { 0.0 } else { 0.16 }
        });
        // The white test is only for calibrating; never leave the keyboard stuck on it.
        if self.white_test && self.tab != Tab::Keyboard {
            self.white_test = false;
            self.apply_all();
        }
        egui::Panel::left("nav")
            .resizable(false)
            .exact_size(if compact { 68.0 } else { 176.0 })
            .frame(
                egui::Frame::new()
                    .fill(pal.sidebar)
                    .stroke(Stroke::new(1.0, pal.sidebar_border))
                    .inner_margin(egui::Margin::symmetric(if compact { 10 } else { 12 }, 18)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::same(7), pal.accent);
                    for (i, h) in [14.0f32, 18.0, 12.0].iter().enumerate() {
                        let a = r.min + Vec2::new(6.0 + i as f32 * 6.5, 24.0 - *h);
                        ui.painter().rect_filled(
                            Rect::from_min_size(a, Vec2::new(4.5, *h)),
                            CornerRadius::same(2),
                            Color32::WHITE,
                        );
                    }
                    if !compact {
                        ui.label(
                            egui::RichText::new("RGBit")
                                .font(style::heading_font(20.0))
                                .color(pal.text),
                        );
                    }
                });
                ui.add_space(20.0);
                ui.spacing_mut().item_spacing.y = 4.0;
                for (tab, ic, name) in [
                    (Tab::Lighting, Icon::Light, "Lighting"),
                    (Tab::Keyboard, Icon::Keyboard, "Keyboard"),
                    (Tab::Peripherals, Icon::Devices, "Devices"),
                    (Tab::Fans, Icon::Fan, "Cooling"),
                    (Tab::Settings, Icon::Gear, "Settings"),
                ] {
                    if style::nav_item(ui, ic, name, self.tab == tab) {
                        self.tab = tab;
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    let errors = self
                        .devices
                        .iter()
                        .filter(|d| d.last_error.lock().unwrap().is_some())
                        .count();
                    let (dot, status) = if !self.started {
                        (pal.muted, "Scanning…".to_string())
                    } else if errors > 0 {
                        (pal.bad, format!("{errors} error(s)"))
                    } else {
                        (
                            pal.ok,
                            if self.preview {
                                "Preview mode".into()
                            } else {
                                format!("{} devices", self.devices.len())
                            },
                        )
                    };
                    ui.horizontal(|ui| {
                        let (d, response) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                        ui.painter().circle_filled(d.center(), 4.0, dot);
                        if !compact {
                            ui.label(egui::RichText::new(&status).small().color(pal.muted));
                        }
                        response.on_hover_text(status);
                    });
                    if style::side_button(
                        ui,
                        if self.cfg.dark_mode { Icon::Light } else { Icon::Moon },
                        if self.cfg.dark_mode { "Light mode" } else { "Dark mode" },
                    ) {
                        self.cfg.dark_mode = !self.cfg.dark_mode;
                        style::apply_theme(ui.ctx(), self.cfg.dark_mode);
                        self.cfg.save();
                    }
                    if style::side_button(
                        ui,
                        Icon::Power,
                        if self.lights_enabled { "Lights off" } else { "Lights on" },
                    ) {
                        if self.lights_enabled {
                            self.lights_off();
                        } else {
                            self.lights_enabled = true;
                            self.apply_all();
                        }
                    }
                    if style::side_button(ui, Icon::Refresh, "Re-apply") {
                        self.apply_all();
                    }
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal.bg).inner_margin(egui::Margin {
                left: if compact { 18 } else { 28 },
                right: if compact { 18 } else { 28 },
                top: 18,
                bottom: 12,
            }))
            .show(ui, |ui| {
                style::workspace_background(ui);
                ui.horizontal(|ui| {
                    let mut profile = self.cfg.active_profile.clone();
                    ui.label(egui::RichText::new("Profile").small().color(pal.muted));
                    ui.allocate_ui(Vec2::new(180.0, 34.0), |ui| {
                        ui.set_width(180.0);
                        egui::ComboBox::from_id_salt("top-profile")
                            .truncate()
                            .selected_text(&profile)
                            .width(150.0)
                            .show_ui(ui, |ui| {
                                for name in self.cfg.profiles.keys() {
                                    ui.selectable_value(&mut profile, name.clone(), name);
                                }
                            });
                    })
                    .response
                    .on_hover_text(&self.cfg.active_profile);
                    if profile != self.cfg.active_profile {
                        self.cfg.active_profile = profile;
                        self.save_and_apply();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(if self.preview {
                                "Preview".to_string()
                            } else {
                                format!("{} devices", self.devices.len())
                            })
                            .small()
                            .color(pal.muted),
                        );
                    });
                });
                ui.add_space(16.0);
                if !self.notice.is_empty() {
                    ui.colored_label(pal.bad, &self.notice);
                }
                if !self.started {
                    ui.add_space(120.0);
                    ui.vertical_centered(|ui| {
                        ui.spinner();
                        ui.label(egui::RichText::new("Detecting hardware…").color(pal.muted));
                    });
                    return;
                }
                egui::ScrollArea::vertical()
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let w = ui.available_width().min(1400.0);
                        ui.set_max_width(w);
                        match self.tab {
                            Tab::Lighting => self.tab_lighting(ui),
                            Tab::Keyboard => self.tab_keyboard(ui),
                            Tab::Peripherals => self.tab_peripherals(ui),
                            Tab::Fans => {
                                style::page_header(ui, "Cooling", "");
                                let ch = self.fans.ui(ui, &mut self.cfg.fan_modes, &mut self.cfg.gpu_fan_modes);
                                if ch {
                                    self.cfg.save();
                                    self.fans.set_modes(&self.cfg.fan_modes, &self.cfg.gpu_fan_modes);
                                }
                            }
                            Tab::Settings => self.tab_settings(ui),
                        }
                    });
            });
        // Keep error badges and fan readings fresh while visible.
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(1000));
        #[cfg(feature = "shots")]
        if self.preview {
            crate::native_qa::tick(ui.ctx());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::ene::{tests::motherboard_with_bus, SharedBus};
    use std::time::{Duration, Instant};

    struct HeadlessUi {
        app: App,
        ctx: egui::Context,
        output: egui::FullOutput,
        frame: u64,
    }

    impl HeadlessUi {
        fn render(&mut self, events: Vec<egui::Event>) {
            self.frame += 1;
            self.output = self.ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 1800.0))),
                    time: Some(self.frame as f64 / 60.0),
                    events,
                    ..Default::default()
                },
                |ui| self.app.tab_lighting(ui),
            );
            self.output.textures_delta.clear();
        }

        fn text(&self, text: &str, index: usize) -> Pos2 {
            let positions: Vec<_> = self
                .output
                .shapes
                .iter()
                .filter_map(|shape| {
                    if let egui::epaint::Shape::Text(label) = &shape.shape {
                        (label.galley.job.text == text).then(|| label.pos + label.galley.rect.center().to_vec2())
                    } else {
                        None
                    }
                })
                .collect();
            *positions
                .get(index)
                .unwrap_or_else(|| panic!("missing UI text {text:?}, index {index}; found {positions:?}"))
        }

        fn swatch(&self, color: Rgb, index: usize) -> Pos2 {
            let positions: Vec<_> = self
                .output
                .shapes
                .iter()
                .filter_map(|shape| {
                    if let egui::epaint::Shape::Circle(circle) = &shape.shape {
                        (circle.radius == 9.0 && circle.fill == to_c32(color)).then_some(circle.center)
                    } else {
                        None
                    }
                })
                .collect();
            *positions
                .get(index)
                .unwrap_or_else(|| panic!("missing color swatch {color:?}, index {index}"))
        }

        fn click(&mut self, pos: Pos2) {
            self.render(vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
            self.render(vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }]);
            self.render(Vec::new());
        }
    }

    fn controller_colors(bus: &SharedBus) -> Vec<Rgb> {
        let mut bus = bus.lock();
        (0..5u16)
            .map(|index| {
                let mut read = |offset: u16| {
                    bus.write_word_data(0x4E, 0x00, (0x8100 + index * 3 + offset).swap_bytes())
                        .unwrap();
                    bus.read_byte_data(0x4E, 0x81).unwrap()
                };
                let r = read(0);
                let b = read(1);
                let g = read(2);
                Rgb::new(r, g, b)
            })
            .collect()
    }

    fn wait_for_colors(bus: &SharedBus, expected: &[Rgb]) {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let actual = controller_colors(bus);
            if actual == expected {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "controller colors differ: actual={actual:?}, expected={expected:?}"
            );
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn header_widgets_drive_driver_slots_and_save_settings_without_a_window() {
        let (board, bus) = motherboard_with_bus();
        let (engine, worker) = Engine::with_test_device(Box::new(board));
        let devices = engine.devices();
        let id = devices[0].id.clone();
        let ctx = egui::Context::default();
        style::apply(&ctx);
        let app = App {
            selected: id.clone(),
            lights_enabled: true,
            peripherals: peripherals::Panel::default(),
            preview: true,
            notice: String::new(),
            cfg: Config::default(),
            engine: Arc::new(Mutex::new(Some(engine))),
            devices,
            log: Vec::new(),
            started: true,
            tab: Tab::Lighting,
            brush: [255; 3],
            calib_code: 0x08,
            white_test: false,
            new_profile: String::new(),
            autostart: false,
            flags: Arc::new(TrayFlags::default()),
            allow_close: false,
            _tray: None,
            keys: falchion::layout(),
            fans: crate::fans::FanPanel::preview(),
        };
        let mut ui = HeadlessUi {
            app,
            ctx,
            output: Default::default(),
            frame: 0,
        };
        ui.app.apply_all();
        ui.render(Vec::new());
        ui.render(Vec::new());
        ui.click(ui.text("All devices", 0));
        assert!(ui.app.selected.is_empty());
        ui.click(ui.text("Motherboard", 1));
        assert_eq!(ui.app.selected, id);
        let global = Rgb::new(0, 120, 255);
        wait_for_colors(&bus, &[global; 5]);

        // Following headers must preserve the original controller-wide Off path.
        ui.app.cfg.profile_mut().global.effect = Effect::Off;
        ui.app.apply_all();
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let direct = {
                let mut bus = bus.lock();
                bus.write_word_data(0x4E, 0x00, 0x8020u16.swap_bytes()).unwrap();
                bus.read_byte_data(0x4E, 0x81).unwrap()
            };
            if direct == 0 {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "following headers bypassed the original hardware Off command"
            );
            std::thread::sleep(Duration::from_millis(2));
        }
        ui.app.cfg.profile_mut().global.effect = Effect::Static(global);
        ui.app.apply_all();
        wait_for_colors(&bus, &[global; 5]);

        // Edit the real TextEdit widget, then use the real toggle and color swatches.
        ui.click(ui.text("RGB Header 1", 0));
        ui.render(vec![egui::Event::Text("Case fans".into())]);
        assert_eq!(ui.app.settings(&id).rgb_headers[&1].name, "Case fans");
        ui.click(ui.text("Follow all", 1));
        assert!(!ui.app.settings(&id).rgb_headers[&1].synced);
        ui.click(ui.swatch(Rgb::new(255, 0, 0), 0));
        wait_for_colors(&bus, &[global, global, global, Rgb::new(255, 0, 0), global]);

        ui.click(ui.text("Follow all", 2));
        let blue = Rgb::new(0, 80, 255);
        ui.click(ui.swatch(blue, 1));
        wait_for_colors(&bus, &[global, global, global, Rgb::new(255, 0, 0), blue]);
        ui.click(ui.text("Off", 1));
        wait_for_colors(&bus, &[global, global, global, Rgb::new(255, 0, 0), Rgb::BLACK]);

        ui.click(ui.text("Spectrum", 0));
        let before = controller_colors(&bus)[3];
        std::thread::sleep(Duration::from_millis(150));
        let after = controller_colors(&bus);
        assert_ne!(before, after[3]);
        assert_eq!(&after[..3], &[global; 3]);
        assert_eq!(after[4], Rgb::BLACK);

        ui.click(ui.text("Follow all", 1));
        wait_for_colors(&bus, &[global, global, global, global, Rgb::BLACK]);
        let saved = Config::load();
        let headers = &saved.profile().devices[&id].rgb_headers;
        assert_eq!(headers[&1].name, "Case fans");
        assert!(headers[&1].synced);
        assert!(!headers[&2].synced);
        assert_eq!(headers[&2].lighting.effect, Effect::Off);
        ui.app.cfg.profile_mut().brightness = 0.5;
        ui.app.apply_all();
        wait_for_colors(
            &bus,
            &[
                global.scale(0.5),
                global.scale(0.5),
                global.scale(0.5),
                global.scale(0.5),
                Rgb::BLACK,
            ],
        );
        ui.app.settings_mut(&id).brightness = 0.5;
        ui.app.apply_all();
        wait_for_colors(
            &bus,
            &[
                global.scale(0.25),
                global.scale(0.25),
                global.scale(0.25),
                global.scale(0.25),
                Rgb::BLACK,
            ],
        );
        println!("Verified real UI widgets -> saved profile -> app command -> worker -> ENE driver registers; no native window or desktop input used");
        drop(ui);
        worker.join().unwrap();
    }

    #[test]
    fn every_page_fits_portrait_and_compact_window_widths() {
        let engine = Engine::preview();
        let devices = engine.devices();
        let mut app = App {
            selected: String::new(),
            lights_enabled: true,
            peripherals: peripherals::Panel::default(),
            preview: true,
            notice: String::new(),
            cfg: Config::default(),
            engine: Arc::new(Mutex::new(Some(engine))),
            devices,
            log: Vec::new(),
            started: true,
            tab: Tab::Lighting,
            brush: [255; 3],
            calib_code: 0x08,
            white_test: false,
            new_profile: String::new(),
            autostart: false,
            flags: Arc::new(TrayFlags::default()),
            allow_close: false,
            _tray: None,
            keys: falchion::layout(),
            fans: crate::fans::FanPanel::preview(),
        };
        for size in [
            Vec2::new(600.0, 426.0),
            Vec2::new(720.0, 560.0),
            Vec2::new(900.0, 1538.0),
            Vec2::new(1040.0, 720.0),
        ] {
            for (tab, device) in [(Tab::Lighting,""),(Tab::Keyboard,""),
                (Tab::Peripherals,"preview-0"),(Tab::Peripherals,"preview-1"),
                (Tab::Fans,""),(Tab::Settings,"")] {
                app.tab = tab;
                app.selected = device.into();
                app.peripherals = peripherals::Panel::default();
                let ctx = egui::Context::default();
                style::apply(&ctx);
                for _ in 0..2 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| app.draw_ui(ui),
                    );
                    output.textures_delta.clear();
                    for shape in &output.shapes {
                        if let egui::Shape::Text(t) = &shape.shape {
                            let bounds = t.galley.rect.translate(t.pos.to_vec2());
                            assert!(
                                bounds.right() <= size.x + 1.0,
                                "page overflow at {size:?}: {:?}, {bounds:?}",
                                t.galley.job.text
                            );
                        }
                    }
                }
            }
        }
    }
}
