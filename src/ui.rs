use crate::color::{Gain, Rgb};
use crate::config::{Config, DeviceSettings, Lighting};
use crate::devices::{falchion, DeviceKind, Effect};
use crate::engine::{BoardLighting, Cmd, DeviceInfo, Engine, HeaderLighting};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};
use crate::style::{self, Icon};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const TASK_NAME: &str = "RGBit";

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Lighting,
    Keyboard,
    Fans,
    Ir,
    Settings,
}

#[derive(Default)]
struct TrayFlags {
    show: AtomicBool,
    off: AtomicBool,
    quit: AtomicBool,
}

pub struct App {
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
    _tray: Option<tray_icon::TrayIcon>,
    keys: Vec<falchion::Key>,
    fans: crate::fans::FanPanel,
    ir: crate::ir_ui::IrPanel,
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

fn kind_icon(k: DeviceKind) -> Icon {
    match k {
        DeviceKind::Keyboard => Icon::Keyboard,
        DeviceKind::Mouse => Icon::Mouse,
        DeviceKind::Motherboard => Icon::Board,
        DeviceKind::Ram => Icon::Ram,
        DeviceKind::Gpu => Icon::Gpu,
    }
}

/// Row of preset colour dots; returns the clicked one.
fn swatch_row(ui: &mut egui::Ui, current: Rgb) -> Option<Rgb> {
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for c in SWATCHES {
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
            let sel = c == current;
            let p = ui.painter();
            if sel {
                p.circle_stroke(rect.center(), 12.0, Stroke::new(2.0, Color32::WHITE));
            } else if resp.hovered() {
                p.circle_stroke(rect.center(), 12.0, Stroke::new(1.5, Color32::from_gray(120)));
            }
            p.circle_filled(rect.center(), 9.0, to_c32(c));
            if resp.clicked() {
                picked = Some(c);
            }
            resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
    });
    picked
}

fn tray_icon_image() -> tray_icon::Icon {
    let n = 32u32;
    let mut px = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let dx = x as f32 - 15.5;
            let dy = y as f32 - 15.5;
            let r = (dx * dx + dy * dy).sqrt();
            if (9.0..15.5).contains(&r) {
                let c = Rgb::from_hue(dy.atan2(dx).to_degrees());
                px.extend_from_slice(&[c.r, c.g, c.b, 255]);
            } else {
                px.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    tray_icon::Icon::from_rgba(px, n, n).expect("icon")
}

fn task_exists() -> bool {
    std::process::Command::new("schtasks")
        .args(["/Query", "/TN", TASK_NAME])
        .creation_flags_hidden()
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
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
        style::apply(&ctx);
        let flags = Arc::new(TrayFlags::default());

        // Tray icon + menu. Handlers run on other threads: set a flag and wake the app.
        let menu = tray_icon::menu::Menu::new();
        let show = tray_icon::menu::MenuItem::new("Show", true, None);
        let off = tray_icon::menu::MenuItem::new("Lights off", true, None);
        let quit = tray_icon::menu::MenuItem::new("Quit", true, None);
        let _ = menu.append_items(&[&show, &off, &tray_icon::menu::PredefinedMenuItem::separator(), &quit]);
        let (show_id, off_id, quit_id) = (show.id().clone(), off.id().clone(), quit.id().clone());
        {
            let flags = flags.clone();
            let ctx = ctx.clone();
            tray_icon::menu::MenuEvent::set_event_handler(Some(move |e: tray_icon::menu::MenuEvent| {
                if e.id == show_id {
                    flags.show.store(true, Ordering::SeqCst);
                } else if e.id == off_id {
                    flags.off.store(true, Ordering::SeqCst);
                } else if e.id == quit_id {
                    flags.quit.store(true, Ordering::SeqCst);
                }
                ctx.request_repaint();
            }));
        }
        {
            let flags = flags.clone();
            let ctx = ctx.clone();
            tray_icon::TrayIconEvent::set_event_handler(Some(move |e: tray_icon::TrayIconEvent| {
                if let tray_icon::TrayIconEvent::DoubleClick { .. } = e {
                    flags.show.store(true, Ordering::SeqCst);
                    ctx.request_repaint();
                }
            }));
        }
        let tray = tray_icon::TrayIconBuilder::new()
            .with_tooltip("RGBit")
            .with_icon(tray_icon_image())
            .with_menu(Box::new(menu))
            .build()
            .ok();

        // Detect devices off the UI thread (SMBus probing takes a few seconds).
        let args: Vec<String> = std::env::args().collect();
        let preview = args.iter().any(|a| a == "--preview");
        let tab = match args.iter().find_map(|a| a.strip_prefix("--tab=")) {
            Some("keyboard") => Tab::Keyboard,
            Some("fans") => Tab::Fans,
            Some("ir") => Tab::Ir,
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

        Self {
            cfg: Config::load(),
            engine,
            devices: Vec::new(),
            log: Vec::new(),
            started: false,
            tab,
            brush: [255, 255, 255],
            calib_code: 0x08,
            white_test: false,
            new_profile: String::new(),
            autostart: task_exists(),
            flags,
            allow_close: false,
            _tray: tray,
            keys: falchion::layout(),
            fans: if preview { crate::fans::FanPanel::preview() } else { crate::fans::FanPanel::default() },
            ir: crate::ir_ui::IrPanel::default(),
        }
    }

    fn settings(&self, id: &str) -> DeviceSettings {
        self.cfg
            .profile()
            .devices
            .get(id)
            .cloned()
            .unwrap_or(DeviceSettings { synced: true, ..Default::default() })
    }

    fn settings_mut(&mut self, id: &str) -> &mut DeviceSettings {
        self.cfg
            .profile_mut()
            .devices
            .entry(id.to_string())
            .or_insert(DeviceSettings { synced: true, ..Default::default() })
    }

    /// Correction actually sent to the keyboard: per-key gain x keyboard brightness.
    fn keyboard_gains(&self) -> std::collections::BTreeMap<u8, Gain> {
        let b = self.cfg.keyboard_brightness.clamp(0.0, 1.0);
        self.keys
            .iter()
            .map(|k| {
                let g = self.cfg.keyboard_gains.get(&k.code).copied().unwrap_or_default();
                (k.code, Gain { r: g.r * b, g: g.g * b, b: g.b * b })
            })
            .collect()
    }

    /// Push the current settings to every device. Devices following "All devices"
    /// with an animated effect are driven frame-by-frame by the app so they stay in sync.
    fn apply_all(&self) {
        let guard = self.engine.lock().unwrap();
        let Some(engine) = guard.as_ref() else { return };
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
            if !info.rgb_headers.is_empty() {
                s.init_rgb_headers(&info.rgb_headers);
                let lighting = if s.synced { &global } else { &s.lighting };
                let independent = (!s.synced && s.leds.is_some()) || info.rgb_headers.iter().any(|header| {
                    let settings = &s.rgb_headers[&header.number];
                    let header_lighting = if settings.synced { &global } else { &settings.lighting };
                    header_lighting.effect != lighting.effect || header_lighting.speed != lighting.speed
                });
                if independent {
                    let headers = info.rgb_headers.iter().map(|header| {
                        let settings = &s.rgb_headers[&header.number];
                        let lighting = if settings.synced { &global } else { &settings.lighting };
                        HeaderLighting { led_index: header.led_index, effect: lighting.effect, speed: lighting.speed }
                    }).collect();
                    engine.send(&info.id, Cmd::Board(BoardLighting {
                        effect: lighting.effect,
                        speed: lighting.speed,
                        leds: if s.synced { None } else { s.leds.clone() },
                        headers,
                    }));
                    continue;
                }
            }
            if !s.synced {
                let cmd = match &s.leds {
                    Some(l) => Cmd::Leds(l.clone()),
                    None => Cmd::Effect(s.lighting.effect, s.lighting.speed),
                };
                engine.send(&info.id, cmd);
            } else if crate::engine::is_animated(global.effect) {
                animated_ids.push(info.id.clone());
            } else {
                engine.send(&info.id, Cmd::Effect(global.effect, global.speed));
            }
        }
        engine.set_animation((!animated_ids.is_empty()).then(|| crate::engine::Animation {
            effect: global.effect,
            speed: global.speed,
            device_ids: animated_ids,
        }));
    }

    fn apply_device(&self, _info: &DeviceInfo) {
        self.apply_all();
    }

    fn lights_off(&self) {
        if let Some(name) = &self.cfg.ir_off_button {
            crate::ir_ui::IrPanel::press(&self.cfg, name);
        }
        if let Some(engine) = self.engine.lock().unwrap().as_ref() {
            engine.set_animation(None);
            for d in &self.devices {
                engine.send(&d.id, Cmd::Effect(Effect::Off, 0));
            }
        }
    }

    fn save_and_apply(&mut self) {
        self.cfg.save();
        self.apply_all();
    }

    // ---------- widgets ----------

    fn effect_editor(ui: &mut egui::Ui, l: &mut Lighting) -> bool {
        let mut changed = false;
        let names = ["Off", "Static", "Breathing", "Spectrum", "Rainbow wave"];
        let cur = match l.effect {
            Effect::Off => 0,
            Effect::Static(_) => 1,
            Effect::Breathing(_) => 2,
            Effect::Spectrum => 3,
            Effect::Wave => 4,
        };
        let color = match l.effect {
            Effect::Static(c) | Effect::Breathing(c) => c,
            _ => Rgb::new(0, 120, 255),
        };
        // Segmented control.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (i, n) in names.iter().enumerate() {
                let sel = i == cur;
                let text = egui::RichText::new(*n).color(if sel { Color32::WHITE } else { style::MUTED });
                let b = egui::Button::new(text)
                    .fill(if sel { style::ACCENT } else { style::CARD_HI })
                    .min_size(Vec2::new(0.0, 32.0));
                if ui.add(b).clicked() && !sel {
                    l.effect = match i {
                        0 => Effect::Off,
                        1 => Effect::Static(color),
                        2 => Effect::Breathing(color),
                        3 => Effect::Spectrum,
                        _ => Effect::Wave,
                    };
                    changed = true;
                }
            }
        });
        if let Effect::Static(c) | Effect::Breathing(c) = &mut l.effect {
            ui.add_space(2.0);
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
        if matches!(l.effect, Effect::Breathing(_) | Effect::Spectrum | Effect::Wave) {
            style::row(ui, "Speed", |ui| {
                ui.label(egui::RichText::new("Slow").small().color(style::MUTED));
                changed |= ui.add(egui::Slider::new(&mut l.speed, 0..=4).show_value(false)).changed();
                ui.label(egui::RichText::new("Fast").small().color(style::MUTED));
            });
        }
        changed
    }

    /// Keyboard drawn as keycaps on a dark plate. Returns the clicked/dragged key.
    fn keyboard_view(&mut self, ui: &mut egui::Ui, colors: &[Rgb], paint: bool) -> Option<usize> {
        let width = ui.available_width().min(820.0);
        let pad = 12.0;
        let unit = (width - pad * 2.0) / 16.0;
        let (plate, resp) = ui.allocate_exact_size(Vec2::new(width, unit * 5.0 + pad * 2.0), Sense::click_and_drag());
        let p = ui.painter_at(plate.expand(4.0));
        p.rect_filled(plate, CornerRadius::same(14), Color32::from_rgb(10, 10, 22));
        p.rect_stroke(plate, CornerRadius::same(12), Stroke::new(1.0, style::CARD_BORDER), egui::StrokeKind::Inside);
        let origin = plate.min + Vec2::splat(pad);
        let pointer = resp.interact_pointer_pos();
        let hover = resp.hover_pos();
        let mut hit = None;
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
            p.rect_filled(r.translate(Vec2::new(0.0, 2.0)), CornerRadius::same(6), Color32::from_black_alpha(160));
            p.rect_filled(r, CornerRadius::same(6), Color32::from_rgb(34, 32, 56));
            let face = r.shrink2(Vec2::new(2.5, 2.0)).translate(Vec2::new(0.0, -1.0));
            let face_col = if lit {
                style::lerp_color(Color32::from_rgb(34, 32, 56), to_c32(c), 0.85)
            } else {
                Color32::from_rgb(46, 44, 72)
            };
            p.rect_filled(face, CornerRadius::same(5), face_col);
            let hovered = hover.is_some_and(|h| r.contains(h));
            let selected = !paint || k.code == self.calib_code;
            if k.code == self.calib_code && self.tab == Tab::Keyboard {
                p.rect_stroke(r.expand(1.0), CornerRadius::same(7), Stroke::new(2.0, Color32::WHITE), egui::StrokeKind::Outside);
            } else if hovered {
                p.rect_stroke(r, CornerRadius::same(6), Stroke::new(1.5, Color32::from_white_alpha(140)), egui::StrokeKind::Outside);
            }
            let _ = selected;
            let lum = 0.3 * c.r as f32 + 0.59 * c.g as f32 + 0.11 * c.b as f32;
            let text = if lit && lum > 150.0 { Color32::from_rgb(20, 20, 26) } else { Color32::from_rgb(235, 235, 245) };
            p.text(face.center(), egui::Align2::CENTER_CENTER, k.label, egui::FontId::proportional(11.5), text);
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

    fn tab_lighting(&mut self, ui: &mut egui::Ui) {
        style::page_header(ui, "Lighting", "One effect for everything, or give a device its own.");
        let mut g = self.cfg.profile().global.clone();
        let changed = style::card(ui, Some("All devices"), |ui| Self::effect_editor(ui, &mut g));
        if changed {
            self.cfg.profile_mut().global = g;
            self.save_and_apply();
        }

        for info in self.devices.clone() {
            let mut s = self.settings(&info.id);
            s.init_rgb_headers(&info.rgb_headers);
            let err = info.last_error.lock().unwrap().clone();
            let shown = if s.synced { self.cfg.profile().global.effect } else { s.lighting.effect };
            let mut changed = false;
            style::card(ui, None, |ui| {
                ui.horizontal(|ui| {
                    // Icon tile.
                    let (tile, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                    ui.painter().rect_filled(tile, CornerRadius::same(12), style::ACCENT.gamma_multiply(0.18));
                    style::icon(ui.painter(), tile.shrink(9.0), kind_icon(info.kind), style::SOFT);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(egui::RichText::new(&info.name).font(style::heading_font(15.5)).color(Color32::WHITE));
                        ui.horizontal(|ui| {
                            let (d, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                            ui.painter().circle_filled(d.center(), 4.0, if err.is_none() { style::OK } else { style::BAD });
                            let state = if err.is_some() {
                                "Error".to_string()
                            } else if !info.rgb_headers.is_empty() {
                                format!("{} onboard LEDs · {} RGB headers", info.led_count.saturating_sub(info.rgb_headers.len()), info.rgb_headers.len())
                            } else {
                                format!("{} LEDs", info.led_count)
                            };
                            ui.label(egui::RichText::new(state).small().color(style::MUTED));
                        });
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if style::toggle(ui, &mut s.synced, "Follow all").changed() {
                            if s.synced {
                                s.leds = None;
                            }
                            changed = true;
                        }
                        ui.add_space(12.0);
                        let (r, _) = ui.allocate_exact_size(Vec2::new(54.0, 18.0), Sense::hover());
                        match shown {
                            Effect::Static(c) | Effect::Breathing(c) => {
                                ui.painter().rect_filled(r, CornerRadius::same(9), to_c32(c));
                            }
                            Effect::Off => {
                                ui.painter().rect_stroke(r, CornerRadius::same(9), Stroke::new(1.0, style::MUTED), egui::StrokeKind::Inside);
                            }
                            _ => {
                                let p = ui.painter_at(r);
                                style::rainbow_bar(&p, r);
                            }
                        }
                    });
                });
                if let Some(e) = &err {
                    ui.label(egui::RichText::new(e).small().color(style::BAD));
                }
                if !s.synced && s.leds.is_none() {
                    ui.add_space(4.0);
                    changed |= Self::effect_editor(ui, &mut s.lighting);
                } else if !s.synced {
                    style::hint(ui, "Showing per-key colours from the Keyboard page.");
                }
            });
            for header in &info.rgb_headers {
                let settings = s.rgb_headers.get_mut(&header.number).unwrap();
                let label = format!("RGB Header {}", header.number);
                ui.push_id((&info.id, header.number), |ui| {
                    style::card(ui, None, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                changed |= ui.add(
                                    egui::TextEdit::singleline(&mut settings.name)
                                        .hint_text(&label)
                                        .font(style::heading_font(15.5))
                                        .desired_width(240.0)
                                        .char_limit(80)
                                ).on_hover_text("Name the lights connected to this header").changed();
                                ui.label(egui::RichText::new(format!("{label} · 12V RGB output")).small().color(style::MUTED));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                changed |= style::toggle(ui, &mut settings.synced, "Follow all").changed();
                            });
                        });
                        style::hint(ui, "Connected devices cannot be detected. All lights on this header share one color.");
                        if !settings.synced {
                            ui.add_space(4.0);
                            changed |= Self::effect_editor(ui, &mut settings.lighting);
                        }
                    });
                });
            }
            if changed {
                *self.settings_mut(&info.id) = s;
                self.cfg.save();
                self.apply_device(&info);
            }
        }
    }

    fn tab_keyboard(&mut self, ui: &mut egui::Ui) {
        style::page_header(ui, "Keyboard", "ROG Falchion Ace: paint keys and fix keys whose colours look off.");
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
                let fx = if s.synced { self.cfg.profile().global.effect } else { s.lighting.effect };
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
                        s.leds = Some(vec![Rgb::new(self.brush[0], self.brush[1], self.brush[2]); kb.led_count]);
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
            style::hint(
                ui,
                if per_key {
                    "Click or drag across keys to paint them with the brush."
                } else {
                    "Click a key to select it for colour correction below."
                },
            );
        });
        if changed {
            *self.settings_mut(&kb.id) = s;
            self.cfg.save();
            self.apply_device(&kb);
        }

        let mut apply = false;
        style::card(ui, Some("Colour correction"), |ui| {
            style::hint(ui, "For keys whose LEDs look off, e.g. white looking yellow. Turn on the white test, pick a key, then lower red/green until it matches its neighbours.");
            ui.add_space(4.0);
            style::row(ui, "White test", |ui| {
                if style::toggle(ui, &mut self.white_test, "Show all keys white").changed() {
                    apply = true;
                }
            });
            style::row(ui, "Key", |ui| {
                let label = self.keys.iter().find(|k| k.code == self.calib_code).map(|k| k.label).unwrap_or("?");
                egui::ComboBox::from_id_salt("calib-key").selected_text(label).show_ui(ui, |ui| {
                    for k in &self.keys {
                        let mark = if self.cfg.keyboard_gains.contains_key(&k.code) { "  (corrected)" } else { "" };
                        ui.selectable_value(&mut self.calib_code, k.code, format!("{}{}", k.label, mark));
                    }
                });
            });
            let mut gain = self.cfg.keyboard_gains.get(&self.calib_code).copied().unwrap_or_default();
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
            style::hint(ui, "If corrected keys end up dimmer than the rest, lower the keyboard brightness until they match.");
        });
        if apply {
            self.apply_device(&kb);
        }
    }

    fn tab_settings(&mut self, ui: &mut egui::Ui) {
        style::page_header(ui, "Settings", "Profiles, startup and diagnostics.");
        style::card(ui, Some("Profiles"), |ui| {
            style::row(ui, "Active profile", |ui| {
                let names: Vec<String> = self.cfg.profiles.keys().cloned().collect();
                let mut active = self.cfg.active_profile.clone();
                egui::ComboBox::from_id_salt("profile").selected_text(&active).show_ui(ui, |ui| {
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
                ui.add(egui::TextEdit::singleline(&mut self.new_profile).hint_text("Name").desired_width(180.0));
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

        style::card(ui, Some("Startup"), |ui| {
            let mut auto = self.autostart;
            if style::toggle(ui, &mut auto, "Start with Windows (as administrator, no prompt)").changed() {
                let exe = std::env::current_exe().unwrap_or_default();
                let _ = if auto {
                    std::process::Command::new("schtasks")
                        .args(["/Create", "/TN", TASK_NAME, "/SC", "ONLOGON", "/RL", "HIGHEST", "/F", "/TR"])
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
            if style::toggle(ui, &mut self.cfg.start_minimized, "Start hidden in the tray").changed() {
                self.cfg.save();
            }
        });

        style::card(ui, Some("Detection log"), |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgb(13, 13, 18))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for l in &self.log {
                        ui.label(egui::RichText::new(l).monospace().color(style::MUTED));
                    }
                });
        });
        style::hint(ui, "Device protocols ported from OpenRGB (GPL-2.0-or-later). Uses the PawnIO driver for motherboard, RAM and fan access.");
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.started {
            let ready = self.engine.lock().unwrap().as_ref().map(|e| (e.devices(), e.log.clone()));
            if let Some((devices, log)) = ready {
                self.devices = devices;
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
            self.fans.shutdown();
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        // Closing the window hides it to the tray instead of quitting.
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        // Fan thread runs all the time so manual fan speeds and the overheat
        // failsafe keep working while the window is hidden.
        self.fans.start(ctx, &self.cfg.fan_modes);
        self.fans.poll();
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.fans.shutdown();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // The white test is only for calibrating; never leave the keyboard stuck on it.
        if self.white_test && self.tab != Tab::Keyboard {
            self.white_test = false;
            self.apply_all();
        }
        egui::Panel::left("nav")
            .resizable(false)
            .exact_size(212.0)
            .frame(egui::Frame::new().fill(style::SIDEBAR).inner_margin(egui::Margin::symmetric(14, 18)))
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                    // Logo: rainbow ring.
                    for i in 0..60 {
                        let a0 = i as f32 / 60.0 * std::f32::consts::TAU;
                        let a1 = (i + 1) as f32 / 60.0 * std::f32::consts::TAU;
                        ui.painter().line_segment(
                            [r.center() + Vec2::angled(a0) * 11.0, r.center() + Vec2::angled(a1) * 11.0],
                            Stroke::new(4.0, to_c32(Rgb::from_hue(i as f32 * 6.0))),
                        );
                    }
                    ui.label(egui::RichText::new("RGBit").font(style::heading_font(22.0)).color(Color32::WHITE));
                });
                ui.add_space(22.0);
                ui.spacing_mut().item_spacing.y = 4.0;
                for (tab, ic, name) in [
                    (Tab::Lighting, Icon::Light, "Lighting"),
                    (Tab::Keyboard, Icon::Keyboard, "Keyboard"),
                    (Tab::Fans, Icon::Fan, "Fans"),
                    (Tab::Ir, Icon::Remote, "IR remote"),
                    (Tab::Settings, Icon::Gear, "Settings"),
                ] {
                    if style::nav_item(ui, ic, name, self.tab == tab) {
                        self.tab = tab;
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    let errors = self.devices.iter().filter(|d| d.last_error.lock().unwrap().is_some()).count();
                    let (dot, status) = if !self.started {
                        (style::MUTED, "Scanning…".to_string())
                    } else if errors > 0 {
                        (style::BAD, format!("{errors} device(s) with errors"))
                    } else {
                        (style::OK, format!("{} devices connected", self.devices.len()))
                    };
                    ui.horizontal(|ui| {
                        let (d, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                        ui.painter().circle_filled(d.center(), 4.0, dot);
                        ui.label(egui::RichText::new(status).small().color(style::MUTED));
                    });
                    if style::side_button(ui, Icon::Power, "Lights off") {
                        self.lights_off();
                    }
                    if style::side_button(ui, Icon::Refresh, "Re-apply") {
                        self.apply_all();
                    }
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(style::BG).inner_margin(egui::Margin { left: 28, right: 28, top: 24, bottom: 12 }))
            .show_inside(ui, |ui| {
                style::ambient(ui.painter(), ui.max_rect());
                if !self.started {
                    ui.add_space(120.0);
                    ui.vertical_centered(|ui| {
                        ui.spinner();
                        ui.label(egui::RichText::new("Looking for devices…").color(style::MUTED));
                    });
                    return;
                }
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    // Cap line length on wide windows (never widen past the window).
                    let w = ui.available_width().min(900.0);
                    ui.set_max_width(w);
                    match self.tab {
                        Tab::Lighting => self.tab_lighting(ui),
                        Tab::Keyboard => self.tab_keyboard(ui),
                        Tab::Fans => {
                            style::page_header(ui, "Fans", "Temperatures and fan speeds from the motherboard.");
                            let ch = self.fans.ui(ui, &mut self.cfg.fan_modes);
                            if ch {
                                self.cfg.save();
                                self.fans.set_modes(&self.cfg.fan_modes);
                            }
                        }
                        Tab::Ir => {
                            style::page_header(ui, "IR remote", "Record a remote's buttons and replay them through an IR LED on the sound card.");
                            let ch = style::card(ui, None, |ui| self.ir.ui(ui, &mut self.cfg));
                            if ch {
                                self.cfg.save();
                            }
                        }
                        Tab::Settings => self.tab_settings(ui),
                    }
                });
            });
        // Keep error badges and fan readings fresh while visible.
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(1000));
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
            self.output = self.ctx.run_ui(egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 1800.0))),
                time: Some(self.frame as f64 / 60.0),
                events,
                ..Default::default()
            }, |ui| self.app.tab_lighting(ui));
            self.output.textures_delta.clear();
        }

        fn text(&self, text: &str, index: usize) -> Pos2 {
            let positions: Vec<_> = self.output.shapes.iter().filter_map(|shape| {
                if let egui::epaint::Shape::Text(label) = &shape.shape {
                    (label.galley.job.text == text).then(|| label.pos + label.galley.rect.center().to_vec2())
                } else { None }
            }).collect();
            *positions.get(index).unwrap_or_else(|| panic!("missing UI text {text:?}, index {index}; found {positions:?}"))
        }

        fn swatch(&self, color: Rgb, index: usize) -> Pos2 {
            let positions: Vec<_> = self.output.shapes.iter().filter_map(|shape| {
                if let egui::epaint::Shape::Circle(circle) = &shape.shape {
                    (circle.radius == 9.0 && circle.fill == to_c32(color)).then_some(circle.center)
                } else { None }
            }).collect();
            *positions.get(index).unwrap_or_else(|| panic!("missing color swatch {color:?}, index {index}"))
        }

        fn click(&mut self, pos: Pos2) {
            self.render(vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE,
            }]);
            self.render(vec![egui::Event::PointerButton {
                pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE,
            }]);
            self.render(Vec::new());
        }
    }

    fn controller_colors(bus: &SharedBus) -> Vec<Rgb> {
        let mut bus = bus.lock();
        (0..5u16).map(|index| {
            let mut read = |offset: u16| {
                bus.write_word_data(0x4E, 0x00, (0x8100 + index * 3 + offset).swap_bytes()).unwrap();
                bus.read_byte_data(0x4E, 0x81).unwrap()
            };
            let r = read(0);
            let b = read(1);
            let g = read(2);
            Rgb::new(r, g, b)
        }).collect()
    }

    fn wait_for_colors(bus: &SharedBus, expected: &[Rgb]) {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let actual = controller_colors(bus);
            if actual == expected { return }
            assert!(Instant::now() < deadline, "controller colors differ: actual={actual:?}, expected={expected:?}");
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
            cfg: Config::default(), engine: Arc::new(Mutex::new(Some(engine))), devices,
            log: Vec::new(), started: true, tab: Tab::Lighting, brush: [255; 3], calib_code: 0x08,
            white_test: false, new_profile: String::new(), autostart: false,
            flags: Arc::new(TrayFlags::default()), allow_close: false, _tray: None,
            keys: falchion::layout(), fans: crate::fans::FanPanel::preview(),
            ir: crate::ir_ui::IrPanel::default(),
        };
        let mut ui = HeadlessUi { app, ctx, output: Default::default(), frame: 0 };
        ui.app.apply_all();
        ui.render(Vec::new());
        ui.render(Vec::new());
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
            if direct == 0 { break }
            assert!(Instant::now() < deadline, "following headers bypassed the original hardware Off command");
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
        ui.click(ui.swatch(Rgb::new(255, 0, 0), 1));
        wait_for_colors(&bus, &[global, global, global, Rgb::new(255, 0, 0), global]);

        ui.click(ui.text("Follow all", 2));
        let blue = Rgb::new(0, 80, 255);
        ui.click(ui.swatch(blue, 2));
        wait_for_colors(&bus, &[global, global, global, Rgb::new(255, 0, 0), blue]);
        ui.click(ui.text("Off", 2));
        wait_for_colors(&bus, &[global, global, global, Rgb::new(255, 0, 0), Rgb::BLACK]);

        ui.click(ui.text("Spectrum", 1));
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
        println!("Verified real UI widgets -> saved profile -> app command -> worker -> ENE driver registers; no native window or desktop input used");
        drop(ui);
        worker.join().unwrap();
    }
}
