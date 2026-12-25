//! The lighting workspace: hardware stage preview, device selector, shared/per-device inspector,
//! and unified Live Lighting (Audio / Ambient / CPU Temp) across all synced devices.
use super::*;
use egui::{Align2, FontId, RichText};

impl App {
    pub(super) fn tab_lighting(&mut self, ui: &mut egui::Ui) {
        let pal = style::palette();
        ui.horizontal_wrapped(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Lighting").font(style::heading_font(24.0)).color(pal.text));
                ui.label(RichText::new("Aura sync and device output").size(13.0).color(pal.muted));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button(if self.lights_enabled { "Lights off" } else { "Lights on" })
                    .clicked()
                {
                    if self.lights_enabled {
                        self.lights_off();
                    } else {
                        self.lights_enabled = true;
                        self.apply_all();
                    }
                }
                let mut brightness = self.cfg.profile().brightness * 100.0;
                ui.spacing_mut().slider_width = 110.0;
                if ui
                    .add(egui::Slider::new(&mut brightness, 0.0..=200.0).suffix("%"))
                    .on_hover_text("100% preserves normal output; 100-200% boosts colour headroom.")
                    .changed()
                {
                    self.cfg.profile_mut().brightness = brightness / 100.0;
                    self.save_and_apply();
                }
                ui.label(RichText::new("Brightness").color(pal.muted));
            });
        });
        ui.add_space(16.0);
        let light_devices: Vec<_> = self.devices.iter().filter(|d| d.led_count > 0).cloned().collect();
        if light_devices.is_empty() {
            style::card(ui, Some("No lighting devices found"), |ui| {
                ui.label("Check connections and run RGBit as administrator for motherboard and memory access.");
                if ui.button("View diagnostics").clicked() {
                    self.tab = Tab::Settings;
                }
            });
            return;
        }
        let wide = ui.available_width() >= 690.0;
        if wide {
            let left = (ui.available_width() - 332.0).max(320.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(Vec2::new(left, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    self.setup_preview(ui);
                    ui.add_space(16.0);
                    self.device_picker(ui);
                });
                ui.add_space(14.0);
                ui.allocate_ui_with_layout(Vec2::new(310.0, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    self.inspector(ui)
                });
            });
        } else {
            self.device_picker(ui);
            ui.add_space(14.0);
            self.inspector(ui);
            egui::CollapsingHeader::new("Hardware preview").show(ui, |ui| self.setup_preview(ui));
        }
    }

    fn device_picker(&mut self, ui: &mut egui::Ui) {
        let pal = style::palette();
        let light_devices: Vec<_> = self.devices.iter().filter(|d| d.led_count > 0).cloned().collect();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Devices").font(style::heading_font(15.0)).color(pal.text));
            let following = light_devices.iter().filter(|d| self.settings(&d.id).synced).count();
            ui.label(
                RichText::new(format!("{following}/{} synced", light_devices.len()))
                    .small()
                    .color(pal.muted),
            );
        });
        ui.add_space(8.0);
        let mut entries = vec![(
            String::new(),
            "All devices",
            format!("{} active", light_devices.len()),
            style::Icon::Light,
            false,
        )];
        let mut memory = false;
        for d in light_devices.clone() {
            let mut error = d.last_error.lock().unwrap().is_some();
            let setting = self.settings(&d.id);
            let (id, label, icon) = match d.kind {
                DeviceKind::Keyboard => (d.id, "Keyboard", style::Icon::Keyboard),
                DeviceKind::Mouse => (d.id, "Mouse", style::Icon::Mouse),
                DeviceKind::Headset => continue,
                DeviceKind::Motherboard => (d.id, "Motherboard", style::Icon::Board),
                DeviceKind::Gpu => (d.id, "Graphics card", style::Icon::Gpu),
                DeviceKind::LightStrip | DeviceKind::Fan | DeviceKind::Controller | DeviceKind::Accessory => {
                    (d.id, d.kind.label(), style::Icon::Strip)
                }
                DeviceKind::Ram if !memory => {
                    memory = true;
                    ("memory".into(), "Memory", style::Icon::Ram)
                }
                DeviceKind::Ram => continue,
            };
            let mixed = if id == "memory" {
                let members: Vec<_> = light_devices.iter().filter(|d| d.kind == DeviceKind::Ram).collect();
                error |= members.iter().any(|d| d.last_error.lock().unwrap().is_some());
                members.iter().any(|d| self.settings(&d.id).synced != setting.synced)
            } else {
                setting.rgb_headers.values().any(|h| !h.synced)
            };
            let note = if error {
                "Error"
            } else if mixed {
                "Mixed"
            } else if setting.synced {
                "Synced"
            } else {
                "Custom"
            };
            entries.push((id, label, note.into(), icon, error));
        }
        let columns = if ui.available_width() >= 530.0 { 3 } else { 2 };
        let width = ((ui.available_width() - 8.0 * (columns - 1) as f32) / columns as f32).max(110.0);
        for row in entries.chunks(columns) {
            ui.horizontal(|ui| {
                for (id, label, note, icon, error) in row {
                    let selected = self.selected == *id;
                    let response = ui.add_sized(
                        Vec2::new(width, 54.0),
                        egui::Button::new("")
                            .fill(if selected { pal.accent_hi } else { pal.card })
                            .stroke(Stroke::new(
                                1.0,
                                if selected { pal.accent } else { pal.border },
                            ))
                            .corner_radius(CornerRadius::same(9)),
                    );
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, *label));
                    let rect = response.rect;
                    let p = ui.painter();
                    let icon_bg = Rect::from_center_size(rect.left_center() + Vec2::new(24.0, 0.0), Vec2::splat(32.0));
                    p.rect_filled(
                        icon_bg,
                        CornerRadius::same(7),
                        if selected { pal.accent.gamma_multiply(0.18) } else { pal.card_hi },
                    );
                    style::icon(
                        ui,
                        icon_bg.shrink(6.0),
                        *icon,
                        if selected { pal.accent } else { pal.icon },
                    );
                    p.text(
                        rect.min + Vec2::new(48.0, 10.0),
                        Align2::LEFT_TOP,
                        label,
                        style::heading_font(13.0),
                        pal.text,
                    );
                    p.text(
                        rect.min + Vec2::new(48.0, 30.0),
                        Align2::LEFT_TOP,
                        note,
                        FontId::proportional(11.0),
                        if *error { pal.warn } else { pal.muted },
                    );
                    if response.clicked() {
                        self.selected = id.clone();
                    }
                    response.on_hover_cursor(egui::CursorIcon::PointingHand);
                }
            });
        }
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        let pal = style::palette();
        if self.selected.is_empty() {
            let mut global = self.cfg.profile().global.clone();
            style::card(ui, Some("Shared lighting"), |ui| {
                if Self::effect_editor(ui, &mut global) {
                    self.cfg.profile_mut().global = global;
                    self.save_and_apply();
                }
            });
            self.live_lighting_card(ui, String::new());
        } else {
            if ui.button("All devices").clicked() {
                self.selected.clear();
            }
            ui.add_space(10.0);
            let ids: Vec<_> = self
                .devices
                .iter()
                .filter(|d| d.id == self.selected || (self.selected == "memory" && d.kind == DeviceKind::Ram))
                .map(|d| d.id.clone())
                .collect();
            if let Some(id) = ids.first() {
                let mut trim = self.settings(id).brightness * 100.0;
                ui.label(RichText::new("Output trim").color(pal.muted));
                if ui.add(egui::Slider::new(&mut trim, 0.0..=100.0).suffix("%")).changed() {
                    for id in &ids {
                        self.settings_mut(id).brightness = trim / 100.0;
                    }
                    self.save_and_apply();
                }
            }
            ui.add_space(8.0);
            self.device_details(ui);
        }
    }

    fn live_lighting_card(&mut self, ui: &mut egui::Ui, target_device: String) {
        use crate::live_lighting::{LiveInput, Mode};
        let pal = style::palette();
        style::card(ui, Some("Live sync"), |ui| {
            ui.horizontal_wrapped(|ui| {
                for (m, label) in [
                    (Mode::AudioPulse, "Audio pulse"),
                    (Mode::AudioColor, "Audio band"),
                    (Mode::Screen, "Ambient"),
                    (Mode::Temperature, "CPU temp"),
                ] {
                    if style::pill(ui, label, self.peripherals.live_mode == m) {
                        self.peripherals.live_mode = m;
                    }
                }
            });
            if self.peripherals.live_mode == Mode::Temperature {
                ui.add_space(6.0);
                ui.add(egui::Slider::new(&mut self.peripherals.temperature_low, 20.0..=80.0).text("Cool °C"));
                ui.add(egui::Slider::new(&mut self.peripherals.temperature_high, 40.0..=100.0).text("Hot °C"));
            }
            ui.add_space(8.0);
            let active = self.peripherals.live.is_some();
            ui.horizontal(|ui| {
                if !active {
                    if ui
                        .add_enabled(!self.preview, egui::Button::new("Start live sync"))
                        .clicked()
                    {
                        let base = self.cfg.profile().global.effect.still_color();
                        match LiveInput::start(
                            self.peripherals.live_mode,
                            base,
                            self.peripherals.temperature_low,
                            self.peripherals.temperature_high,
                        ) {
                            Ok(live) => {
                                self.peripherals.live = Some(live);
                                self.peripherals.live_device = target_device.clone();
                                if let Some(e) = self.engine.lock().unwrap().as_ref() {
                                    if target_device.is_empty() {
                                        e.set_animation(None);
                                    } else {
                                        e.exclude_animation(&target_device);
                                    }
                                }
                                self.notice.clear();
                            }
                            Err(e) => self.notice = e.to_string(),
                        }
                    }
                } else if style::primary(ui, "Stop live sync").clicked() {
                    self.peripherals.live = None;
                    self.apply_all();
                }
                if active {
                    ui.label(RichText::new("Active").small().color(pal.ok));
                }
            });
        });
    }

    fn preview_colors(&self, d: &DeviceInfo, t: f32) -> Vec<Rgb> {
        if !self.lights_enabled || d.led_count == 0 {
            return vec![Rgb::BLACK; d.led_count];
        }
        let s = self.settings(&d.id);
        let l = if s.synced {
            &self.cfg.profile().global
        } else {
            &s.lighting
        };
        let level = self.cfg.profile().brightness * s.brightness;
        let mut colors = if !s.synced {
            s.leds
                .as_ref()
                .map(|v| v.iter().map(|c| c.brightness(level)).collect())
                .unwrap_or_else(|| crate::engine::output_frame(l.effect, l.speed, t, &d.positions, level))
        } else {
            crate::engine::output_frame(l.effect, l.speed, t, &d.positions, level)
        };
        for h in &d.rgb_headers {
            if let Some(hs) = s.rgb_headers.get(&h.number) {
                let l = if hs.synced {
                    &self.cfg.profile().global
                } else {
                    &hs.lighting
                };
                if let Some(c) = colors.get_mut(h.led_index) {
                    *c = crate::engine::output_frame(l.effect, l.speed, t, &[0.0], level)[0];
                }
            }
        }
        colors
    }

    fn setup_preview(&mut self, ui: &mut egui::Ui) {
        let pal = style::palette();
        let w = ui.available_width();
        let h = (w * 0.48).clamp(210.0, 315.0);
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
        let p = ui.painter_at(r);
        p.rect_filled(r, CornerRadius::same(12), pal.stage);
        p.rect_stroke(
            r,
            CornerRadius::same(12),
            Stroke::new(1.0, pal.stage_border),
            egui::StrokeKind::Inside,
        );
        // Subtle architectural dot grid on stage
        let mut x = r.left() + 24.0;
        while x < r.right() - 20.0 {
            let mut y = r.top() + 44.0;
            while y < r.bottom() - 28.0 {
                p.circle_filled(Pos2::new(x, y), 0.7, Color32::from_rgb(30, 36, 46));
                y += 18.0;
            }
            x += 18.0;
        }
        p.text(
            r.min + Vec2::new(18.0, 16.0),
            Align2::LEFT_TOP,
            "Setup preview",
            style::heading_font(12.5),
            Color32::from_rgb(148, 163, 184),
        );
        let scope = if self.selected.is_empty() {
            "All devices"
        } else {
            "Selected"
        };
        p.text(
            r.right_top() + Vec2::new(-18.0, 16.0),
            Align2::RIGHT_TOP,
            scope,
            FontId::proportional(11.0),
            Color32::from_rgb(148, 163, 184),
        );
        let t = if self.cfg.reduce_motion {
            0.0
        } else {
            ui.input(|i| i.time) as f32
        };
        let area = r.shrink2(Vec2::new(22.0, 46.0));
        let pos = |x: f32, y: f32| Pos2::new(area.left() + area.width() * x, area.top() + area.height() * y);
        let mut ram = 0;
        let mut needs_animation = false;
        for d in self.devices.clone() {
            if d.led_count == 0 {
                continue;
            }
            let colors = self.preview_colors(&d, t);
            let c = colors.first().copied().unwrap_or(Rgb::BLACK);
            let lit = style::c32(c);
            let setting = self.settings(&d.id);
            let effect = if setting.synced {
                self.cfg.profile().global.effect
            } else {
                setting.lighting.effect
            };
            needs_animation |= self.lights_enabled && crate::engine::is_animated(effect);
            needs_animation |= self.lights_enabled
                && setting.rgb_headers.values().any(|h| {
                    crate::engine::is_animated(if h.synced {
                        self.cfg.profile().global.effect
                    } else {
                        h.lighting.effect
                    })
                });
            let selected = self.selected == d.id || (self.selected == "memory" && d.kind == DeviceKind::Ram);
            let device_rect = match d.kind {
                DeviceKind::Keyboard => Rect::from_min_size(
                    pos(0.04, 0.50),
                    Vec2::new(area.width() * 0.60, (area.width() * 0.60 - 12.0) / 16.0 * 5.0 + 14.0),
                ),
                DeviceKind::Mouse => Rect::from_min_max(pos(0.80, 0.53), pos(0.94, 0.93)),
                DeviceKind::Motherboard => Rect::from_min_max(pos(0.05, 0.08), pos(0.27, 0.40)),
                DeviceKind::Gpu => Rect::from_min_max(pos(0.62, 0.08), pos(0.96, 0.37)),
                DeviceKind::LightStrip | DeviceKind::Fan | DeviceKind::Controller | DeviceKind::Accessory => {
                    Rect::from_min_max(pos(0.70, 0.53), pos(0.74, 0.93))
                }
                DeviceKind::Ram => {
                    let x = 0.35 + ram as f32 * 0.048;
                    ram += 1;
                    Rect::from_min_max(pos(x, 0.06), pos(x + 0.032, 0.39))
                }
                DeviceKind::Headset => continue,
            };
            let base = Color32::from_rgb(24, 29, 38);
            // Soft LED underglow behind each hardware piece
            if self.lights_enabled && c != Rgb::BLACK {
                p.rect_filled(
                    device_rect.expand(3.0),
                    CornerRadius::same(11),
                    lit.gamma_multiply(0.14),
                );
            }
            p.rect_filled(device_rect, CornerRadius::same(8), base);
            let selection = ui.ctx().animate_bool_with_time(
                ui.scope_id().with((&d.id, "selection")),
                selected,
                if self.cfg.reduce_motion { 0.0 } else { 0.16 },
            );
            let stroke = style::lerp_color(Color32::from_rgb(52, 62, 78), pal.accent, selection);
            p.rect_stroke(
                device_rect,
                CornerRadius::same(8),
                Stroke::new(1.0 + 0.6 * selection, stroke),
                egui::StrokeKind::Inside,
            );
            match d.kind {
                DeviceKind::Keyboard => {
                    let unit = (device_rect.width() - 12.0) / 16.0;
                    for (i, k) in self.keys.iter().enumerate() {
                        let key = Rect::from_min_size(
                            device_rect.min + Vec2::new(6.0 + k.x * unit, 7.0 + k.y * unit),
                            Vec2::new(k.w * unit, unit),
                        )
                        .shrink(1.3);
                        let c = colors.get(i).copied().unwrap_or(c);
                        p.rect_filled(key, CornerRadius::same(2), style::lerp_color(base, to_c32(c), 0.38));
                        p.rect_stroke(
                            key,
                            CornerRadius::same(2),
                            Stroke::new(0.75, to_c32(c)),
                            egui::StrokeKind::Inside,
                        );
                        if unit >= 17.0 {
                            p.text(
                                key.center(),
                                Align2::CENTER_CENTER,
                                k.label,
                                FontId::proportional(7.5),
                                Color32::from_rgb(235, 240, 246),
                            );
                        }
                    }
                }
                DeviceKind::Mouse => {
                    let rr = device_rect.shrink(5.0);
                    p.rect_stroke(
                        rr,
                        CornerRadius::same(24),
                        Stroke::new(2.0, lit),
                        egui::StrokeKind::Inside,
                    );
                    p.line_segment(
                        [rr.center_top(), rr.center() - Vec2::new(0.0, 5.0)],
                        Stroke::new(1.0, Color32::from_rgb(67, 82, 94)),
                    );
                    p.rect_filled(
                        Rect::from_center_size(rr.center_top() + Vec2::new(0.0, 16.0), Vec2::new(3.5, 13.0)),
                        CornerRadius::same(2),
                        lit,
                    );
                }
                DeviceKind::LightStrip | DeviceKind::Fan | DeviceKind::Controller | DeviceKind::Accessory => {
                    let strip = device_rect.shrink2(Vec2::new(device_rect.width() * 0.28, 6.0));
                    p.rect_filled(strip, CornerRadius::same(3), lit);
                }
                DeviceKind::Ram => {
                    p.rect_filled(device_rect.shrink2(Vec2::new(2.0, 4.0)), CornerRadius::same(3), lit);
                    for i in 0..6 {
                        let y = device_rect.bottom() - 12.0 - i as f32 * 5.0;
                        p.line_segment(
                            [
                                Pos2::new(device_rect.left() + 2.0, y),
                                Pos2::new(device_rect.right() - 2.0, y),
                            ],
                            Stroke::new(1.0, base),
                        );
                    }
                }
                DeviceKind::Gpu => {
                    for x in [0.29, 0.71] {
                        let center = device_rect.min + Vec2::new(device_rect.width() * x, device_rect.height() * 0.50);
                        let rad = device_rect.height() * 0.31;
                        p.circle_stroke(center, rad, Stroke::new(1.8, Color32::from_rgb(64, 76, 92)));
                        p.circle_filled(center, rad * 0.22, Color32::from_rgb(90, 102, 120));
                    }
                    p.line_segment(
                        [
                            device_rect.left_bottom() + Vec2::new(8.0, -4.0),
                            device_rect.right_bottom() - Vec2::new(8.0, 4.0),
                        ],
                        Stroke::new(3.0, lit),
                    );
                }
                DeviceKind::Motherboard => {
                    let chip = device_rect.shrink2(Vec2::new(device_rect.width() * 0.29, device_rect.height() * 0.24));
                    p.rect_filled(chip.shrink(4.0), CornerRadius::same(2), Color32::from_rgb(38, 46, 58));
                    p.rect_stroke(
                        chip,
                        CornerRadius::same(3),
                        Stroke::new(1.0, Color32::from_rgb(92, 106, 124)),
                        egui::StrokeKind::Inside,
                    );
                    p.line_segment(
                        [
                            device_rect.left_top() + Vec2::splat(8.0),
                            device_rect.left_bottom() + Vec2::new(8.0, -8.0),
                        ],
                        Stroke::new(3.5, lit),
                    );
                    for (i, header) in d.rgb_headers.iter().enumerate() {
                        let color = colors.get(header.led_index).copied().unwrap_or(c);
                        let pt = device_rect.right_bottom() + Vec2::new(-10.0 - i as f32 * 12.0, -9.0);
                        p.circle_filled(pt, 3.0, to_c32(color));
                    }
                }
                DeviceKind::Headset => {}
            }
            let response = ui.interact(device_rect, ui.scope_id().with((&d.id, "preview")), Sense::click());
            if response.clicked() {
                self.selected = if d.kind == DeviceKind::Ram {
                    "memory".into()
                } else {
                    d.id.clone()
                };
            }
            response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(&d.name);
        }
        for (x, y, label) in [
            (0.05, 0.45, "Motherboard"),
            (0.35, 0.45, "Memory"),
            (0.66, 0.45, "Graphics card"),
        ] {
            p.text(
                pos(x, y),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(10.0),
                Color32::from_rgb(138, 150, 168),
            );
        }
        if needs_animation && !self.cfg.reduce_motion {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(66));
        }
    }
}
