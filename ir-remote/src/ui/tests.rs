use super::*;

struct UiTest {
    app: App,
    ctx: egui::Context,
    output: egui::FullOutput,
    frame: u64,
}
impl UiTest {
    fn render(&mut self, events: Vec<egui::Event>) {
        self.frame += 1;
        self.output = self.ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1000.0, 900.0))),
                time: Some(self.frame as f64 / 60.0),
                events,
                ..Default::default()
            },
            |ui| {
                ui.columns(2, |c| {
                    self.app.saved_buttons(&mut c[0]);
                    self.app.learn(&mut c[1]);
                });
            },
        );
        self.output.textures_delta.clear();
    }
    fn click(&mut self, text: &str) {
        self.render(Vec::new());
        let pos = self
            .output
            .shapes
            .iter()
            .find_map(|s| {
                if let egui::Shape::Text(t) = &s.shape {
                    (t.galley.job.text == text).then(|| t.pos + t.galley.rect.center().to_vec2())
                } else {
                    None
                }
            })
            .unwrap_or_else(|| panic!("Missing control {text}"));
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

#[test]
fn import_save_rename_remove_and_undo_work_without_audio_or_live_settings() {
    let ctx = egui::Context::default();
    style::apply(&ctx);
    let app = App {
        cfg: Config::default(),
        preview: true,
        load_failed: false,
        outputs: Vec::new(),
        inputs: Vec::new(),
        rx: None,
        busy: String::new(),
        group: "Fan hub".into(),
        name: "Power".into(),
        code: "NEC 00 FF 45 BA".into(),
        pending: None,
        status: String::new(),
        edit: None,
        edit_name: String::new(),
        deleted: None,
        show: Arc::new(AtomicBool::new(false)),
        quit: Arc::new(AtomicBool::new(false)),
        _tray: None,
    };
    let mut ui = UiTest {
        app,
        ctx,
        output: Default::default(),
        frame: 0,
    };
    ui.render(Vec::new());
    ui.click("Read code");
    assert_eq!(ui.app.pending.as_ref().unwrap().len(), 67);
    ui.click("Save button");
    assert_eq!(ui.app.cfg.find("Fan hub/Power").unwrap().timings.len(), 67);
    ui.click("Edit");
    ui.app.edit_name = "Power toggle".into();
    ui.click("Save name");
    assert!(ui.app.cfg.find("Fan hub/Power").is_err());
    assert!(ui.app.cfg.find("Fan hub/Power toggle").is_ok());
    ui.click("Edit");
    ui.click("Remove");
    assert!(ui.app.cfg.buttons.is_empty());
    ui.click("Undo removal");
    assert_eq!(ui.app.cfg.find("Fan hub/Power toggle").unwrap().timings.len(), 67);
}
