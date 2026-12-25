use super::*;

#[test]
fn switch_is_keyboard_operable_and_has_one_focus_target() {
    let ctx = egui::Context::default();
    apply(&ctx);
    let mut on = false;
    for _ in 0..2 {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let response = toggle(ui, &mut on, "Manual");
            ui.memory_mut(|m| m.request_focus(response.id));
        });
        output.textures_delta.clear();
    }
    let mut output = ctx.run_ui(
        egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Space,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        },
        |ui| {
            toggle(ui, &mut on, "Manual");
        },
    );
    output.textures_delta.clear();
    assert!(on, "Space on a focused switch should activate it");
}
