//! Look and feel: Windows' Segoe UI, dark theme with a pink accent, and small
//! reusable pieces (cards, page headers, vector icons, toggle switch, aligned rows).
//! Icons are drawn with shapes so they can never show up as missing-glyph boxes.

use crate::color::Rgb;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontFamily, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, Vec2,
};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

// Design tokens (ui-ux-pro-max "Gaming" palette + "Modern Dark" style).
pub const ACCENT: Color32 = Color32::from_rgb(124, 58, 237); // primary violet #7C3AED
pub const ACCENT_2: Color32 = Color32::from_rgb(244, 63, 94); // rose #F43F5E
pub const SOFT: Color32 = Color32::from_rgb(167, 139, 250); // secondary #A78BFA
pub const BG: Color32 = Color32::from_rgb(15, 15, 35); // #0F0F23
pub const SIDEBAR: Color32 = Color32::from_rgb(11, 11, 26);
pub const CARD: Color32 = Color32::from_rgb(30, 28, 53); // #1E1C35
pub const CARD_HI: Color32 = Color32::from_rgb(39, 39, 59); // muted #27273B
pub const CARD_BORDER: Color32 = Color32::from_rgb(52, 48, 84); // hairline on cards
pub const TEXT: Color32 = Color32::from_rgb(226, 232, 240); // #E2E8F0
pub const MUTED: Color32 = Color32::from_rgb(148, 163, 184); // #94A3B8
pub const OK: Color32 = Color32::from_rgb(34, 197, 94);
pub const WARN: Color32 = Color32::from_rgb(245, 158, 11);
pub const BAD: Color32 = Color32::from_rgb(239, 68, 68);

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("mono".into()))
}

pub fn c32(c: Rgb) -> Color32 {
    Color32::from_rgb(c.r, c.g, c.b)
}

fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

pub fn heading_font(size: f32) -> FontId {
    FontId::new(size, semibold())
}

/// Windows' own fonts (read at startup, nothing bundled or downloaded):
/// Segoe UI for text, Bahnschrift (DIN-style, techy) for headings, Consolas for numbers.
/// egui's built-in fonts stay as fallback.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let dir = std::path::Path::new("C:\\Windows\\Fonts");
    let mut load = |key: &str, file: &str| -> bool {
        match std::fs::read(dir.join(file)) {
            Ok(b) => {
                fonts.font_data.insert(key.into(), Arc::new(egui::FontData::from_owned(b)));
                true
            }
            Err(_) => false,
        }
    };
    let has_segoe = load("segoe", "segoeui.ttf");
    let has_bahn = load("bahn", "bahnschrift.ttf");
    let has_semi = load("segoe-sb", "seguisb.ttf");
    let has_mono = load("consolas", "consola.ttf");
    if has_segoe {
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "segoe".into());
    }
    let prop = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut head = Vec::new();
    if has_bahn {
        head.push("bahn".to_string());
    } else if has_semi {
        head.push("segoe-sb".to_string());
    }
    head.extend(prop.clone());
    fonts.families.insert(semibold(), head);
    let mut m = Vec::new();
    if has_mono {
        m.push("consolas".to_string());
    }
    m.extend(fonts.families.get(&FontFamily::Monospace).cloned().unwrap_or_default());
    fonts.families.insert(FontFamily::Name("mono".into()), m);
    ctx.set_fonts(fonts);
}

/// Soft ambient glow behind the content (violet top-left, rose bottom-right).
/// Static on purpose: animating it would repaint 60x a second for decoration only.
pub fn ambient(p: &Painter, r: Rect) {
    // One triangle fan per glow: bright centre vertex fading to transparent edge,
    // so the GPU interpolates a smooth radial gradient (no banding).
    let blob = |c: Pos2, radius: f32, col: Color32, strength: f32| {
        let mut mesh = egui::Mesh::default();
        let centre = col.gamma_multiply(strength);
        mesh.colored_vertex(c, centre);
        let n = 64;
        for i in 0..=n {
            let a = i as f32 / n as f32 * TAU;
            mesh.colored_vertex(c + Vec2::angled(a) * radius, Color32::TRANSPARENT);
        }
        for i in 1..=n as u32 {
            mesh.add_triangle(0, i, i + 1);
        }
        p.add(Shape::mesh(mesh));
    };
    blob(r.left_top() + Vec2::new(140.0, 20.0), 460.0, ACCENT, 0.16);
    blob(r.right_bottom() - Vec2::new(40.0, 40.0), 420.0, ACCENT_2, 0.10);
}

/// Ring gauge for a temperature: arc fill 0-100 °C, colour by heat, value in mono.
pub fn temp_gauge(ui: &mut egui::Ui, label: &str, value: Option<i32>) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(150.0, 150.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(16), CARD);
    p.rect_stroke(rect, CornerRadius::same(16), Stroke::new(1.0, CARD_BORDER), egui::StrokeKind::Inside);
    let c = rect.center() + Vec2::new(0.0, -8.0);
    let r = 44.0;
    let start = PI * 0.75;
    let sweep = PI * 1.5;
    arc(p, c, r, start, start + sweep, Stroke::new(8.0, CARD_HI));
    if let Some(v) = value {
        let t = (v as f32 / 100.0).clamp(0.0, 1.0);
        let col = if v >= 85 { BAD } else if v >= 70 { WARN } else { OK };
        if t > 0.0 {
            arc(p, c, r, start, start + sweep * t, Stroke::new(8.0, col));
        }
        p.text(c + Vec2::new(0.0, -2.0), Align2::CENTER_CENTER, format!("{v}°"), mono(26.0), Color32::WHITE);
    } else {
        p.text(c, Align2::CENTER_CENTER, "—", mono(24.0), MUTED);
    }
    p.text(
        Pos2::new(rect.center().x, rect.bottom() - 18.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(13.5),
        MUTED,
    );
}

pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        let v = &mut s.visuals;
        v.panel_fill = BG;
        v.window_fill = CARD;
        v.extreme_bg_color = Color32::from_rgb(13, 13, 18);
        v.faint_bg_color = CARD;
        v.override_text_color = Some(TEXT);
        v.selection.bg_fill = ACCENT.gamma_multiply(0.6);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        v.hyperlink_color = ACCENT;
        v.window_stroke = Stroke::new(1.0, CARD_BORDER);
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(8);
        v.slider_trailing_fill = true;
        let r = CornerRadius::same(10);
        let base = CARD_HI;
        let hover = Color32::from_rgb(52, 50, 80);
        v.widgets.noninteractive.corner_radius = r;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, CARD_BORDER);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.inactive.corner_radius = r;
        v.widgets.inactive.bg_fill = base;
        v.widgets.inactive.weak_bg_fill = base;
        v.widgets.inactive.bg_stroke = Stroke::NONE;
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.hovered.corner_radius = r;
        v.widgets.hovered.bg_fill = hover;
        v.widgets.hovered.weak_bg_fill = hover;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, SOFT.gamma_multiply(0.5));
        v.widgets.hovered.fg_stroke = Stroke::new(1.5, Color32::WHITE);
        v.widgets.active.corner_radius = r;
        v.widgets.active.bg_fill = ACCENT;
        v.widgets.active.weak_bg_fill = ACCENT;
        v.widgets.active.bg_stroke = Stroke::NONE;
        v.widgets.active.fg_stroke = Stroke::new(1.5, Color32::WHITE);
        v.widgets.open.corner_radius = r;
        v.widgets.open.weak_bg_fill = hover;

        s.animation_time = 0.18;
        s.spacing.item_spacing = Vec2::new(8.0, 8.0);
        s.spacing.button_padding = Vec2::new(14.0, 7.0);
        s.spacing.interact_size.y = 36.0;
        s.spacing.slider_width = 240.0;
        s.spacing.slider_rail_height = 6.0;
        s.spacing.combo_width = 180.0;
        use egui::TextStyle;
        s.text_styles.insert(TextStyle::Heading, heading_font(22.0));
        s.text_styles.insert(TextStyle::Body, FontId::proportional(14.5));
        s.text_styles.insert(TextStyle::Button, FontId::proportional(14.0));
        s.text_styles.insert(TextStyle::Small, FontId::proportional(12.5));
        s.text_styles.insert(TextStyle::Monospace, FontId::monospace(12.5));
    });
}

/// Title + one-line description at the top of a page.
pub fn page_header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.label(egui::RichText::new(title).font(heading_font(26.0)).color(Color32::WHITE));
    ui.label(egui::RichText::new(subtitle).color(MUTED));
    ui.add_space(10.0);
}

/// Rounded section with an optional title.
pub fn card<R>(ui: &mut egui::Ui, title: Option<&str>, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let r = egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, CARD_BORDER))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(egui::Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if let Some(t) = title {
                ui.label(egui::RichText::new(t).font(heading_font(16.5)).color(Color32::WHITE));
                ui.add_space(4.0);
            }
            add(ui)
        })
        .inner;
    ui.add_space(16.0);
    r
}

pub fn hint(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).small().color(MUTED));
}

/// iOS-style switch with a label on the right.
pub fn toggle(ui: &mut egui::Ui, on: &mut bool, label: &str) -> egui::Response {
    let size = Vec2::new(38.0, 21.0);
    let (rect, mut resp) = ui
        .horizontal(|ui| {
            let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
            ui.add_space(2.0);
            let lr = ui.add(egui::Label::new(label).sense(Sense::click()));
            (rect, resp.union(lr))
        })
        .inner;
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let track = lerp_color(Color32::from_rgb(64, 62, 92), ACCENT, t);
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(11), track);
    let x = egui::lerp(rect.left() + 10.5..=rect.right() - 10.5, t);
    p.circle_filled(Pos2::new(x, rect.center().y), 8.0, Color32::WHITE);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Fixed-width label column so rows of sliders line up.
pub fn row<R>(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::new(150.0, 24.0), Sense::hover());
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, label, FontId::proportional(14.0), MUTED);
        add(ui)
    })
    .inner
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// Accent-filled main action button.
pub fn primary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    // Accent glow painted behind the button (reserve the shape slot first).
    let glow = ui.painter().add(Shape::Noop);
    let resp = ui.add(
        egui::Button::new(egui::RichText::new(text).color(Color32::WHITE).strong())
            .fill(ACCENT)
            .min_size(Vec2::new(0.0, 36.0)),
    );
    let a = if resp.hovered() { 0.45 } else { 0.28 };
    ui.painter().set(glow, Shape::rect_filled(resp.rect.expand(4.0), CornerRadius::same(14), ACCENT.gamma_multiply(a)));
    resp
}

pub fn rainbow_bar(p: &Painter, r: Rect) {
    let n = r.width().max(1.0) as usize;
    for i in 0..n {
        let x = r.min.x + i as f32 + 0.5;
        p.line_segment(
            [Pos2::new(x, r.min.y), Pos2::new(x, r.max.y)],
            Stroke::new(1.0, c32(Rgb::from_hue(i as f32 / n as f32 * 360.0))),
        );
    }
}

#[derive(Clone, Copy)]
pub enum Icon {
    Light,
    Keyboard,
    Fan,
    Remote,
    Gear,
    Power,
    Refresh,
    Mouse,
    Board,
    Ram,
    Gpu,
}

fn arc(p: &Painter, c: Pos2, r: f32, a0: f32, a1: f32, s: Stroke) {
    let n = 18;
    let pts: Vec<Pos2> =
        (0..=n).map(|i| a0 + (a1 - a0) * i as f32 / n as f32).map(|a| c + Vec2::angled(a) * r).collect();
    p.add(Shape::line(pts, s));
}

/// Simple line icons drawn into `rect` (about 18-22 px).
pub fn icon(p: &Painter, rect: Rect, which: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let st = Stroke::new(1.7, color);
    match which {
        Icon::Light => {
            p.circle_stroke(c, s * 0.2, st);
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                p.line_segment([c + Vec2::angled(a) * s * 0.32, c + Vec2::angled(a) * s * 0.45], st);
            }
        }
        Icon::Keyboard => {
            let r = Rect::from_center_size(c, Vec2::new(s * 0.9, s * 0.58));
            p.rect_stroke(r, CornerRadius::same(3), st, egui::StrokeKind::Middle);
            for row in 0..2 {
                for col in 0..4 {
                    let x = r.left() + r.width() * (0.2 + col as f32 * 0.2);
                    let y = r.top() + r.height() * (0.33 + row as f32 * 0.25);
                    p.circle_filled(Pos2::new(x, y), 1.2, color);
                }
            }
            p.line_segment(
                [Pos2::new(r.left() + r.width() * 0.3, r.bottom() - r.height() * 0.2), Pos2::new(r.right() - r.width() * 0.3, r.bottom() - r.height() * 0.2)],
                st,
            );
        }
        Icon::Fan => {
            p.circle_stroke(c, s * 0.46, st);
            for i in 0..3 {
                let a = i as f32 * TAU / 3.0 - PI / 2.0;
                let tip = c + Vec2::angled(a) * s * 0.36;
                let side = c + Vec2::angled(a + 0.9) * s * 0.2;
                p.add(Shape::convex_polygon(vec![c, side, tip], color, Stroke::NONE));
            }
            p.circle_filled(c, s * 0.08, color);
        }
        Icon::Remote => {
            let base = Pos2::new(c.x - s * 0.25, c.y + s * 0.25);
            p.circle_filled(base, s * 0.08, color);
            arc(p, base, s * 0.28, -PI / 2.0, 0.0, st);
            arc(p, base, s * 0.5, -PI / 2.0, 0.0, st);
        }
        Icon::Gear => {
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                p.line_segment([c + Vec2::angled(a) * s * 0.28, c + Vec2::angled(a) * s * 0.44], Stroke::new(3.2, color));
            }
            p.circle_filled(c, s * 0.3, color);
            p.circle_filled(c, s * 0.13, SIDEBAR);
        }
        Icon::Power => {
            arc(p, c, s * 0.36, -PI / 2.0 + 0.7, PI * 1.5 - 0.7, st);
            p.line_segment([Pos2::new(c.x, c.y - s * 0.45), Pos2::new(c.x, c.y - s * 0.05)], st);
        }
        Icon::Refresh => {
            arc(p, c, s * 0.34, -PI * 0.35, PI * 1.45, st);
            let tip = c + Vec2::angled(-PI * 0.35) * s * 0.34;
            p.line_segment([tip, tip + Vec2::new(-s * 0.2, -s * 0.02)], st);
            p.line_segment([tip, tip + Vec2::new(-s * 0.02, s * 0.2)], st);
        }
        Icon::Mouse => {
            let r = Rect::from_center_size(c, Vec2::new(s * 0.5, s * 0.8));
            p.rect_stroke(r, CornerRadius::same((s * 0.25) as u8), st, egui::StrokeKind::Middle);
            p.line_segment([Pos2::new(c.x, r.top() + 2.0), Pos2::new(c.x, r.top() + s * 0.25)], st);
        }
        Icon::Board => {
            let r = Rect::from_center_size(c, Vec2::splat(s * 0.78));
            p.rect_stroke(r, CornerRadius::same(2), st, egui::StrokeKind::Middle);
            p.rect_stroke(Rect::from_center_size(c, Vec2::splat(s * 0.3)), CornerRadius::same(1), st, egui::StrokeKind::Middle);
            for k in [-1.0f32, 1.0] {
                p.line_segment([Pos2::new(c.x + k * s * 0.15, r.top()), Pos2::new(c.x + k * s * 0.15, c.y - s * 0.15)], Stroke::new(1.0, color));
            }
        }
        Icon::Ram => {
            let r = Rect::from_center_size(c, Vec2::new(s * 0.9, s * 0.42));
            p.rect_stroke(r, CornerRadius::same(2), st, egui::StrokeKind::Middle);
            for i in 0..4 {
                let x = r.left() + r.width() * (0.17 + i as f32 * 0.22);
                p.rect_filled(Rect::from_center_size(Pos2::new(x, c.y), Vec2::new(s * 0.1, s * 0.16)), CornerRadius::ZERO, color);
            }
        }
        Icon::Gpu => {
            let r = Rect::from_center_size(c, Vec2::new(s * 0.92, s * 0.55));
            p.rect_stroke(r, CornerRadius::same(3), st, egui::StrokeKind::Middle);
            p.circle_stroke(Pos2::new(c.x - s * 0.17, c.y), s * 0.15, st);
            p.circle_stroke(Pos2::new(c.x + s * 0.2, c.y), s * 0.15, st);
        }
    }
}

/// Sidebar entry: icon + label, subtle hover, accent bar when selected.
pub fn nav_item(ui: &mut egui::Ui, which: Icon, label: &str, selected: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
    let p = ui.painter();
    let hover_t = ui.ctx().animate_bool_responsive(resp.id, resp.hovered() || selected);
    if selected {
        p.rect_filled(rect, CornerRadius::same(10), ACCENT.gamma_multiply(0.22));
        // Violet-to-rose indicator bar.
        let bar = Rect::from_min_size(rect.left_top() + Vec2::new(0.0, 8.0), Vec2::new(3.0, 24.0));
        p.rect_filled(bar.with_max_y(bar.center().y), CornerRadius::same(2), ACCENT);
        p.rect_filled(bar.with_min_y(bar.center().y), CornerRadius::same(2), ACCENT_2);
    } else if hover_t > 0.0 {
        p.rect_filled(rect, CornerRadius::same(10), Color32::from_white_alpha((10.0 * hover_t) as u8));
    }
    let col = if selected { Color32::WHITE } else { MUTED };
    let ir = Rect::from_center_size(Pos2::new(rect.left() + 24.0, rect.center().y), Vec2::splat(20.0));
    icon(p, ir, which, if selected { SOFT } else { col });
    p.text(
        Pos2::new(rect.left() + 46.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        if selected { heading_font(14.5) } else { FontId::proportional(14.5) },
        col,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Full-width secondary button with an icon.
pub fn side_button(ui: &mut egui::Ui, which: Icon, label: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(
        rect,
        CornerRadius::same(10),
        if resp.hovered() { Color32::from_rgb(48, 46, 76) } else { CARD },
    );
    let ir = Rect::from_center_size(Pos2::new(rect.left() + 22.0, rect.center().y), Vec2::splat(17.0));
    icon(p, ir, which, TEXT);
    p.text(Pos2::new(rect.left() + 40.0, rect.center().y), Align2::LEFT_CENTER, label, FontId::proportional(14.0), TEXT);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}
