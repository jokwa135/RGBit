//! "Fan hub (IR)" tab: record the hub remote's buttons and replay them.

use crate::config::Config;
use crate::ir::{self, IrButton};
use eframe::egui;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct IrPanel {
    outputs: Vec<String>,
    inputs: Vec<String>,
    new_name: String,
    busy: Arc<Mutex<Option<String>>>,
    status: Arc<Mutex<String>>,
    recorded: Arc<Mutex<Option<Vec<u32>>>>,
    refreshed: bool,
    /// Filled by a background thread: audio device lists can take seconds (and must
    /// not run on the UI thread, which uses a different COM apartment).
    lists: Arc<Mutex<Option<(Vec<String>, Vec<String>)>>>,
    /// Output device name -> description, computed in the background too.
    info: Arc<Mutex<Option<(String, Result<String, String>)>>>,
    info_for: String,
}

impl IrPanel {
    fn refresh(&mut self, ctx: &egui::Context) {
        self.refreshed = true;
        let (lists, ctx) = (self.lists.clone(), ctx.clone());
        std::thread::spawn(move || {
            *lists.lock().unwrap() = Some((ir::output_devices(), ir::input_devices()));
            ctx.request_repaint();
        });
    }

    fn update_info(&mut self, ctx: &egui::Context, output: &str) {
        if output.is_empty() || self.info_for == output {
            return;
        }
        self.info_for = output.to_string();
        *self.info.lock().unwrap() = None;
        let (info, ctx, name) = (self.info.clone(), ctx.clone(), output.to_string());
        std::thread::spawn(move || {
            let r = ir::output_info(&name).map_err(|e| e.to_string());
            *info.lock().unwrap() = Some((name, r));
            ctx.request_repaint();
        });
    }

    fn run(&self, what: &str, ctx: &egui::Context, job: impl FnOnce() -> Result<String, String> + Send + 'static) {
        if self.busy.lock().unwrap().is_some() {
            return;
        }
        *self.busy.lock().unwrap() = Some(what.to_string());
        let (busy, status, ctx) = (self.busy.clone(), self.status.clone(), ctx.clone());
        std::thread::spawn(move || {
            let msg = match job() {
                Ok(m) => m,
                Err(e) => format!("⚠ {e}"),
            };
            *status.lock().unwrap() = msg;
            *busy.lock().unwrap() = None;
            ctx.request_repaint();
        });
    }

    /// Press a saved button (used by "Lights off").
    pub fn press(cfg: &Config, name: &str) {
        if let Some(b) = cfg.ir_buttons.iter().find(|b| b.name == name).cloned() {
            let dev = cfg.ir_output.clone();
            std::thread::spawn(move || {
                if let Err(e) = ir::send(&dev, &b.timings) {
                    crate::engine::log_line(&format!("IR send failed: {e}"));
                }
            });
        }
    }

    /// Returns true when the config changed.
    pub fn ui(&mut self, ui: &mut egui::Ui, cfg: &mut Config) -> bool {
        let ctx = ui.ctx().clone();
        if !self.refreshed {
            self.refresh(&ctx);
        }
        if let Some((o, i)) = self.lists.lock().unwrap().take() {
            self.outputs = o;
            self.inputs = i;
        }
        let out_name = cfg.ir_output.clone();
        self.update_info(&ctx, &out_name);
        let mut changed = false;
        ui.label("An IR LED on an old headphone cable turns the PC into the hub's remote. Wiring: LED + leg to Left, − leg to Right (ground unused).");
        ui.add_space(6.0);

        crate::style::row(ui, "Send through", |ui| {
            egui::ComboBox::from_id_salt("ir-out")
                .selected_text(if cfg.ir_output.is_empty() { "choose output…" } else { &cfg.ir_output })
                .width(320.0)
                .show_ui(ui, |ui| {
                    for o in &self.outputs {
                        changed |= ui.selectable_value(&mut cfg.ir_output, o.clone(), o).changed();
                    }
                });
        });
        crate::style::row(ui, "Record from", |ui| {
            egui::ComboBox::from_id_salt("ir-in")
                .selected_text(if cfg.ir_input.is_empty() { "choose input…" } else { &cfg.ir_input })
                .width(320.0)
                .show_ui(ui, |ui| {
                    for o in &self.inputs {
                        changed |= ui.selectable_value(&mut cfg.ir_input, o.clone(), o).changed();
                    }
                });
        });
        ui.horizontal(|ui| {
            if ui.button("Refresh device list").clicked() {
                self.refresh(&ctx);
                self.info_for.clear();
            }
            if !cfg.ir_output.is_empty() {
                match self.info.lock().unwrap().clone() {
                    Some((_, Ok(i))) => ui.weak(i),
                    Some((_, Err(e))) => ui.colored_label(crate::style::BAD, e),
                    None => ui.weak("Checking output…"),
                };
            }
        });
        ui.weak("Tip: with 5.1 speakers enabled, the app sends on the rear pair (black jack), so your speaker on the green jack is unaffected.");

        let busy = self.busy.lock().unwrap().clone();
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if let Some(b) = &busy {
                ui.spinner();
                ui.label(b);
            } else {
                ui.label(self.status.lock().unwrap().clone());
            }
        });

        ui.add_space(8.0);
        ui.separator();
        ui.label(egui::RichText::new("1. Check the LED").font(crate::style::heading_font(15.5)).color(egui::Color32::WHITE));
        ui.horizontal(|ui| {
            let out = cfg.ir_output.clone();
            if ui.add_enabled(busy.is_none() && !out.is_empty(), egui::Button::new("Light the LED for 3 s")).clicked() {
                self.run("LED on for 3 seconds: look at it through your phone camera…", &ctx, move || {
                    ir::test_carrier(&out, 3.0).map(|_| "Done. Did it glow purple on the phone camera?".to_string()).map_err(|e| e.to_string())
                });
            }
        });

        ui.add_space(8.0);
        ui.label(egui::RichText::new("2. Record a remote button").font(crate::style::heading_font(15.5)).color(egui::Color32::WHITE));
        ui.label("Plug the LED into the mic jack, hold the remote against the LED, click Record, then press the button once (tap, don't hold). Works for the fan hub and AC remotes: for an AC, set the remote to the state you want (e.g. Cool 24 °C) and record it as one preset.");
        ui.horizontal(|ui| {
            ui.label("Name");
            ui.text_edit_singleline(&mut self.new_name);
            let inp = cfg.ir_input.clone();
            if ui.add_enabled(busy.is_none() && !inp.is_empty(), egui::Button::new("Record (3 s)")).clicked() {
                let rec = self.recorded.clone();
                self.run("Recording: press the remote button now…", &ctx, move || {
                    let t = ir::record(&inp, 3.0).map_err(|e| e.to_string())?;
                    let d = ir::describe(&t);
                    *rec.lock().unwrap() = Some(t);
                    Ok(format!("Got it: {d}. Click Save to keep it."))
                });
            }
            let has = self.recorded.lock().unwrap().is_some();
            if ui.add_enabled(has && !self.new_name.trim().is_empty(), egui::Button::new("Save")).clicked() {
                if let Some(t) = self.recorded.lock().unwrap().take() {
                    let name = self.new_name.trim().to_string();
                    cfg.ir_buttons.retain(|b| b.name != name);
                    cfg.ir_buttons.push(IrButton { name, timings: t });
                    self.new_name.clear();
                    changed = true;
                }
            }
        });

        ui.add_space(8.0);
        ui.label(egui::RichText::new("3. Your hub buttons").font(crate::style::heading_font(15.5)).color(egui::Color32::WHITE));
        if cfg.ir_buttons.is_empty() {
            ui.weak("None yet. Move the plug to the output jack after recording.");
        }
        let mut delete = None;
        for (i, b) in cfg.ir_buttons.iter().enumerate() {
            ui.horizontal(|ui| {
                let out = cfg.ir_output.clone();
                let t = b.timings.clone();
                let name = b.name.clone();
                if ui.add_enabled(busy.is_none() && !out.is_empty(), egui::Button::new(format!("▶ {}", b.name))).clicked() {
                    self.run(&format!("Sending {name}…"), &ctx, move || {
                        ir::send(&out, &t).map(|_| format!("Sent {name}.")).map_err(|e| e.to_string())
                    });
                }
                ui.weak(ir::describe(&b.timings));
                if ui.small_button("Delete").clicked() {
                    delete = Some(i);
                }
            });
        }
        if let Some(i) = delete {
            cfg.ir_buttons.remove(i);
            changed = true;
        }

        if !cfg.ir_buttons.is_empty() {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Press with \"Lights off\":");
                let sel = cfg.ir_off_button.clone().unwrap_or_else(|| "nothing".into());
                egui::ComboBox::from_id_salt("ir-off").selected_text(sel).show_ui(ui, |ui| {
                    changed |= ui.selectable_value(&mut cfg.ir_off_button, None, "nothing").changed();
                    for b in &cfg.ir_buttons {
                        changed |= ui.selectable_value(&mut cfg.ir_off_button, Some(b.name.clone()), &b.name).changed();
                    }
                });
            });
        }
        changed
    }
}
