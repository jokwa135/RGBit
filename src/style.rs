//! Commercial Light & Dark design system with embedded Geist typography
//! and 64x64 anti-aliased SDF monochrome icons.

use crate::color::Rgb;
use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, FontFamily, FontId, Pos2, Rect, Sense, Stroke,
    TextureHandle, TextureOptions, Vec2,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[cfg(test)]
#[path = "style/tests.rs"]
mod tests;

static DARK_MODE: AtomicBool = AtomicBool::new(true);

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub sidebar: Color32,
    pub sidebar_border: Color32,
    pub card: Color32,
    pub card_hi: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_hi: Color32,
    pub icon: Color32,
    pub stage: Color32,
    pub stage_border: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub bad: Color32,
}

pub const DARK_PALETTE: Palette = Palette {
    dark: true,
    bg: Color32::from_rgb(13, 16, 20),
    sidebar: Color32::from_rgb(10, 13, 17),
    sidebar_border: Color32::from_rgb(30, 36, 46),
    card: Color32::from_rgb(20, 24, 31),
    card_hi: Color32::from_rgb(28, 34, 44),
    border: Color32::from_rgb(38, 46, 59),
    text: Color32::from_rgb(238, 242, 247),
    muted: Color32::from_rgb(138, 150, 168),
    accent: Color32::from_rgb(230, 25, 56),
    accent_hi: Color32::from_rgb(44, 21, 28),
    icon: Color32::from_rgb(216, 224, 235),
    stage: Color32::from_rgb(11, 14, 18),
    stage_border: Color32::from_rgb(38, 46, 59),
    ok: Color32::from_rgb(34, 197, 94),
    warn: Color32::from_rgb(245, 158, 11),
    bad: Color32::from_rgb(239, 68, 68),
};

pub const LIGHT_PALETTE: Palette = Palette {
    dark: false,
    bg: Color32::from_rgb(242, 244, 247),
    sidebar: Color32::from_rgb(255, 255, 255),
    sidebar_border: Color32::from_rgb(218, 224, 232),
    card: Color32::from_rgb(255, 255, 255),
    card_hi: Color32::from_rgb(237, 241, 246),
    border: Color32::from_rgb(214, 221, 230),
    text: Color32::from_rgb(22, 30, 38),
    muted: Color32::from_rgb(92, 105, 120),
    accent: Color32::from_rgb(212, 20, 50),
    accent_hi: Color32::from_rgb(252, 236, 239),
    icon: Color32::from_rgb(42, 53, 66),
    stage: Color32::from_rgb(17, 21, 28),
    stage_border: Color32::from_rgb(45, 54, 68),
    ok: Color32::from_rgb(21, 128, 61),
    warn: Color32::from_rgb(180, 83, 9),
    bad: Color32::from_rgb(220, 38, 38),
};

pub fn is_dark() -> bool {
    DARK_MODE.load(Ordering::Relaxed)
}

pub fn palette() -> Palette {
    if is_dark() {
        DARK_PALETTE
    } else {
        LIGHT_PALETTE
    }
}

// Legacy static tokens kept for ir-remote compatibility.
pub const ACCENT: Color32 = Color32::from_rgb(212, 20, 50);
pub const SOFT: Color32 = ACCENT;
pub const BG: Color32 = Color32::from_rgb(242, 244, 247);
pub const SIDEBAR: Color32 = Color32::from_rgb(19, 22, 27);
pub const CARD: Color32 = Color32::from_rgb(255, 255, 255);
pub const CARD_HI: Color32 = Color32::from_rgb(237, 241, 246);
pub const CARD_BORDER: Color32 = Color32::from_rgb(214, 221, 230);
pub const TEXT: Color32 = Color32::from_rgb(22, 30, 38);
pub const MUTED: Color32 = Color32::from_rgb(92, 105, 120);
pub const ON_DARK: Color32 = Color32::from_rgb(238, 242, 247);
pub const DARK_MUTED: Color32 = Color32::from_rgb(138, 150, 168);
pub const OK: Color32 = Color32::from_rgb(34, 197, 94);
pub const WARN: Color32 = Color32::from_rgb(245, 158, 11);
pub const BAD: Color32 = Color32::from_rgb(239, 68, 68);

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("mono".into()))
}

pub fn c32(c: Rgb) -> Color32 {
    Color32::from_rgb(c.r, c.g, c.b)
}

/// Choose keycap lettering against the actual painted face, not source RGB.
pub fn contrast_ink(color: Color32) -> Color32 {
    let linear = |v: u8| {
        let s = v as f32 / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b());
    if luminance > 0.179 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

pub fn heading_font(size: f32) -> FontId {
    FontId::new(size, semibold())
}

/// Self-hosted, OFL-licensed Geist regular/semibold and Geist Mono numerals.
fn install_fonts(ctx: &egui::Context) {
    let installed_id = egui::Id::unique("rgbit-fonts-installed");
    if ctx.data(|d| d.get_temp::<bool>(installed_id)).unwrap_or(false) {
        return;
    }
    let mut fonts = egui::FontDefinitions::default();
    for (key, data) in [
        ("geist", include_bytes!("../assets/Geist-400.ttf").as_slice()),
        ("geist-semibold", include_bytes!("../assets/Geist-600.ttf").as_slice()),
        ("geist-mono", include_bytes!("../assets/GeistMono-400.ttf").as_slice()),
    ] {
        fonts
            .font_data
            .insert(key.into(), Arc::new(egui::FontData::from_static(data)));
    }
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "geist".into());
    let prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let mut head = vec!["geist-semibold".to_string()];
    head.extend(prop.clone());
    fonts.families.insert(semibold(), head);
    let mut m = vec!["geist-mono".to_string()];
    m.extend(fonts.families.get(&FontFamily::Monospace).cloned().unwrap_or_default());
    fonts.families.insert(FontFamily::Name("mono".into()), m);
    ctx.set_fonts(fonts);
    ctx.data_mut(|d| d.insert_temp(installed_id, true));
}

pub fn apply(ctx: &egui::Context) {
    apply_theme(ctx, is_dark());
}

pub fn apply_theme(ctx: &egui::Context, dark: bool) {
    DARK_MODE.store(dark, Ordering::Relaxed);
    install_fonts(ctx);
    let pal = if dark { DARK_PALETTE } else { LIGHT_PALETTE };
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = pal.bg;
    visuals.window_fill = pal.card;
    visuals.extreme_bg_color = if dark {
        Color32::from_rgb(10, 13, 17)
    } else {
        Color32::from_rgb(235, 239, 244)
    };
    visuals.faint_bg_color = pal.card_hi;
    visuals.override_text_color = Some(pal.text);
    visuals.selection.bg_fill = pal.accent;
    visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.noninteractive.bg_fill = pal.card;
    visuals.widgets.noninteractive.weak_bg_fill = pal.card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, pal.text);
    visuals.widgets.inactive.bg_fill = pal.card_hi;
    visuals.widgets.inactive.weak_bg_fill = pal.card_hi;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, pal.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, pal.text);
    visuals.widgets.hovered.bg_fill = if dark {
        Color32::from_rgb(36, 43, 56)
    } else {
        Color32::from_rgb(226, 232, 240)
    };
    visuals.widgets.hovered.weak_bg_fill = visuals.widgets.hovered.bg_fill;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, pal.accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, pal.text);
    visuals.widgets.active.bg_fill = pal.accent_hi;
    visuals.widgets.active.weak_bg_fill = pal.accent_hi;
    visuals.widgets.active.bg_stroke = Stroke::new(1.2, pal.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, pal.text);
    visuals.widgets.open.bg_fill = pal.card_hi;
    visuals.widgets.open.weak_bg_fill = pal.card_hi;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, pal.accent);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, pal.text);
    visuals.window_stroke = Stroke::new(1.0, pal.border);
    visuals.window_corner_radius = CornerRadius::same(10);
    for w in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(7);
    }

    let theme = if dark { egui::Theme::Dark } else { egui::Theme::Light };
    ctx.set_theme(theme);
    ctx.style_mut_of(theme, |style| {
        style.visuals = visuals;
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(12.0, 7.0);
        style.spacing.slider_width = 180.0;
        style.spacing.interact_size.y = 32.0;
        style.spacing.scroll = egui::style::ScrollStyle::solid();
        style.text_styles.insert(egui::TextStyle::Body, FontId::proportional(13.5));
        style.text_styles.insert(egui::TextStyle::Button, FontId::proportional(13.0));
        style.text_styles.insert(egui::TextStyle::Small, FontId::proportional(11.5));
        style.text_styles.insert(egui::TextStyle::Heading, heading_font(20.0));
        style.text_styles.insert(egui::TextStyle::Monospace, mono(12.0));
        style.animation_time = 0.16;
    });
}

/// Subtle surface backdrop (keeps commercial clarity with zero noise).
pub fn workspace_background(_ui: &egui::Ui) {}

pub fn page_header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    let pal = palette();
    ui.label(egui::RichText::new(title).font(heading_font(24.0)).color(pal.text));
    if !subtitle.is_empty() {
        ui.label(egui::RichText::new(subtitle).size(13.0).color(pal.muted));
    }
    ui.add_space(16.0);
}

pub fn card<R>(ui: &mut egui::Ui, title: Option<&str>, add: impl FnOnce(&mut egui::Ui) -> R) {
    let pal = palette();
    egui::Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if let Some(t) = title {
                ui.label(egui::RichText::new(t).font(heading_font(14.5)).color(pal.text));
                ui.add_space(8.0);
            }
            add(ui);
        });
    ui.add_space(12.0);
}

pub fn hint(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).small().color(palette().muted));
}

pub fn temp_gauge(ui: &mut egui::Ui, label: &str, value: Option<i32>) {
    temp_gauge_sub(ui, label, value, "Sensor");
}

pub fn temp_gauge_sub(ui: &mut egui::Ui, label: &str, value: Option<i32>, source: &str) {
    let pal = palette();
    egui::Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(14)
        .show(ui, |ui| {
            ui.set_width(ui.available_width().max(80.0));
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(label).font(heading_font(13.0)).color(pal.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(source).small().color(pal.muted));
                    });
                });
                ui.add_space(4.0);
                let text = value.map(|v| format!("{v} °C")).unwrap_or_else(|| "--".into());
                let color = match value {
                    Some(v) if v >= 85 => pal.bad,
                    Some(v) if v >= 70 => pal.warn,
                    _ => pal.text,
                };
                ui.label(egui::RichText::new(text).font(mono(24.0)).color(color));
                ui.add_space(4.0);
                let frac = value.map(|v| ((v as f32 - 25.0) / 70.0).clamp(0.05, 1.0)).unwrap_or(0.0);
                let bar_w = ui.available_width().max(40.0);
                let (bar, _) = ui.allocate_exact_size(Vec2::new(bar_w, 4.0), Sense::hover());
                ui.painter().rect_filled(bar, CornerRadius::same(2), pal.card_hi);
                if frac > 0.0 {
                    let fill_color = match value {
                        Some(v) if v >= 85 => pal.bad,
                        Some(v) if v >= 70 => pal.warn,
                        _ => pal.accent,
                    };
                    let filled = Rect::from_min_size(bar.min, Vec2::new(bar.width() * frac, bar.height()));
                    ui.painter().rect_filled(filled, CornerRadius::same(2), fill_color);
                }
            });
        });
}

pub fn primary(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let pal = palette();
    ui.add(
        egui::Button::new(egui::RichText::new(label).color(Color32::WHITE).font(heading_font(13.0)))
            .fill(pal.accent)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(7)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn pill(ui: &mut egui::Ui, label: &str, selected: bool) -> bool {
    let pal = palette();
    let response = ui.add(
        egui::Button::new(
            egui::RichText::new(label)
                .size(12.5)
                .color(if selected { pal.text } else { pal.muted }),
        )
        .fill(if selected { pal.accent_hi } else { pal.card_hi })
        .stroke(Stroke::new(1.0, if selected { pal.accent } else { pal.border }))
        .corner_radius(CornerRadius::same(7)),
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

/// Commercial switch toggle; one keyboard-focusable control.
pub fn toggle(ui: &mut egui::Ui, on: &mut bool, label: &str) -> egui::Response {
    let pal = palette();
    let mut response = ui
        .horizontal(|ui| {
            let (rect, mut response) = ui.allocate_exact_size(Vec2::new(38.0, 22.0), Sense::click());
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *on, label));
            if response.clicked() {
                *on = !*on;
                response.mark_changed();
            }
            let anim = ui.ctx().animate_bool_with_time(
                response.id,
                *on,
                ui.style().animation_time,
            );
            let track = lerp_color(pal.border, pal.accent, anim);
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::same(11), track);
            if response.has_focus() {
                p.rect_stroke(
                    rect.expand(2.0),
                    CornerRadius::same(13),
                    Stroke::new(1.5, pal.accent),
                    egui::StrokeKind::Outside,
                );
            }
            let cx = rect.left() + 11.0 + anim * (rect.width() - 22.0);
            p.circle_filled(Pos2::new(cx, rect.center().y), 8.0, Color32::WHITE);
            if !label.is_empty() {
                let text_resp = ui.add(
                    egui::Label::new(egui::RichText::new(label).color(pal.text))
                        .selectable(false)
                        .sense(Sense::click()),
                );
                if text_resp.clicked() {
                    *on = !*on;
                    response.mark_changed();
                }
            }
            response
        })
        .inner;
    response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    response
}

/// Fixed-width label column so rows of controls line up.
pub fn row<R>(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let pal = palette();
    if ui.available_width() < 450.0 {
        return ui
            .vertical(|ui| {
                if !label.is_empty() {
                    ui.label(egui::RichText::new(label).color(pal.muted));
                }
                add(ui)
            })
            .inner;
    }
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::new(150.0, 24.0), Sense::hover());
        ui.painter().text(
            r.left_center(),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(13.0),
            pal.muted,
        );
        add(ui)
    })
    .inner
}

// ---------- Crisp 64x64 Anti-Aliased SDF Icon Pack ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Light,
    Devices,
    Keyboard,
    Mouse,
    Headset,
    Board,
    Ram,
    Gpu,
    Strip,
    Fan,
    Gear,
    Moon,
    Power,
    Refresh,
    Remote,
    Battery,
}

impl Icon {
    fn alpha_bytes(self) -> &'static [u8] {
        match self {
            Icon::Light => include_bytes!("../assets/icons/light.alpha"),
            Icon::Devices => include_bytes!("../assets/icons/devices.alpha"),
            Icon::Keyboard => include_bytes!("../assets/icons/keyboard.alpha"),
            Icon::Mouse => include_bytes!("../assets/icons/mouse.alpha"),
            Icon::Headset => include_bytes!("../assets/icons/headset.alpha"),
            Icon::Board => include_bytes!("../assets/icons/board.alpha"),
            Icon::Ram => include_bytes!("../assets/icons/ram.alpha"),
            Icon::Gpu => include_bytes!("../assets/icons/gpu.alpha"),
            Icon::Strip => include_bytes!("../assets/icons/strip.alpha"),
            Icon::Fan => include_bytes!("../assets/icons/fan.alpha"),
            Icon::Gear => include_bytes!("../assets/icons/gear.alpha"),
            Icon::Moon => include_bytes!("../assets/icons/moon.alpha"),
            Icon::Power => include_bytes!("../assets/icons/power.alpha"),
            Icon::Refresh => include_bytes!("../assets/icons/refresh.alpha"),
            Icon::Remote => include_bytes!("../assets/icons/remote.alpha"),
            Icon::Battery => include_bytes!("../assets/icons/battery.alpha"),
        }
    }

    fn key(self) -> &'static str {
        match self {
            Icon::Light => "icon-light",
            Icon::Devices => "icon-devices",
            Icon::Keyboard => "icon-keyboard",
            Icon::Mouse => "icon-mouse",
            Icon::Headset => "icon-headset",
            Icon::Board => "icon-board",
            Icon::Ram => "icon-ram",
            Icon::Gpu => "icon-gpu",
            Icon::Strip => "icon-strip",
            Icon::Fan => "icon-fan",
            Icon::Gear => "icon-gear",
            Icon::Moon => "icon-moon",
            Icon::Power => "icon-power",
            Icon::Refresh => "icon-refresh",
            Icon::Remote => "icon-remote",
            Icon::Battery => "icon-battery",
        }
    }
}

#[derive(Clone, Default)]
struct IconCache {
    textures: HashMap<Icon, TextureHandle>,
}

fn icon_texture(ctx: &egui::Context, which: Icon) -> TextureHandle {
    let cache_id = egui::Id::unique("rgbit-sdf-icons");
    if let Some(tex) = ctx.data(|d| {
        d.get_temp::<IconCache>(cache_id)
            .and_then(|c| c.textures.get(&which).cloned())
    }) {
        return tex;
    }
    let alpha = which.alpha_bytes();
    let mut rgba = Vec::with_capacity(alpha.len() * 4);
    for &a in alpha {
        rgba.extend_from_slice(&[255, 255, 255, a]);
    }
    let image = ColorImage::from_rgba_unmultiplied([64, 64], &rgba);
    let tex = ctx.load_texture(which.key(), image, TextureOptions::LINEAR);
    ctx.data_mut(|d| {
        let mut cache = d.get_temp::<IconCache>(cache_id).unwrap_or_default();
        cache.textures.insert(which, tex.clone());
        d.insert_temp(cache_id, cache);
    });
    tex
}

/// Draw a crisp anti-aliased commercial icon tinted with `color`.
pub fn icon(ui: &egui::Ui, rect: Rect, which: Icon, color: Color32) {
    let tex = icon_texture(ui.ctx(), which);
    ui.painter().image(
        tex.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        color,
    );
}

/// Responsive rail entries use real buttons for keyboard activation and focus.
pub fn nav_item(ui: &mut egui::Ui, which: Icon, label: &str, selected: bool) -> bool {
    rail_button(ui, which, label, selected)
}

pub fn side_button(ui: &mut egui::Ui, which: Icon, label: &str) -> bool {
    rail_button(ui, which, label, false)
}

fn rail_button(ui: &mut egui::Ui, which: Icon, label: &str, selected: bool) -> bool {
    let pal = palette();
    let width = ui.available_width();
    let compact = width < 96.0;
    let response = ui.add_sized(
        Vec2::new(width, 40.0),
        egui::Button::new("")
            .fill(if selected { pal.accent_hi } else { Color32::TRANSPARENT })
            .stroke(Stroke::new(
                1.0,
                if selected {
                    pal.accent.gamma_multiply(0.45)
                } else {
                    Color32::TRANSPARENT
                },
            ))
            .corner_radius(CornerRadius::same(8)),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let rect = response.rect;
    if !selected && response.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(8), pal.card_hi);
    }
    if selected {
        ui.painter().rect_filled(
            Rect::from_min_size(Pos2::new(rect.left() + 2.0, rect.top() + 8.0), Vec2::new(3.0, rect.height() - 16.0)),
            CornerRadius::same(2),
            pal.accent,
        );
    }
    let ic_color = if selected {
        pal.accent
    } else if response.hovered() {
        pal.text
    } else {
        pal.muted
    };
    let ic_rect = if compact {
        Rect::from_center_size(rect.center(), Vec2::splat(20.0))
    } else {
        Rect::from_center_size(Pos2::new(rect.left() + 24.0, rect.center().y), Vec2::splat(19.0))
    };
    icon(ui, ic_rect, which, ic_color);
    if !compact {
        ui.painter().text(
            Pos2::new(rect.left() + 44.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            if selected {
                heading_font(13.5)
            } else {
                FontId::proportional(13.5)
            },
            if selected { pal.text } else { pal.muted },
        );
    }
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if compact {
        response.on_hover_text(label).clicked()
    } else {
        response.clicked()
    }
}
