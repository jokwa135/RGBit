use crate::{
    config::{self, Button, Config},
    ir, style,
};
use eframe::egui::{self, RichText, Vec2};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{channel, Receiver},
    Arc,
};

#[cfg(test)]
mod tests;

enum Done {
    Devices(Vec<String>, Vec<String>),
    Record(Result<Vec<u32>, String>),
    Send(Result<(), String>),
}

pub struct App {
    cfg: Config,
    preview: bool,
    load_failed: bool,
    outputs: Vec<String>,
    inputs: Vec<String>,
    rx: Option<Receiver<Done>>,
    busy: String,
    group: String,
    name: String,
    code: String,
    pending: Option<Vec<u32>>,
    status: String,
    edit: Option<usize>,
    edit_name: String,
    deleted: Option<Button>,
    show: Arc<AtomicBool>,
    quit: Arc<AtomicBool>,
    _tray: Option<tray_icon::TrayIcon>,
}
impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, preview: bool) -> Self {
        style::apply(&cc.egui_ctx);
        if preview {
            if let Some(zoom) = std::env::args()
                .find_map(|a| a.strip_prefix("--zoom=").and_then(|v| v.parse::<f32>().ok()))
                .filter(|v| (0.75..=2.0).contains(v))
            {
                cc.egui_ctx.set_zoom_factor(zoom);
            }
        }
        let (cfg, status, load_failed) = match Config::load() {
            Ok(c) => (c, String::new(), false),
            Err(e) => (Config::default(), e.to_string(), true),
        };
        let show = Arc::new(AtomicBool::new(false));
        let quit = Arc::new(AtomicBool::new(false));
        let tray = if preview {
            None
        } else {
            let menu = tray_icon::menu::Menu::new();
            let open = tray_icon::menu::MenuItem::new("Show Remote", true, None);
            let exit = tray_icon::menu::MenuItem::new("Quit", true, None);
            let _ = menu.append_items(&[&open, &exit]);
            let open_id = open.id().clone();
            let exit_id = exit.id().clone();
            let (s, q, ctx) = (show.clone(), quit.clone(), cc.egui_ctx.clone());
            tray_icon::menu::MenuEvent::set_event_handler(Some(move |e: tray_icon::menu::MenuEvent| {
                if e.id == open_id {
                    s.store(true, Ordering::SeqCst);
                }
                if e.id == exit_id {
                    q.store(true, Ordering::SeqCst);
                }
                ctx.request_repaint();
            }));
            tray_icon::TrayIconBuilder::new()
                .with_tooltip("RGBit Remote")
                .with_menu(Box::new(menu))
                .with_icon(
                    tray_icon::Icon::from_rgba(include_bytes!("../../assets/rgbit-32.rgba").to_vec(), 32, 32)
                        .expect("embedded icon"),
                )
                .build()
                .ok()
        };
        let mut app = Self {
            cfg,
            preview,
            load_failed,
            outputs: Vec::new(),
            inputs: Vec::new(),
            rx: None,
            busy: String::new(),
            group: "Fan hub".into(),
            name: String::new(),
            code: String::new(),
            pending: None,
            status,
            edit: None,
            edit_name: String::new(),
            deleted: None,
            show,
            quit,
            _tray: tray,
        };
        if !preview {
            app.refresh(cc.egui_ctx.clone());
        }
        app
    }
    fn refresh(&mut self, ctx: egui::Context) {
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.busy = "Looking for audio devices".into();
        std::thread::spawn(move || {
            let _ = tx.send(Done::Devices(ir::output_devices(), ir::input_devices()));
            ctx.request_repaint();
        });
    }
    fn save(&mut self) {
        if self.preview {
            return;
        }
        if self.load_failed {
            self.status = "Settings could not be loaded. Original file is preserved; fix it before saving.".into();
            return;
        }
        if let Err(e) = self.cfg.save() {
            self.status = format!("Could not save: {e}");
        }
    }
    fn send(&mut self, b: Button, ctx: egui::Context) {
        if self.preview {
            return;
        }
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.busy = format!("Sending {}", b.name);
        let output = self.cfg.output.clone();
        std::thread::spawn(move || {
            let result = config::validate(&b.timings)
                .and_then(|_| ir::send(&output, &b.timings))
                .map_err(|e| e.to_string());
            let _ = tx.send(Done::Send(result));
            ctx.request_repaint();
        });
    }
    fn poll(&mut self) {
        let result = self.rx.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(result) = result {
            self.rx = None;
            self.busy.clear();
            match result {
                Done::Devices(o, i) => {
                    self.outputs = o;
                    self.inputs = i;
                }
                Done::Record(Ok(t)) => {
                    self.status = format!("Recorded {}. Save it to keep it.", ir::describe(&t));
                    self.pending = Some(t)
                }
                Done::Record(Err(e)) => self.status = e,
                Done::Send(Ok(())) => {
                    self.status = "Audio signal sent. Check the receiving device for a response.".into()
                }
                Done::Send(Err(e)) => self.status = e,
            }
        }
    }
    fn saved_buttons(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Your remotes").font(style::heading_font(19.0)));
        ui.add_space(12.0);
        if self.cfg.buttons.is_empty() {
            style::card(ui, None, |ui| {
                ui.label(RichText::new("Add your first button").font(style::heading_font(18.0)));
                ui.label(
                    "Learn from a physical remote or import a known code. Group buttons by the device they control.",
                );
                ui.add_space(10.0);
                style::hint(
                    ui,
                    "Fan hub, air conditioner, TV. Each remote keeps its own button names.",
                );
            });
        }
        let groups: std::collections::BTreeSet<_> = self.cfg.buttons.iter().map(|b| b.group.clone()).collect();
        let mut remove = None;
        for group in groups {
            ui.label(RichText::new(&group).font(style::heading_font(16.0)));
            ui.add_space(4.0);
            for (index, b) in self
                .cfg
                .buttons
                .clone()
                .into_iter()
                .enumerate()
                .filter(|(_, b)| b.group == group)
            {
                ui.push_id(index, |ui| {
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                self.rx.is_none() && !self.cfg.output.is_empty() && !self.preview,
                                egui::Button::new(&b.name).min_size(Vec2::new(150.0, 42.0)),
                            )
                            .clicked()
                        {
                            self.send(b.clone(), ui.ctx().clone());
                        }
                        if ui.small_button("Edit").clicked() {
                            self.edit = Some(index);
                            self.edit_name = b.name.clone();
                        }
                    });
                    if self.edit == Some(index) {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.edit_name)
                                    .desired_width(150.0)
                                    .char_limit(80),
                            );
                            if ui.button("Save name").clicked() {
                                let name = self.edit_name.trim();
                                if name.is_empty()
                                    || name.contains('/')
                                    || self
                                        .cfg
                                        .buttons
                                        .iter()
                                        .enumerate()
                                        .any(|(i, x)| i != index && x.group == group && x.name == name)
                                {
                                    self.status = "Use a unique button name without a slash.".into();
                                } else {
                                    self.cfg.buttons[index].name = name.into();
                                    self.edit = None;
                                    self.save();
                                }
                            }
                            if ui.button("Remove").clicked() {
                                remove = Some(index);
                            }
                            if ui.button("Cancel").clicked() {
                                self.edit = None;
                            }
                        });
                    }
                });
            }
            ui.add_space(16.0);
        }
        if let Some(i) = remove {
            self.deleted = Some(self.cfg.buttons.remove(i));
            self.edit = None;
            self.save();
        }
        if self.deleted.is_some() && ui.button("Undo removal").clicked() {
            if let Some(b) = self.deleted.take() {
                self.cfg.buttons.push(b);
                self.save();
            }
        }
    }
    fn learn(&mut self, ui: &mut egui::Ui) {
        style::card(ui, Some("Add a button"), |ui| {
            ui.label("Remote");
            ui.add(
                egui::TextEdit::singleline(&mut self.group)
                    .desired_width(ui.available_width())
                    .char_limit(80),
            );
            ui.label("Button name");
            ui.add(
                egui::TextEdit::singleline(&mut self.name)
                    .desired_width(ui.available_width())
                    .hint_text("Power, speed up, cool 24 C")
                    .char_limit(80),
            );
            ui.add_space(12.0);
            if ui
                .add_enabled(
                    self.rx.is_none() && !self.cfg.input.is_empty() && !self.preview,
                    egui::Button::new("Record for 3 seconds"),
                )
                .clicked()
            {
                let (tx, rx) = channel();
                self.rx = Some(rx);
                self.busy = "Recording. Press the remote button now".into();
                let input = self.cfg.input.clone();
                let ctx = ui.ctx().clone();
                std::thread::spawn(move || {
                    let _ = tx.send(Done::Record(
                        ir::record(&input, 3.0)
                            .and_then(|t| {
                                config::validate(&t)?;
                                Ok(t)
                            })
                            .map_err(|e| e.to_string()),
                    ));
                    ctx.request_repaint();
                });
            }
            style::hint(
                ui,
                "For learning, connect the IR LED cable to the microphone input and hold the remote close to the LEDs.",
            );
            ui.add_space(14.0);
            ui.separator();
            ui.label("Or import NEC / Pronto");
            ui.add(
                egui::TextEdit::multiline(&mut self.code)
                    .desired_width(ui.available_width())
                    .desired_rows(3)
                    .hint_text(
                        "NEC 00 FF 45 BA
Or paste a 38 kHz Pronto code",
                    )
                    .char_limit(20000),
            );
            if ui.button("Read code").clicked() {
                match config::import_code(&self.code) {
                    Ok(t) => {
                        self.status = format!("Code ready: {}", ir::describe(&t));
                        self.pending = Some(t)
                    }
                    Err(e) => self.status = e.to_string(),
                }
            }
            ui.add_space(8.0);
            if ui
                .add_enabled(
                    self.pending.is_some()
                        && !self.name.trim().is_empty()
                        && !self.group.trim().is_empty()
                        && !self.load_failed,
                    egui::Button::new(RichText::new("Save button").color(style::ON_DARK)).fill(style::ACCENT),
                )
                .clicked()
            {
                let button = Button {
                    group: self.group.trim().into(),
                    name: self.name.trim().into(),
                    timings: self.pending.clone().unwrap_or_default(),
                };
                match self.cfg.upsert(button) {
                    Ok(()) => {
                        self.pending = None;
                        self.name.clear();
                        self.save();
                        self.status = "Button saved. Move the IR cable to the selected output before sending.".into()
                    }
                    Err(e) => self.status = e.to_string(),
                }
            }
        });
    }
    fn audio(&mut self, ui: &mut egui::Ui) {
        style::card(ui, Some("IR cable & audio"), |ui| {
            style::hint(ui,"Use only the IR LED cable on the selected output. These signals are not intended for speakers or headphones.");
            let mut changed = false;
            for (output, label) in [(true, "Send through"), (false, "Record from")] {
                ui.label(label);
                let selected = if output {
                    &mut self.cfg.output
                } else {
                    &mut self.cfg.input
                };
                let list = if output { &self.outputs } else { &self.inputs };
                egui::ComboBox::from_id_salt(label)
                    .width(ui.available_width().min(520.0))
                    .selected_text(if selected.is_empty() {
                        "Choose audio device"
                    } else {
                        selected.as_str()
                    })
                    .show_ui(ui, |ui| {
                        for name in list {
                            changed |= ui.selectable_value(selected, name.clone(), name).changed();
                        }
                    });
            }
            if changed {
                self.save();
            }
            if ui
                .add_enabled(
                    self.rx.is_none() && !self.preview,
                    egui::Button::new("Refresh audio devices"),
                )
                .clicked()
            {
                self.refresh(ui.ctx().clone());
            }
            style::hint(ui,"96 kHz outputs use a 38 kHz carrier. 48 kHz outputs need two IR LEDs back-to-back. Ground is unused. Receiver response must be checked physically.");
        });
    }
}
impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.poll();
        if self.show.swap(false, Ordering::SeqCst) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if self.quit.load(Ordering::SeqCst) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if !self.preview && self._tray.is_some() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        #[cfg(feature = "shots")]
        if self.preview {
            crate::native_qa::tick(ui.ctx());
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(style::BG).inner_margin(28))
            .show(ui, |ui| {
                style::page_header(ui, "RGBit Remote", "Sound-card infrared control.");
                if self.preview {
                    ui.colored_label(style::ACCENT, "Preview mode: no audio is sent or recorded.");
                }
                if !self.busy.is_empty() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(&self.busy);
                    });
                }
                if !self.status.is_empty() {
                    ui.label(RichText::new(&self.status).color(style::ACCENT));
                }
                ui.add_space(12.0);
                egui::ScrollArea::vertical()
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::CollapsingHeader::new("IR cable & audio setup (choose before recording or sending)")
                            .show(ui, |ui| self.audio(ui));
                        ui.add_space(12.0);
                        if ui.available_width() >= 780.0 {
                            ui.columns(2, |columns| {
                                self.saved_buttons(&mut columns[0]);
                                self.learn(&mut columns[1]);
                            });
                        } else {
                            self.saved_buttons(ui);
                            self.learn(ui);
                        }
                    });
            });
    }
}
