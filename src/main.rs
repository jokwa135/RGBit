#![recursion_limit = "256"]
#![windows_subsystem = "windows"]

mod bus;
mod color;
mod config;
mod detect;
mod devices;
mod discover;
mod engine;
mod fans;
mod hotplug;
mod isleit;
mod live_lighting;
mod launcher;
mod macro_runner;
mod mouse_thumb;

#[cfg(feature = "shots")]
mod native_qa;
mod style;
mod tray;
mod ui;
mod user_images;
mod webui;
mod windowing;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--mouse-thumb-f13") {
        let single = single_instance();
        std::process::exit(mouse_thumb::dispatch(&args[2..], single.is_some()));
    }
    // 1 ms timer resolution: SMBus transfers through PawnIO sleep while waiting, and with
    // the default 15.6 ms tick device detection takes ~30 s instead of ~2 s.
    unsafe { windows_sys::Win32::Media::timeBeginPeriod(1) };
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
    #[cfg(feature = "shots")]
    native_qa::prepare(preview);
    let _single = if preview { None } else { single_instance() };
    if _single.is_none() && !preview {
        tray::notify_existing_instance();
        return;
    }

    if !args.iter().any(|a| a == "--egui") && std::env::var_os("EFRAME_SCREENSHOT_TO").is_none() {
        webui::run(&args);
        return;
    }

    let hidden = !preview && (args.iter().any(|a| a == "--tray") || config::Config::load().start_minimized);
    let mut viewport = windowing::viewport([1040.0, 720.0])
        .with_title("RGBit")
        .with_icon(eframe::egui::IconData {
            rgba: include_bytes!("../assets/rgbit-64.rgba").to_vec(),
            width: 64,
            height: 64,
        })
        .with_visible(!hidden);
    if preview {
        // Off-screen so preview screenshots never cover the user's windows.
        let size = args
            .iter()
            .find_map(|a| a.strip_prefix("--size="))
            .and_then(|s| s.split_once('x'))
            .and_then(|(w, h)| Some([w.parse::<f32>().ok()?, h.parse::<f32>().ok()?]))
            .unwrap_or([1200.0, 800.0]);
        viewport = viewport.with_active(false);
        if !args.iter().any(|a| a == "--window-check") {
            viewport = viewport.with_position([-4000.0, 100.0]).with_inner_size(size);
        }
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let _ = eframe::run_native("RGBit", options, Box::new(|cc| Ok(Box::new(ui::App::new(cc)))));
}

fn single_instance() -> Option<windows_sys::Win32::Foundation::HANDLE> {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexA;
    let h = unsafe { CreateMutexA(std::ptr::null(), 1, c"Local\\rgbit-single-instance".as_ptr().cast()) };
    if h.is_null() || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        None
    } else {
        Some(h)
    }
}
