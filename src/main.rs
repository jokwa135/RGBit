#![windows_subsystem = "windows"]

mod bus;
mod color;
mod config;
mod detect;
mod devices;
mod engine;
mod fans;
mod ir;
mod ir_ui;
mod style;
mod ui;

fn main() {
    // 1 ms timer resolution: SMBus transfers through PawnIO sleep while waiting, and with
    // the default 15.6 ms tick device detection takes ~30 s instead of ~2 s.
    unsafe { windows_sys::Win32::Media::timeBeginPeriod(1) };
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--detect") {
        // Self-test: write what was found next to the exe.
        let d = detect::detect_all();
        let mut out = d.log.join("\n");
        for dev in &d.devices {
            out.push_str(&format!("\n- {} [{}] zones: ", dev.name(), dev.id()));
            for z in dev.zones() {
                out.push_str(&format!("{}x{} ", z.name, z.leds));
            }
        }
        out.push('\n');
        out.push_str(&fans::probe_text());
        let _ = std::fs::write(bus::pawnio::app_dir().join("detect.txt"), out);
        return;
    }

    // Only one copy: a second launch just exits (the first one is in the tray).
    // `--preview`: fake devices for UI screenshots, can run next to the real app.
    let preview = args.iter().any(|a| a == "--preview");
    let _single = if preview { None } else { single_instance() };
    if _single.is_none() && !preview {
        return;
    }

    let hidden = !preview && (args.iter().any(|a| a == "--tray") || config::Config::load().start_minimized);
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("RGBit")
        .with_inner_size([1000.0, 720.0])
        .with_min_inner_size([760.0, 520.0])
        .with_visible(!hidden);
    if preview {
        // Off-screen so preview screenshots never cover the user's windows.
        viewport = viewport.with_position([-4000.0, 100.0]).with_active(false).with_inner_size([1000.0, 1200.0]);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    let _ = eframe::run_native("RGBit", options, Box::new(|cc| Ok(Box::new(ui::App::new(cc)))));
}

fn single_instance() -> Option<windows_sys::Win32::Foundation::HANDLE> {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexA;
    let h = unsafe { CreateMutexA(std::ptr::null(), 1, b"Local\\rgbit-single-instance\0".as_ptr()) };
    if h.is_null() || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        None
    } else {
        Some(h)
    }
}
