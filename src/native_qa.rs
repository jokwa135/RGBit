//! Screenshot QA waits for real layout and scaling to settle, instead of frame 2.
use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};
static REQUESTED: AtomicBool = AtomicBool::new(false);

pub fn prepare(preview: bool) {
    if preview {
        if let Some(path) = std::env::var_os("EFRAME_SCREENSHOT_TO") {
            std::env::set_var("RGBIT_QA_SCREENSHOT_TO", path);
            std::env::remove_var("EFRAME_SCREENSHOT_TO");
        }
    }
}

pub fn tick(ctx: &egui::Context) {
    let Some(path) = std::env::var_os("RGBIT_QA_SCREENSHOT_TO") else {
        return;
    };
    if ctx.cumulative_frame_nr() >= 10 && !REQUESTED.swap(true, Ordering::SeqCst) {
        ctx.request_screenshot(move |image| {
            let bytes: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
            match image::save_buffer(
                std::path::Path::new(&path),
                &bytes,
                image.size[0] as u32,
                image.size[1] as u32,
                image::ColorType::Rgba8,
            ) {
                Ok(()) => std::process::exit(0),
                Err(e) => {
                    eprintln!("Native screenshot could not be saved: {e}");
                    std::process::exit(1);
                }
            }
        });
    }
    ctx.request_repaint();
}
