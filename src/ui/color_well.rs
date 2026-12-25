use super::*;

/// Inline saturation/value surface plus native, keyboard-editable RGB controls.
pub(super) fn show(ui: &mut egui::Ui, color: &mut Rgb) -> bool {
    let before = *color;
    let mut hsv = egui::ecolor::Hsva::from(to_c32(*color));
    let hue_id = ui.scope_id().with("colour-hue");
    if let Some((last, hue)) = ui.ctx().data_mut(|d| d.get_temp::<(Rgb, f32)>(hue_id)) {
        if last == *color {
            hsv.h = hue;
        }
    }
    let width = ui.available_width().clamp(160.0, 360.0);
    let (r, response) = ui.allocate_exact_size(Vec2::new(width, 100.0), Sense::click_and_drag());
    if let Some(pos) = response.interact_pointer_pos() {
        hsv.s = ((pos.x - r.left()) / r.width()).clamp(0.0, 1.0);
        hsv.v = (1.0 - (pos.y - r.top()) / r.height()).clamp(0.0, 1.0);
    }
    let p = ui.painter_at(r);
    let mut mesh = egui::Mesh::default();
    for y in 0..=12 {
        for x in 0..=24 {
            let s = x as f32 / 24.0;
            let v = 1.0 - y as f32 / 12.0;
            mesh.colored_vertex(
                r.min + Vec2::new(r.width() * s, r.height() * (1.0 - v)),
                Color32::from(egui::ecolor::Hsva::new(hsv.h, s, v, 1.0)),
            );
        }
    }
    for y in 0..12u32 {
        for x in 0..24u32 {
            let a = y * 25 + x;
            mesh.add_triangle(a, a + 1, a + 25);
            mesh.add_triangle(a + 1, a + 26, a + 25);
        }
    }
    p.add(egui::Shape::mesh(mesh));
    let point = r
        .shrink(6.0)
        .clamp(r.min + Vec2::new(hsv.s * r.width(), (1.0 - hsv.v) * r.height()));
    p.circle_stroke(point, 5.0, Stroke::new(3.0, Color32::from_gray(20)));
    p.circle_stroke(point, 5.0, Stroke::new(1.5, Color32::WHITE));
    ui.spacing_mut().slider_width = (width - 45.0).max(100.0);
    let hue_changed = ui
        .horizontal(|ui| {
            ui.label("Hue");
            let response = ui.add(
                egui::Slider::new(&mut hsv.h, 0.0..=1.0)
                    .show_value(false)
                    .trailing_fill(false)
                    .handle_shape(egui::style::HandleShape::Circle),
            );
            let rail = Rect::from_center_size(response.rect.center(), Vec2::new(response.rect.width() - 18.0, 6.0));
            for n in 0..48 {
                let rect = Rect::from_min_size(
                    rail.min + Vec2::new(rail.width() * n as f32 / 48.0, 0.0),
                    Vec2::new(rail.width() / 48.0 + 0.5, 6.0),
                );
                ui.painter()
                    .rect_filled(rect, CornerRadius::ZERO, to_c32(Rgb::from_hue(n as f32 / 48.0 * 360.0)));
            }
            let point = Pos2::new(rail.left() + rail.width() * hsv.h, rail.center().y);
            ui.painter().circle_filled(point, 7.0, style::palette().text);
            ui.painter()
                .circle_filled(point, 4.0, to_c32(Rgb::from_hue(hsv.h * 360.0)));
            response
                .on_hover_text("Hue. Drag or use arrow keys to choose a colour family.")
                .changed()
        })
        .inner;
    let picked = Color32::from(hsv);
    if response.is_pointer_button_down_on() || hue_changed {
        *color = Rgb::new(picked.r(), picked.g(), picked.b());
    }
    ui.ctx().data_mut(|d| d.insert_temp(hue_id, (*color, hsv.h)));
    ui.horizontal(|ui| {
        for (label, v) in [("R", &mut color.r), ("G", &mut color.g), ("B", &mut color.b)] {
            ui.add(
                egui::DragValue::new(v)
                    .range(0..=255)
                    .prefix(format!("{label} "))
                    .speed(1),
            );
        }
    });
    before != *color
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(ctx: &egui::Context, color: &mut Rgb, events: Vec<egui::Event>) -> egui::FullOutput {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 400.0))),
                events,
                ..Default::default()
            },
            |ui| {
                show(ui, color);
            },
        );
        output.textures_delta.clear();
        output
    }

    fn click(ctx: &egui::Context, color: &mut Rgb, pos: Pos2) {
        render(
            ctx,
            color,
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
        render(
            ctx,
            color,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }

    #[test]
    fn hue_selected_while_black_survives_until_value_is_raised() {
        let ctx = egui::Context::default();
        style::apply(&ctx);
        let mut color = Rgb::BLACK;
        render(&ctx, &mut color, vec![]);
        let output = render(&ctx, &mut color, vec![]);
        let green = output
            .shapes
            .iter()
            .find_map(|s| {
                if let egui::Shape::Rect(r) = &s.shape {
                    (r.fill == to_c32(Rgb::from_hue(120.0)) && r.rect.height() == 6.0).then_some(r.rect.center())
                } else {
                    None
                }
            })
            .expect("visible green hue rail segment");
        click(&ctx, &mut color, green);
        assert_eq!(color, Rgb::BLACK);
        let output = render(&ctx, &mut color, vec![]);
        let sv = output
            .shapes
            .iter()
            .find_map(|s| {
                if let egui::Shape::Mesh(m) = &s.shape {
                    Some(m.calc_bounds())
                } else {
                    None
                }
            })
            .unwrap();
        click(
            &ctx,
            &mut color,
            sv.min + Vec2::new(sv.width() * 0.9, sv.height() * 0.1),
        );
        assert!(
            color.g > 180 && color.g > color.r * 2 && color.g > color.b * 2,
            "selected green hue was lost: {color:?}"
        );
    }
}
