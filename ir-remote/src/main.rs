#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[allow(dead_code)]
#[path = "../../src/color.rs"]
mod color;
mod config;
mod ir;
#[cfg(feature = "shots")]
#[path = "../../src/native_qa.rs"]
mod native_qa;
#[allow(dead_code)]
#[path = "../../src/style.rs"]
mod style;
mod ui;
#[path = "../../src/windowing.rs"]
mod windowing;

fn log_line(message: &str) {
    use std::io::Write;
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(config::Config::path().with_file_name("ir.log"))
    {
        let _ = writeln!(file, "{message}");
    }
}

fn cli(args: &[String]) -> anyhow::Result<bool> {
    match args.get(1).map(String::as_str) {
        Some("devices") => println!("{}",serde_json::json!({"outputs":ir::output_devices(),"inputs":ir::input_devices()})),
        Some("output-info") => println!("{}",ir::output_info(args.get(2).ok_or_else(||anyhow::anyhow!("Usage: rgbit-ir output-info DEVICE"))?)?),
        Some("list") => {
            let cfg=config::Config::load()?;
            println!("{}",serde_json::to_string_pretty(&cfg.buttons)?);
        }
        Some("validate") => {
            let text=args.get(2).ok_or_else(||anyhow::anyhow!("Usage: rgbit-ir validate CODE"))?;
            let timings=config::import_code(text)?;
            println!("{}",serde_json::json!({"pulses":timings.len(),"duration_us":timings.iter().map(|t|*t as u64).sum::<u64>(),"timings":timings}));
        }
        Some("send") => {
            let name=args.get(2).ok_or_else(||anyhow::anyhow!("Usage: rgbit-ir send Remote/Button [--dry-run]"))?;
            let cfg=config::Config::load()?;
            let button=cfg.find(name)?;
            config::validate(&button.timings)?;
            if args.iter().any(|a|a=="--dry-run") {
                println!("{}",serde_json::json!({"remote":button.group,"button":button.name,"pulses":button.timings.len(),"audio_sent":false}));
            } else {
                anyhow::ensure!(!cfg.output.is_empty(),"Select the IR cable's audio output in RGBit Remote first");
                ir::send(&cfg.output,&button.timings)?;
                println!("Audio signal sent; receiver response is not observable by this app.");
            }
        }
        Some("--help")|Some("-h")=>println!("RGBit Remote\n  list\n  validate CODE\n  send Remote/Button [--dry-run]\nNo arguments opens the app. No administrator privileges required."),
        _=>return Ok(false),
    }
    Ok(true)
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    match cli(&args) {
        Ok(true) => return,
        Err(e) => {
            log_line(&format!("{e:#}"));
            eprintln!("{e:#}");
            std::process::exit(1)
        }
        _ => {}
    }
    let preview = args.iter().any(|a| a == "--preview");
    #[cfg(feature = "shots")]
    native_qa::prepare(preview);
    let viewport = windowing::viewport([960.0, 720.0])
        .with_title("RGBit Remote")
        .with_icon(eframe::egui::IconData {
            rgba: include_bytes!("../../assets/rgbit-64.rgba").to_vec(),
            width: 64,
            height: 64,
        });
    let viewport = if preview {
        let size = args
            .iter()
            .find_map(|a| a.strip_prefix("--size="))
            .and_then(|s| s.split_once('x'))
            .and_then(|(w, h)| Some([w.parse::<f32>().ok()?, h.parse::<f32>().ok()?]))
            .unwrap_or([1000.0, 760.0]);
        viewport
            .with_inner_size(size)
            .with_position([-4000.0, 100.0])
            .with_active(false)
    } else {
        viewport
    };
    if let Err(e) = eframe::run_native(
        "RGBit Remote",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(move |cc| Ok(Box::new(ui::App::new(cc, preview)))),
    ) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
