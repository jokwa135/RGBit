//! Native Windows WebView2 commercial UI host (wry + tao).
//! 100% offline: serves embedded HTML/CSS/JS, GoldmanUI font, and static hardware
//! SVG/PNG assets over an in-process custom protocol (`rgbit`) with zero open ports and
//! zero background vendor services or internet access.

use crate::color::{Gain, Rgb};
use crate::config::{Config, CustomDeviceSpec, CustomProtocol, DeviceSettings, Lighting, SavedMacro};
use crate::devices::ble_strip::BleVariant;
use crate::devices::peripheral::{Action, MacroStep, NativeLighting, Snapshot};
use crate::devices::{falchion, ColourOrder, DeviceCapabilities, DeviceKind, Effect, Transport};
use crate::discover::DiscoveryReport;
use crate::engine::{BoardLighting, Cmd, DeviceInfo, Engine, HeaderLighting};
use crate::fans::{
    aggressive_curve, default_curve, gpu_curve_aggressive, gpu_curve_balanced, min_duty, FanMode,
    FanPanel,
};
use crate::isleit::{hex_accent, IsleItBridge, WidgetState};
use crate::launcher::Launcher;
use crate::live_lighting::{LiveInput, Mode as LiveMode};
use crate::macro_runner::{hid_trigger_for_slot, MacroRunner};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Icon as WindowIcon, WindowBuilder};
use wry::{http::Response, WebContext, WebView, WebViewBuilder};

const TASK_NAME: &str = "RGBit";

#[derive(Debug)]
enum UserEvent {
    Ipc(String),
    EngineReady,
    FanTick,
    PeripheralDone {
        id: String,
        result: Result<Snapshot, String>,
    },
    ScanDone(DiscoveryReport),
    RescanDone(Vec<String>),
    HotPlug(crate::hotplug::HotPlugDiff),
    ExportReady(String),
    TrayShow,
    TrayOff,
    TrayQuit,
    Notice(String),
}

trait HiddenWindow {
    fn creation_flags_hidden(&mut self) -> &mut Self;
}
impl HiddenWindow for std::process::Command {
    fn creation_flags_hidden(&mut self) -> &mut Self {
        use std::os::windows::process::CommandExt;
        self.creation_flags(0x0800_0000)
    }
}

fn task_exists() -> bool {
    std::process::Command::new("schtasks")
        .args(["/Query", "/TN", TASK_NAME])
        .creation_flags_hidden()
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn window_icon_image() -> Option<WindowIcon> {
    WindowIcon::from_rgba(include_bytes!("../assets/rgbit-64.rgba").to_vec(), 64, 64).ok()
}

/// Configure Windows 10/11 frameless DWM rounded corners, crisp border, and native drop shadow.
fn apply_window_theme(hwnd: isize, dark: bool) {
    #[repr(C)]
    struct Margins {
        left: i32,
        right: i32,
        top: i32,
        bottom: i32,
    }
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: isize,
            attr: u32,
            pv_attr: *const std::ffi::c_void,
            cb_attr: u32,
        ) -> i32;
        fn DwmExtendFrameIntoClientArea(hwnd: isize, margins: *const Margins) -> i32;
    }
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWCP_ROUND: u32 = 2;
    let dark_val: i32 = if dark { 1 } else { 0 };
    let corner: u32 = DWMWCP_ROUND;
    // COLORREF 0x00BBGGRR: pure neutral carbon border #262626 dark, #D4D4D4 light
    let border: u32 = if dark { 0x0026_2626 } else { 0x00D4_D4D4 };
    let margins = Margins {
        left: 0,
        right: 0,
        top: 0,
        bottom: 1,
    };
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark_val as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&border as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
    }
}

fn serve_asset(path: &str) -> (&'static [u8], &'static str) {
    let clean = path.split('?').next().unwrap_or(path);
    match clean {
        "" | "/" | "/index.html" => (include_bytes!("../assets/webui/index.html"), "text/html; charset=utf-8"),
        "/style.css" => (include_bytes!("../assets/webui/style.css"), "text/css; charset=utf-8"),
        "/app.js" => (include_bytes!("../assets/webui/app.js"), "application/javascript; charset=utf-8"),
        "/fonts/GoldmanUI-Regular.ttf" => (include_bytes!("../assets/fonts/GoldmanUI-Regular.ttf"), "font/ttf"),
        "/rgbit.png" => (include_bytes!("../assets/rgbit.png"), "image/png"),
        "/rgbit-mark.png" => (include_bytes!("../assets/rgbit-mark.png"), "image/png"),
        "/asus/logo_rog.png" => (include_bytes!("../assets/asus/logo_rog.png"), "image/png"),
        "/asus/logo_tuf.png" => (include_bytes!("../assets/asus/logo_tuf.png"), "image/png"),
        "/asus/logo_asus.png" => (include_bytes!("../assets/asus/logo_asus.png"), "image/png"),
        "/asus/rtx3060_card.png" => (include_bytes!("../assets/asus/rtx3060_card.png"), "image/png"),
        "/asus/rtx3060_leds_mask.png" => (include_bytes!("../assets/asus/rtx3060_leds_mask.png"), "image/png"),
        "/asus/falchion_base.png" => (include_bytes!("../assets/asus/falchion_base.png"), "image/png"),
        "/asus/falchion_leds_mask.png" => (include_bytes!("../assets/asus/falchion_leds_mask.png"), "image/png"),
        "/asus/gladius_base.png" => (include_bytes!("../assets/asus/gladius_base.png"), "image/png"),
        "/asus/gladius_leds_mask.png" => (include_bytes!("../assets/asus/gladius_leds_mask.png"), "image/png"),
        "/asus/b450f_base.png" => (include_bytes!("../assets/asus/b450f_base.png"), "image/png"),
        "/asus/b450f_leds_mask.png" => (include_bytes!("../assets/asus/b450f_leds_mask.png"), "image/png"),
        "/asus/tridentz_card.png" => (include_bytes!("../assets/asus/tridentz_card.png"), "image/png"),
        "/asus/tridentz_leds_mask.png" => (include_bytes!("../assets/asus/tridentz_leds_mask.png"), "image/png"),
        "/asus/light_strip_card.png" => (include_bytes!("../assets/asus/light_strip_card.png"), "image/png"),
        "/asus/light_strip_leds_mask.png" => (include_bytes!("../assets/asus/light_strip_leds_mask.png"), "image/png"),
        "/asus/tuf_h3_card.png" => (include_bytes!("../assets/asus/tuf_h3_card.png"), "image/png"),
        "/asus/rgb_header.svg" => (include_bytes!("../assets/asus/rgb_header.svg"), "image/svg+xml"),
        "/asus/gladius_top.svg" => (include_bytes!("../assets/asus/gladius_top.svg"), "image/svg+xml"),
        "/asus/gladius_side.svg" => (include_bytes!("../assets/asus/gladius_side.svg"), "image/svg+xml"),
        "/asus/gladius_leftbutton_h.svg" => (include_bytes!("../assets/asus/gladius_leftbutton_h.svg"), "image/svg+xml"),
        "/asus/gladius_leftbutton_p.svg" => (include_bytes!("../assets/asus/gladius_leftbutton_p.svg"), "image/svg+xml"),
        "/asus/gladius_rightbutton_h.svg" => (include_bytes!("../assets/asus/gladius_rightbutton_h.svg"), "image/svg+xml"),
        "/asus/gladius_rightbutton_p.svg" => (include_bytes!("../assets/asus/gladius_rightbutton_p.svg"), "image/svg+xml"),
        "/asus/gladius_scrollup_h.svg" => (include_bytes!("../assets/asus/gladius_scrollup_h.svg"), "image/svg+xml"),
        "/asus/gladius_scrollup_p.svg" => (include_bytes!("../assets/asus/gladius_scrollup_p.svg"), "image/svg+xml"),
        "/asus/gladius_scrollclick_h.svg" => (include_bytes!("../assets/asus/gladius_scrollclick_h.svg"), "image/svg+xml"),
        "/asus/gladius_scrollclick_p.svg" => (include_bytes!("../assets/asus/gladius_scrollclick_p.svg"), "image/svg+xml"),
        "/asus/gladius_scrolldown_h.svg" => (include_bytes!("../assets/asus/gladius_scrolldown_h.svg"), "image/svg+xml"),
        "/asus/gladius_scrolldown_p.svg" => (include_bytes!("../assets/asus/gladius_scrolldown_p.svg"), "image/svg+xml"),
        "/asus/gladius_dpiswitch_h.svg" => (include_bytes!("../assets/asus/gladius_dpiswitch_h.svg"), "image/svg+xml"),
        "/asus/gladius_dpiswitch_p.svg" => (include_bytes!("../assets/asus/gladius_dpiswitch_p.svg"), "image/svg+xml"),
        "/asus/gladius_backward_h.svg" => (include_bytes!("../assets/asus/gladius_backward_h.svg"), "image/svg+xml"),
        "/asus/gladius_backward_p.svg" => (include_bytes!("../assets/asus/gladius_backward_p.svg"), "image/svg+xml"),
        "/asus/gladius_forward_h.svg" => (include_bytes!("../assets/asus/gladius_forward_h.svg"), "image/svg+xml"),
        "/asus/gladius_forward_p.svg" => (include_bytes!("../assets/asus/gladius_forward_p.svg"), "image/svg+xml"),
        "/asus/icn_headset.svg" => (include_bytes!("../assets/asus/icn_headset.svg"), "image/svg+xml"),
        "/asus/icn_key.svg" => (include_bytes!("../assets/asus/icn_key.svg"), "image/svg+xml"),
        "/asus/icn_macro.svg" => (include_bytes!("../assets/asus/icn_macro.svg"), "image/svg+xml"),
        "/asus/icn_mouse.svg" => (include_bytes!("../assets/asus/icn_mouse.svg"), "image/svg+xml"),
        "/asus/icn_shortcut.svg" => (include_bytes!("../assets/asus/icn_shortcut.svg"), "image/svg+xml"),
        "/asus/icn_media.svg" => (include_bytes!("../assets/asus/icn_media.svg"), "image/svg+xml"),
        "/asus/icn_disable.svg" => (include_bytes!("../assets/asus/icn_disable.svg"), "image/svg+xml"),
        "/asus/icn_default.svg" => (include_bytes!("../assets/asus/icn_default.svg"), "image/svg+xml"),
        "/asus/fx_aurasync.svg" => (include_bytes!("../assets/asus/fx_aurasync.svg"), "image/svg+xml"),
        "/asus/fx_static.svg" => (include_bytes!("../assets/asus/fx_static.svg"), "image/svg+xml"),
        "/asus/fx_breathing.svg" => (include_bytes!("../assets/asus/fx_breathing.svg"), "image/svg+xml"),
        "/asus/fx_strobing.svg" => (include_bytes!("../assets/asus/fx_strobing.svg"), "image/svg+xml"),
        "/asus/fx_colorcycle.svg" => (include_bytes!("../assets/asus/fx_colorcycle.svg"), "image/svg+xml"),
        "/asus/fx_rainbow.svg" => (include_bytes!("../assets/asus/fx_rainbow.svg"), "image/svg+xml"),
        "/asus/fx_starrynight.svg" => (include_bytes!("../assets/asus/fx_starrynight.svg"), "image/svg+xml"),
        "/asus/fx_comet.svg" => (include_bytes!("../assets/asus/fx_comet.svg"), "image/svg+xml"),
        "/asus/fx_flashanddash.svg" => (include_bytes!("../assets/asus/fx_flashanddash.svg"), "image/svg+xml"),
        "/asus/fx_music.svg" => (include_bytes!("../assets/asus/fx_music.svg"), "image/svg+xml"),
        "/asus/fx_battery.svg" => (include_bytes!("../assets/asus/fx_battery.svg"), "image/svg+xml"),
        "/asus/fx_cyberpunk.svg" => (include_bytes!("../assets/asus/fx_cyberpunk.svg"), "image/svg+xml"),
        "/asus/fx_interstellar.svg" => (include_bytes!("../assets/asus/fx_interstellar.svg"), "image/svg+xml"),
        "/asus/fx_sunset.svg" => (include_bytes!("../assets/asus/fx_sunset.svg"), "image/svg+xml"),
        "/asus/fx_haze.svg" => (include_bytes!("../assets/asus/fx_haze.svg"), "image/svg+xml"),
        "/asus/fx_matrix.svg" => (include_bytes!("../assets/asus/fx_matrix.svg"), "image/svg+xml"),
        "/asus/fx_ripple.svg" => (include_bytes!("../assets/asus/fx_ripple.svg"), "image/svg+xml"),
        "/asus/fx_reactive.svg" => (include_bytes!("../assets/asus/fx_reactive.svg"), "image/svg+xml"),
        _ => (b"Not found", "text/plain"),
    }
}

struct HostState {
    preview: bool,
    cfg: Config,
    engine: Arc<Mutex<Option<Engine>>>,
    devices: Vec<DeviceInfo>,
    log: Vec<String>,
    started: bool,
    lights_enabled: bool,
    white_test: bool,
    autostart: bool,
    keys: Vec<falchion::Key>,
    fans: FanPanel,
    snapshots: BTreeMap<String, Snapshot>,
    previous_bindings: BTreeMap<String, (u8, [u16; 8])>,
    live: Option<LiveInput>,
    live_mode: LiveMode,
    last_live_frame: Option<Instant>,
    launcher: Option<Launcher>,
    macro_runner: Option<MacroRunner>,
    isleit: Option<IsleItBridge>,
    notice: String,
    toast: String,
    toast_seq: u64,
    scanning: bool,
    discovery: DiscoveryReport,
    initial_nav: Option<String>,
    initial_subtab: Option<String>,
    initial_view: Option<String>,
}

impl HostState {
    fn new(args: &[String], proxy: EventLoopProxy<UserEvent>) -> Self {
        let preview = args.iter().any(|a| a == "--preview");
        let mut cfg = Config::load();
        if let Some(theme) = args.iter().find_map(|a| a.strip_prefix("--theme=")) {
            cfg.dark_mode = theme != "light";
        }
        if let Some(b) = args.iter().find_map(|a| a.strip_prefix("--brands=")) {
            cfg.show_brands = b != "off" && b != "false";
        }
        if let Some(v) = args.iter().find_map(|a| a.strip_prefix("--visuals=")) {
            cfg.show_peripheral_visuals = v != "off" && v != "false";
        }

        let engine = Arc::new(Mutex::new(if preview { Some(Engine::preview()) } else { None }));
        if !preview {
            let eng = engine.clone();
            let p = proxy.clone();
            let custom = cfg.custom_devices.clone();
            std::thread::spawn(move || {
                let e = Engine::start_with_custom(&custom);
                *eng.lock().unwrap() = Some(e);
                let _ = p.send_event(UserEvent::EngineReady);
            });
        }

        let mut fans = if preview {
            FanPanel::preview()
        } else {
            FanPanel::default()
        };
        if !preview {
            let p = proxy.clone();
            fans.start_with_wake(
                Box::new(move || {
                    let _ = p.send_event(UserEvent::FanTick);
                }),
                &cfg.fan_modes,
                &cfg.gpu_fan_modes,
            );
        } else {
            cfg.fan_modes
                .entry(0)
                .or_insert_with(|| FanMode::Curve(aggressive_curve(0)));
            cfg.gpu_fan_modes
                .entry(1)
                .or_insert_with(|| FanMode::Curve(crate::fans::gpu_curve_balanced()));
        }

        let mut snapshots = BTreeMap::new();
        let mut devices = Vec::new();
        let mut log = Vec::new();
        let started = preview;
        if preview {
            if let Some(ref e) = *engine.lock().unwrap() {
                devices = e.devices();
                log = e.log.clone();
            }
            for d in &devices {
                match d.kind {
                    DeviceKind::Keyboard => {
                        snapshots.insert(
                            d.id.clone(),
                            Snapshot {
                                profile: Some(0),
                                profile_total: Some(6),
                                current_effect: Some(0),
                                ..Default::default()
                            },
                        );
                    }
                    DeviceKind::Mouse => {
                        snapshots.insert(
                            d.id.clone(),
                            Snapshot {
                                profile: Some(0),
                                dpi_stage: Some(2),
                                dpi: Some([400, 800, 1600, 3200]),
                                polling: Some(3),
                                debounce: Some(2),
                                angle: Some(false),
                                lift_off: Some(0),
                                battery: Some(84),
                                charging: Some(false),
                                sleep: Some(3),
                                warning: Some(20),
                                bindings: Some([0x1f0, 0x1f1, 0x1f2, 0x1e4, 0x1e5, 0x1e6, 0x1e8, 0x1e9]),
                                ..Default::default()
                            },
                        );
                    }
                    DeviceKind::Headset => {
                        snapshots.insert(
                            d.id.clone(),
                            Snapshot {
                                battery: Some(78),
                                charging: Some(false),
                                notes: vec!["2.4 GHz wireless link active".into()],
                                ..Default::default()
                            },
                        );
                    }
                    _ => {}
                }
            }
        }

        let initial_nav = args.iter().find_map(|a| a.strip_prefix("--nav=")).map(String::from);
        let initial_subtab = args.iter().find_map(|a| a.strip_prefix("--sub=")).map(String::from);
        let initial_view = args.iter().find_map(|a| a.strip_prefix("--view=")).map(String::from);

        if preview && cfg.macros.is_empty() {
            cfg.macros = vec![
                SavedMacro {
                    id: "macro-snip".into(),
                    name: "Quick Snip (Win+Shift+S)".into(),
                    steps: vec![
                        MacroStep { key: 0x3b, press: true, delay_ms: 15 },
                        MacroStep { key: 0x2c, press: true, delay_ms: 15 },
                        MacroStep { key: 0x20, press: true, delay_ms: 25 },
                        MacroStep { key: 0x20, press: false, delay_ms: 15 },
                        MacroStep { key: 0x2c, press: false, delay_ms: 15 },
                        MacroStep { key: 0x3b, press: false, delay_ms: 0 },
                    ],
                },
                SavedMacro {
                    id: "macro-gg".into(),
                    name: "Chat GG".into(),
                    steps: vec![
                        MacroStep { key: 0x2b, press: true, delay_ms: 20 },
                        MacroStep { key: 0x2b, press: false, delay_ms: 40 },
                        MacroStep { key: 0x23, press: true, delay_ms: 20 },
                        MacroStep { key: 0x23, press: false, delay_ms: 20 },
                        MacroStep { key: 0x23, press: true, delay_ms: 20 },
                        MacroStep { key: 0x23, press: false, delay_ms: 30 },
                        MacroStep { key: 0x2b, press: true, delay_ms: 20 },
                        MacroStep { key: 0x2b, press: false, delay_ms: 0 },
                    ],
                },
            ];
            cfg.mouse_macro_binds.insert(4, "macro-snip".into());
            cfg.keyboard_key_labels.insert(0x4b, "Macro: Quick Snip".into());
            cfg.keyboard_key_labels.insert(0x55, "Vol Up".into());
        }

        let macro_runner = if preview {
            None
        } else {
            MacroRunner::start(&cfg.mouse_macro_binds, &cfg.macros)
        };
        let isleit = if preview {
            None
        } else {
            let c = cfg.profile().global.effect.still_color();
            let accent = if c == Rgb::BLACK {
                "#E6002E".to_string()
            } else {
                hex_accent(c.r, c.g, c.b)
            };
            IsleItBridge::start(accent)
        };
        let discovery = if preview {
            crate::discover::preview_report()
        } else {
            DiscoveryReport::default()
        };
        let notice = cfg.load_error.clone().unwrap_or_default();
        Self {
            preview,
            cfg,
            engine,
            devices,
            log,
            started,
            lights_enabled: true,
            white_test: false,
            autostart: !preview && task_exists(),
            keys: falchion::layout(),
            fans,
            snapshots,
            previous_bindings: BTreeMap::new(),
            live: None,
            live_mode: LiveMode::AudioPulse,
            last_live_frame: None,
            launcher: None,
            macro_runner,
            isleit,
            notice,
            toast: String::new(),
            toast_seq: 0,
            scanning: false,
            discovery,
            initial_nav,
            initial_subtab,
            initial_view,
        }
    }

    fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast = msg.into();
        self.toast_seq += 1;
    }

    fn active_accent_hex(&self) -> String {
        let c = self.cfg.profile().global.effect.still_color();
        if !self.lights_enabled || c == Rgb::BLACK {
            "#E6002E".into()
        } else {
            hex_accent(c.r, c.g, c.b)
        }
    }

    fn sync_isleit(&mut self) {
        if self.isleit.is_none() {
            return;
        }
        let effect_label = if !self.lights_enabled {
            "Lights Off".to_string()
        } else if self.live.is_some() {
            match self.live_mode {
                LiveMode::AudioPulse => "Audio Pulse".to_string(),
                LiveMode::AudioColor => "Audio Spectrum".to_string(),
                LiveMode::Screen => "Screen Ambient".to_string(),
                LiveMode::Temperature => "Thermal".to_string(),
            }
        } else {
            match self.cfg.profile().global.effect {
                Effect::Off => "Lights Off".to_string(),
                Effect::Static(_) => "Static".to_string(),
                Effect::Breathing(_) => "Breathing".to_string(),
                Effect::Spectrum => "Color Cycle".to_string(),
                Effect::Wave => "Rainbow".to_string(),
                Effect::Strobe(_) => "Strobing".to_string(),
                Effect::Jump => "Jump".to_string(),
                Effect::Fade => "Fade".to_string(),
                Effect::StarryNight(_) => "Starry Night".to_string(),
                Effect::Comet(_) => "Comet".to_string(),
                Effect::FlashDash(_) => "Flash & Dash".to_string(),
            }
        };
        let value = format!("{effect_label} · {}", self.cfg.active_profile);
        let cpu = self.fans.cpu_temperature().map(|t| format!("CPU {}°C", t.round() as i32));
        let gpu = self
            .fans
            .status
            .gpus
            .first()
            .or(self.fans.status.gpu.as_ref())
            .and_then(|g| g.temp_c)
            .map(|t| format!("GPU {t}°C"));
        let sub = match (cpu, gpu) {
            (Some(c), Some(g)) => format!("{c} · {g}"),
            (Some(c), None) => c,
            (None, Some(g)) => g,
            (None, None) => format!("{} devices", self.devices.len()),
        };
        let accent = self.active_accent_hex();
        let pulse = self.lights_enabled
            && (self.live.is_some() || crate::engine::is_animated(self.cfg.profile().global.effect));
        if let Some(ref mut bridge) = self.isleit {
            bridge.push_widget(WidgetState {
                value,
                sub,
                accent,
                pulse,
            });
        }
    }

    fn isleit_toast(&self, value: impl Into<String>) {
        if let Some(ref bridge) = self.isleit {
            bridge.toast("RGBit", value, self.active_accent_hex());
        }
    }

    fn save_cfg(&mut self) {
        if self.preview {
            return;
        }
        if let Err(e) = self.cfg.try_save() {
            self.notice = format!("Could not save settings: {e}");
        } else {
            self.notice.clear();
        }
    }

    fn refresh_macro_runner(&mut self) {
        if self.preview {
            return;
        }
        self.macro_runner = None;
        self.macro_runner = MacroRunner::start(&self.cfg.mouse_macro_binds, &self.cfg.macros);
    }

    fn settings(&self, id: &str) -> DeviceSettings {
        self.cfg.profile().devices.get(id).cloned().unwrap_or(DeviceSettings {
            synced: true,
            ..Default::default()
        })
    }

    fn settings_mut(&mut self, id: &str) -> &mut DeviceSettings {
        self.cfg
            .profile_mut()
            .devices
            .entry(id.to_string())
            .or_insert(DeviceSettings {
                synced: true,
                ..Default::default()
            })
    }

    fn keyboard_gains(&self) -> BTreeMap<u8, Gain> {
        let b = self.cfg.keyboard_brightness.clamp(0.0, 1.0);
        self.keys
            .iter()
            .map(|k| {
                let g = self.cfg.keyboard_gains.get(&k.code).copied().unwrap_or_default();
                (
                    k.code,
                    Gain {
                        r: g.r * b,
                        g: g.g * b,
                        b: g.b * b,
                    },
                )
            })
            .collect()
    }

    fn apply_all(&mut self) {
        self.live = None;
        let guard = self.engine.lock().unwrap();
        let Some(engine) = guard.as_ref() else { return };
        if !self.lights_enabled {
            engine.set_animation(None);
            for info in &self.devices {
                engine.send(&info.id, Cmd::Effect(Effect::Off, 0));
            }
            return;
        }
        let global = self.cfg.profile().global.clone();
        let mut animated_ids = Vec::new();
        for info in &self.devices {
            if info.kind == DeviceKind::Headset {
                continue;
            }
            if info.capabilities.per_key {
                engine.send(&info.id, Cmd::Gains(self.keyboard_gains()));
                if self.white_test {
                    engine.send(&info.id, Cmd::Leds(vec![Rgb::WHITE; info.led_count]));
                    continue;
                }
            }
            let mut s = self.settings(&info.id);
            if info.colour_order {
                engine.send(&info.id, Cmd::ColourOrder(s.colour_order));
            }
            if !info.rgb_headers.is_empty() {
                let level = self.cfg.profile().brightness * s.brightness;
                s.init_rgb_headers(&info.rgb_headers);
                let lighting = if s.synced { &global } else { &s.lighting };
                let independent = level != 1.0
                    || (!s.synced && s.leds.is_some())
                    || info.rgb_headers.iter().any(|header| {
                        let settings = &s.rgb_headers[&header.number];
                        let hl = if settings.synced { &global } else { &settings.lighting };
                        hl.effect != lighting.effect || hl.speed != lighting.speed
                    });
                if independent {
                    let headers = info
                        .rgb_headers
                        .iter()
                        .map(|header| {
                            let settings = &s.rgb_headers[&header.number];
                            let hl = if settings.synced { &global } else { &settings.lighting };
                            HeaderLighting {
                                led_index: header.led_index,
                                effect: hl.effect,
                                speed: hl.speed,
                            }
                        })
                        .collect();
                    engine.send(
                        &info.id,
                        Cmd::Board(BoardLighting {
                            effect: lighting.effect,
                            speed: lighting.speed,
                            leds: if s.synced { None } else { s.leds.clone() },
                            headers,
                            brightness: level,
                        }),
                    );
                    continue;
                }
            }
            let level = self.cfg.profile().brightness * s.brightness;
            if level != 1.0 {
                let lighting = if s.synced { &global } else { &s.lighting };
                engine.send(
                    &info.id,
                    Cmd::Board(BoardLighting {
                        effect: lighting.effect,
                        speed: lighting.speed,
                        leds: if s.synced { None } else { s.leds.clone() },
                        headers: Vec::new(),
                        brightness: level,
                    }),
                );
            } else if !s.synced {
                let cmd = match &s.leds {
                    Some(l) => Cmd::Leds(l.clone()),
                    None if crate::engine::is_software(s.lighting.effect) => Cmd::Board(BoardLighting {
                        effect: s.lighting.effect,
                        speed: s.lighting.speed,
                        leds: None,
                        headers: Vec::new(),
                        brightness: level,
                    }),
                    None => Cmd::Effect(s.lighting.effect, s.lighting.speed),
                };
                engine.send(&info.id, cmd);
            } else if crate::engine::is_animated(global.effect) {
                animated_ids.push(info.id.clone());
            } else {
                engine.send(&info.id, Cmd::Effect(global.effect, global.speed));
            }
        }
        engine.set_animation((!animated_ids.is_empty()).then_some(crate::engine::Animation {
            effect: global.effect,
            speed: global.speed,
            device_ids: animated_ids,
        }));
    }

    fn lights_off(&mut self, proxy: &EventLoopProxy<UserEvent>) {
        self.lights_enabled = false;
        self.live = None;
        if !self.preview {
            if let Some(name) = self.cfg.ir_off_button.clone() {
                let p = proxy.clone();
                std::thread::spawn(move || {
                    let result = std::env::current_exe().and_then(|exe| {
                        std::process::Command::new(exe.with_file_name("rgbit-ir.exe"))
                            .args(["send", &name])
                            .creation_flags_hidden()
                            .output()
                    });
                    let msg = match result {
                        Ok(o) if o.status.success() => "IR off command sent.".to_string(),
                        Ok(o) => format!("IR send failed: {}", String::from_utf8_lossy(&o.stderr).trim()),
                        Err(e) => format!("Could not start RGBit Remote: {e}"),
                    };
                    let _ = p.send_event(UserEvent::Notice(msg));
                });
            }
        }
        if let Some(engine) = self.engine.lock().unwrap().as_ref() {
            engine.set_animation(None);
            for d in &self.devices {
                if d.kind != DeviceKind::Headset {
                    engine.send(&d.id, Cmd::Effect(Effect::Off, 0));
                }
            }
        }
    }

    fn send_peripheral(&mut self, id: String, action: Action, proxy: &EventLoopProxy<UserEvent>) {
        if self.preview {
            self.set_toast("Preview mode: hardware command simulated");
            return;
        }
        let (tx, rx): (_, Receiver<Result<Snapshot, String>>) = channel();
        let sent = {
            let guard = self.engine.lock().unwrap();
            if let Some(engine) = guard.as_ref() {
                engine.send(&id, Cmd::Peripheral(action, tx));
                true
            } else {
                false
            }
        };
        if !sent {
            self.set_toast("Hardware still initializing...");
            return;
        }
        let p = proxy.clone();
        std::thread::spawn(move || {
            let result = rx
                .recv_timeout(Duration::from_secs(6))
                .unwrap_or_else(|_| Err("Device did not respond in time".into()));
            let _ = p.send_event(UserEvent::PeripheralDone { id, result });
        });
    }

    fn tick_live(&mut self) {
        let Some(ref live) = self.live else { return };
        if self
            .last_live_frame
            .is_some_and(|t| t.elapsed() < Duration::from_millis(80))
        {
            return;
        }
        self.last_live_frame = Some(Instant::now());
        let temp = if self.cfg.live_temp_source.eq_ignore_ascii_case("gpu") {
            self.fans
                .status
                .gpu
                .as_ref()
                .and_then(|g| g.temp_c)
                .map(|t| t as f32)
        } else {
            self.fans.cpu_temperature()
        };
        match live.frame(temp) {
            Ok(color) => {
                if let Some(engine) = self.engine.lock().unwrap().as_ref() {
                    engine.set_animation(None);
                    let global_b = self.cfg.profile().brightness;
                    for d in &self.devices {
                        if d.kind == DeviceKind::Headset {
                            continue;
                        }
                        let s = self.settings(&d.id);
                        if s.synced {
                            let c = color.brightness(global_b * s.brightness);
                            engine.send(&d.id, Cmd::Leds(vec![c; d.led_count.max(1)]));
                        }
                    }
                }
            }
            Err(e) => {
                self.live = None;
                self.set_toast(format!("Live Sync stopped: {e}"));
            }
        }
    }

    fn handle_ipc(&mut self, raw: &str, proxy: &EventLoopProxy<UserEvent>) {
        let Ok(v) = serde_json::from_str::<Value>(raw) else { return };
        let Some(kind) = v.get("type").and_then(Value::as_str) else { return };

        match kind {
            "ready" => {}
            "setTheme" => {
                if let Some(dark) = v.get("dark").and_then(Value::as_bool) {
                    self.cfg.dark_mode = dark;
                    self.save_cfg();
                }
            }
            "setProfile" => {
                if let Some(name) = v.get("name").and_then(Value::as_str) {
                    if self.cfg.profiles.contains_key(name) {
                        self.cfg.active_profile = name.to_string();
                        self.save_cfg();
                        self.apply_all();
                        self.set_toast(format!("Loaded profile \"{name}\""));
                        self.sync_isleit();
                        self.isleit_toast(format!("Profile: {name}"));
                    }
                }
            }
            "createProfile" => {
                if let Some(name) = v.get("name").and_then(Value::as_str).map(str::trim) {
                    if !name.is_empty() {
                        let copy = self.cfg.profile().clone();
                        self.cfg.profiles.insert(name.to_string(), copy);
                        self.cfg.active_profile = name.to_string();
                        self.save_cfg();
                        self.set_toast(format!("Saved profile \"{name}\""));
                    }
                }
            }
            "deleteProfile" => {
                if let Some(name) = v.get("name").and_then(Value::as_str) {
                    if self.cfg.profiles.len() > 1 {
                        self.cfg.profiles.remove(name);
                        if self.cfg.active_profile == name {
                            self.cfg.active_profile =
                                self.cfg.profiles.keys().next().cloned().unwrap_or_else(|| "Default".into());
                        }
                        self.save_cfg();
                        self.apply_all();
                    }
                }
            }
            "setGlobalBrightness" => {
                if let Some(val) = v.get("value").and_then(Value::as_f64) {
                    self.cfg.profile_mut().brightness = (val as f32).clamp(0.0, 1.0);
                    self.save_cfg();
                    self.apply_all();
                }
            }
            "setLightsEnabled" => {
                if let Some(en) = v.get("enabled").and_then(Value::as_bool) {
                    if en {
                        self.lights_enabled = true;
                        self.apply_all();
                        self.sync_isleit();
                        self.isleit_toast("Lights On");
                    } else {
                        self.lights_off(proxy);
                        self.sync_isleit();
                        self.isleit_toast("Lights Off");
                    }
                }
            }
            "reapply" => {
                self.lights_enabled = true;
                self.apply_all();
                self.set_toast("Lighting re-applied to all devices");
            }
            "setLighting" => {
                let target = v.get("target").and_then(Value::as_str).unwrap_or("all");
                let r = v.get("r").and_then(Value::as_u64).unwrap_or(255) as u8;
                let g = v.get("g").and_then(Value::as_u64).unwrap_or(0) as u8;
                let b = v.get("b").and_then(Value::as_u64).unwrap_or(43) as u8;
                let speed = v.get("speed").and_then(Value::as_u64).unwrap_or(2).min(4) as u8;
                let color = Rgb::new(r, g, b);
                let effect = match v.get("effect").and_then(Value::as_str).unwrap_or("Static") {
                    "Off" => Effect::Off,
                    "Breathing" => Effect::Breathing(color),
                    "Spectrum" => Effect::Spectrum,
                    "Wave" => Effect::Wave,
                    "Strobe" => Effect::Strobe(color),
                    "Jump" => Effect::Jump,
                    "Fade" => Effect::Fade,
                    "StarryNight" => Effect::StarryNight(color),
                    "Comet" => Effect::Comet(color),
                    "FlashDash" => Effect::FlashDash(color),
                    _ => Effect::Static(color),
                };
                let lighting = Lighting { effect, speed };
                let prev_effect = self.cfg.profile().global.effect;
                let preset_name = v.get("preset").and_then(Value::as_str).map(String::from);
                self.lights_enabled = true;
                if target == "all" {
                    self.cfg.profile_mut().global = lighting;
                } else if let Some(rest) = target.strip_prefix("header:") {
                    if let Some((dev_id, num_str)) = rest.split_once(':') {
                        if let Ok(num) = num_str.parse::<usize>() {
                            let headers = self
                                .devices
                                .iter()
                                .find(|d| d.id == dev_id)
                                .map(|d| d.rgb_headers.clone())
                                .unwrap_or_default();
                            let ds = self.settings_mut(dev_id);
                            ds.init_rgb_headers(&headers);
                            if let Some(hs) = ds.rgb_headers.get_mut(&num) {
                                hs.synced = false;
                                hs.lighting = lighting;
                            }
                        }
                    }
                } else {
                    let ds = self.settings_mut(target);
                    ds.synced = false;
                    ds.leds = None;
                    ds.lighting = lighting;
                }
                self.save_cfg();
                self.apply_all();
                if target == "all" {
                    let accent = self.active_accent_hex();
                    if let Some(ref bridge) = self.isleit {
                        bridge.update_accent(accent);
                    }
                    self.sync_isleit();
                    if let Some(pname) = preset_name {
                        self.isleit_toast(pname);
                    } else if std::mem::discriminant(&prev_effect) != std::mem::discriminant(&effect) {
                        let fx_name = v.get("effect").and_then(Value::as_str).unwrap_or("Static");
                        self.isleit_toast(fx_name);
                    }
                }
            }
            "setDeviceSynced" => {
                if let (Some(id), Some(synced)) = (
                    v.get("id").and_then(Value::as_str),
                    v.get("synced").and_then(Value::as_bool),
                ) {
                    let ds = self.settings_mut(id);
                    ds.synced = synced;
                    if synced {
                        ds.leds = None;
                    }
                    self.save_cfg();
                    self.apply_all();
                }
            }
            "setDeviceBrightness" => {
                if let (Some(id), Some(val)) = (
                    v.get("id").and_then(Value::as_str),
                    v.get("value").and_then(Value::as_f64),
                ) {
                    self.settings_mut(id).brightness = (val as f32).clamp(0.0, 1.0);
                    self.save_cfg();
                    self.apply_all();
                }
            }
            "setDeviceColourOrder" => {
                if let (Some(id), Some(ord)) = (
                    v.get("id").and_then(Value::as_str),
                    v.get("order").and_then(Value::as_str),
                ) {
                    let co = match ord {
                        "Rbg" => ColourOrder::Rbg,
                        "Grb" => ColourOrder::Grb,
                        "Gbr" => ColourOrder::Gbr,
                        "Brg" => ColourOrder::Brg,
                        "Bgr" => ColourOrder::Bgr,
                        _ => ColourOrder::Rgb,
                    };
                    self.settings_mut(id).colour_order = co;
                    self.save_cfg();
                    self.apply_all();
                }
            }
            "setHeaderSynced" => {
                if let (Some(id), Some(num), Some(synced)) = (
                    v.get("id").and_then(Value::as_str),
                    v.get("number").and_then(Value::as_u64),
                    v.get("synced").and_then(Value::as_bool),
                ) {
                    let headers = self
                        .devices
                        .iter()
                        .find(|d| d.id == id)
                        .map(|d| d.rgb_headers.clone())
                        .unwrap_or_default();
                    let ds = self.settings_mut(id);
                    ds.init_rgb_headers(&headers);
                    if let Some(hs) = ds.rgb_headers.get_mut(&(num as usize)) {
                        hs.synced = synced;
                    }
                    self.save_cfg();
                    self.apply_all();
                }
            }
            "setHeaderName" => {
                if let (Some(id), Some(num), Some(name)) = (
                    v.get("id").and_then(Value::as_str),
                    v.get("number").and_then(Value::as_u64),
                    v.get("name").and_then(Value::as_str),
                ) {
                    let headers = self
                        .devices
                        .iter()
                        .find(|d| d.id == id)
                        .map(|d| d.rgb_headers.clone())
                        .unwrap_or_default();
                    let ds = self.settings_mut(id);
                    ds.init_rgb_headers(&headers);
                    if let Some(hs) = ds.rgb_headers.get_mut(&(num as usize)) {
                        hs.name = name.to_string();
                    }
                    self.save_cfg();
                }
            }
            "setKeyboardLeds" | "setDeviceLeds" => {
                if let Some(id) = v.get("id").and_then(Value::as_str) {
                    let leds = v.get("leds").and_then(Value::as_array).map(|arr| {
                        arr.iter()
                            .map(|item| {
                                let a = item.as_array();
                                Rgb::new(
                                    a.and_then(|x| x.first()).and_then(Value::as_u64).unwrap_or(0) as u8,
                                    a.and_then(|x| x.get(1)).and_then(Value::as_u64).unwrap_or(0) as u8,
                                    a.and_then(|x| x.get(2)).and_then(Value::as_u64).unwrap_or(0) as u8,
                                )
                            })
                            .collect::<Vec<_>>()
                    });
                    let ds = self.settings_mut(id);
                    if let Some(custom) = leds {
                        ds.synced = false;
                        ds.leds = Some(custom);
                    } else {
                        ds.synced = true;
                        ds.leds = None;
                    }
                    self.save_cfg();
                    self.apply_all();
                }
            }
            "setKeyboardWhiteTest" => {
                if let Some(en) = v.get("enabled").and_then(Value::as_bool) {
                    self.white_test = en;
                    self.apply_all();
                }
            }
            "setKeyboardGain" => {
                if let Some(code) = v.get("code").and_then(Value::as_u64) {
                    let g = Gain {
                        r: v.get("r").and_then(Value::as_f64).unwrap_or(1.0) as f32,
                        g: v.get("g").and_then(Value::as_f64).unwrap_or(1.0) as f32,
                        b: v.get("b").and_then(Value::as_f64).unwrap_or(1.0) as f32,
                    };
                    if g.is_identity() {
                        self.cfg.keyboard_gains.remove(&(code as u8));
                    } else {
                        self.cfg.keyboard_gains.insert(code as u8, g);
                    }
                    self.save_cfg();
                    self.apply_all();
                }
            }
            "resetKeyboardGain" => {
                if let Some(code) = v.get("code").and_then(Value::as_u64) {
                    self.cfg.keyboard_gains.remove(&(code as u8));
                    self.save_cfg();
                    self.apply_all();
                }
            }
            "setKeyboardBrightness" => {
                if let Some(val) = v.get("value").and_then(Value::as_f64) {
                    self.cfg.keyboard_brightness = (val as f32).clamp(0.1, 1.0);
                    self.save_cfg();
                    self.apply_all();
                }
            }
            "liveStart" => {
                let mode = match v.get("mode").and_then(Value::as_str).unwrap_or("AudioPulse") {
                    "AudioColor" => LiveMode::AudioColor,
                    "Screen" => LiveMode::Screen,
                    "Temperature" => LiveMode::Temperature,
                    _ => LiveMode::AudioPulse,
                };
                let color = Rgb::new(
                    v.get("r").and_then(Value::as_u64).unwrap_or(255) as u8,
                    v.get("g").and_then(Value::as_u64).unwrap_or(0) as u8,
                    v.get("b").and_then(Value::as_u64).unwrap_or(43) as u8,
                );
                let low = v
                    .get("low")
                    .and_then(Value::as_f64)
                    .map(|x| x as f32)
                    .unwrap_or(self.cfg.live_low);
                let high = v
                    .get("high")
                    .and_then(Value::as_f64)
                    .map(|x| x as f32)
                    .unwrap_or(self.cfg.live_high);
                if let Some(src) = v.get("source").and_then(Value::as_str) {
                    if src.eq_ignore_ascii_case("gpu") || src.eq_ignore_ascii_case("cpu") {
                        self.cfg.live_temp_source = src.to_ascii_lowercase();
                    }
                }
                if high > low {
                    self.cfg.live_low = low;
                    self.cfg.live_high = high;
                }
                self.save_cfg();
                self.live_mode = mode;
                if self.preview {
                    self.set_toast("Preview mode: Live Sync active");
                    return;
                }
                match LiveInput::start(mode, color, self.cfg.live_low, self.cfg.live_high) {
                    Ok(live) => {
                        self.live = Some(live);
                        self.set_toast("Live Reactive Sync started");
                        self.sync_isleit();
                        let label = match mode {
                            LiveMode::AudioPulse => "Audio Pulse",
                            LiveMode::AudioColor => "Audio Spectrum",
                            LiveMode::Screen => "Screen Ambient",
                            LiveMode::Temperature => "Thermal Sync",
                        };
                        self.isleit_toast(label);
                    }
                    Err(e) => self.set_toast(format!("Could not start Live Sync: {e}")),
                }
            }
            "setLiveTempSettings" => {
                if let Some(src) = v.get("source").and_then(Value::as_str) {
                    if src.eq_ignore_ascii_case("gpu") || src.eq_ignore_ascii_case("cpu") {
                        self.cfg.live_temp_source = src.to_ascii_lowercase();
                    }
                }
                let next_low = v
                    .get("low")
                    .and_then(Value::as_f64)
                    .map(|x| (x as f32).clamp(20.0, 95.0))
                    .unwrap_or(self.cfg.live_low);
                let next_high = v
                    .get("high")
                    .and_then(Value::as_f64)
                    .map(|x| (x as f32).clamp(25.0, 105.0))
                    .unwrap_or(self.cfg.live_high);
                if next_high > next_low {
                    self.cfg.live_low = next_low;
                    self.cfg.live_high = next_high;
                }
                if let Some(ref mut live) = self.live {
                    live.low = self.cfg.live_low;
                    live.high = self.cfg.live_high;
                }
                self.save_cfg();
            }
            "liveStop" => {
                self.live = None;
                self.apply_all();
                self.set_toast("Live Sync stopped");
                self.sync_isleit();
            }
            "peripheralInspect" => {
                if let Some(id) = v.get("id").and_then(Value::as_str) {
                    self.send_peripheral(id.to_string(), Action::Inspect, proxy);
                }
            }
            "peripheralProfile" => {
                if let (Some(id), Some(p)) = (
                    v.get("id").and_then(Value::as_str),
                    v.get("profile").and_then(Value::as_u64),
                ) {
                    self.send_peripheral(id.to_string(), Action::Profile(p as u8), proxy);
                }
            }
            "peripheralLighting" => {
                if let (Some(id), Some(l_val)) = (v.get("id").and_then(Value::as_str), v.get("lighting")) {
                    if let Ok(nl) = serde_json::from_value::<NativeLighting>(l_val.clone()) {
                        self.send_peripheral(id.to_string(), Action::Lighting(nl), proxy);
                    }
                }
            }
            "mouseBinding" => {
                if let (Some(id), Some(slot), Some(dest)) = (
                    v.get("id").and_then(Value::as_str),
                    v.get("slot").and_then(Value::as_u64),
                    v.get("destination").and_then(Value::as_u64),
                ) {
                    let action = if let Some(snap) = self.snapshots.get(id) {
                        if let (Some(profile), Some(bindings)) = (snap.profile, snap.bindings) {
                            self.previous_bindings.insert(id.to_string(), (profile, bindings));
                            Action::MouseBindingChecked {
                                slot: slot as u8,
                                destination: dest as u16,
                                profile,
                                bindings,
                            }
                        } else {
                            Action::MouseBinding {
                                slot: slot as u8,
                                destination: dest as u16,
                            }
                        }
                    } else {
                        Action::MouseBinding {
                            slot: slot as u8,
                            destination: dest as u16,
                        }
                    };
                    self.send_peripheral(id.to_string(), action, proxy);
                    if self.cfg.mouse_macro_binds.remove(&(slot as u8)).is_some() {
                        self.save_cfg();
                        self.refresh_macro_runner();
                    }
                }
            }
            "saveMacro" => {
                #[derive(Deserialize)]
                struct StepIn {
                    key: u8,
                    press: bool,
                    delay_ms: u16,
                }
                if let (Some(id), Some(name), Some(steps_val)) = (
                    v.get("id").and_then(Value::as_str).map(str::trim),
                    v.get("name").and_then(Value::as_str).map(str::trim),
                    v.get("steps"),
                ) {
                    if !id.is_empty() && !name.is_empty() {
                        if let Ok(steps_in) = serde_json::from_value::<Vec<StepIn>>(steps_val.clone()) {
                            let steps: Vec<MacroStep> = steps_in
                                .into_iter()
                                .take(60)
                                .map(|s| MacroStep {
                                    key: s.key,
                                    press: s.press,
                                    delay_ms: s.delay_ms.min(5000),
                                })
                                .collect();
                            if let Some(existing) = self.cfg.macros.iter_mut().find(|m| m.id == id) {
                                existing.name = name.to_string();
                                existing.steps = steps;
                            } else {
                                self.cfg.macros.push(SavedMacro {
                                    id: id.to_string(),
                                    name: name.to_string(),
                                    steps,
                                });
                            }
                            self.save_cfg();
                            self.refresh_macro_runner();
                            self.set_toast(format!("Saved macro \"{name}\""));
                        }
                    }
                }
            }
            "deleteMacro" => {
                if let Some(id) = v.get("id").and_then(Value::as_str) {
                    self.cfg.macros.retain(|m| m.id != id);
                    self.cfg.mouse_macro_binds.retain(|_, mid| mid != id);
                    self.save_cfg();
                    self.refresh_macro_runner();
                    self.set_toast("Macro deleted");
                }
            }
            "bindMouseMacro" => {
                if let (Some(dev_id), Some(slot), Some(macro_id)) = (
                    v.get("id").and_then(Value::as_str),
                    v.get("slot").and_then(Value::as_u64),
                    v.get("macroId").and_then(Value::as_str),
                ) {
                    let slot_u8 = slot as u8;
                    if let Some(trigger_hid) = hid_trigger_for_slot(slot_u8) {
                        if self.cfg.macros.iter().any(|m| m.id == macro_id) {
                            let action = if let Some(snap) = self.snapshots.get(dev_id) {
                                if let (Some(profile), Some(bindings)) = (snap.profile, snap.bindings) {
                                    self.previous_bindings.insert(dev_id.to_string(), (profile, bindings));
                                    Action::MouseBindingChecked {
                                        slot: slot_u8,
                                        destination: trigger_hid,
                                        profile,
                                        bindings,
                                    }
                                } else {
                                    Action::MouseBinding {
                                        slot: slot_u8,
                                        destination: trigger_hid,
                                    }
                                }
                            } else {
                                Action::MouseBinding {
                                    slot: slot_u8,
                                    destination: trigger_hid,
                                }
                            };
                            self.cfg.mouse_macro_binds.insert(slot_u8, macro_id.to_string());
                            self.save_cfg();
                            self.refresh_macro_runner();
                            self.send_peripheral(dev_id.to_string(), action, proxy);
                        }
                    } else {
                        self.set_toast("Primary left click cannot be bound to a macro");
                    }
                }
            }
            "mouseRestorePrevious" => {
                if let Some(id) = v.get("id").and_then(Value::as_str) {
                    if let Some((profile, bindings)) = self.previous_bindings.get(id).copied() {
                        self.send_peripheral(
                            id.to_string(),
                            Action::RestorePrevious { profile, bindings },
                            proxy,
                        );
                    }
                }
            }
            "mouseDpi" => {
                if let (Some(id), Some(stage), Some(value)) = (
                    v.get("id").and_then(Value::as_str),
                    v.get("stage").and_then(Value::as_u64),
                    v.get("value").and_then(Value::as_u64),
                ) {
                    let snapped = ((value as u16).clamp(100, 26000) / 50) * 50;
                    self.send_peripheral(
                        id.to_string(),
                        Action::Dpi {
                            stage: stage as u8,
                            value: snapped,
                        },
                        proxy,
                    );
                }
            }
            "mouseDpiStage" => {
                if let (Some(id), Some(stage)) = (
                    v.get("id").and_then(Value::as_str),
                    v.get("stage").and_then(Value::as_u64),
                ) {
                    self.send_peripheral(id.to_string(), Action::DpiStage(stage as u8), proxy);
                }
            }
            "mousePolling" => {
                if let (Some(id), Some(polling)) = (
                    v.get("id").and_then(Value::as_str),
                    v.get("polling").and_then(Value::as_u64),
                ) {
                    self.send_peripheral(id.to_string(), Action::Polling(polling as u8), proxy);
                }
            }
            "mouseDebounce" => {
                if let (Some(id), Some(debounce)) = (
                    v.get("id").and_then(Value::as_str),
                    v.get("debounce").and_then(Value::as_u64),
                ) {
                    self.send_peripheral(id.to_string(), Action::Debounce(debounce as u8), proxy);
                }
            }
            "mouseAngle" => {
                if let (Some(id), Some(angle)) = (
                    v.get("id").and_then(Value::as_str),
                    v.get("angle").and_then(Value::as_bool),
                ) {
                    self.send_peripheral(id.to_string(), Action::Angle(angle), proxy);
                }
            }
            "mouseLiftOff" => {
                if let (Some(id), Some(high), Some(confirmed)) = (
                    v.get("id").and_then(Value::as_str),
                    v.get("high").and_then(Value::as_bool),
                    v.get("confirmed").and_then(Value::as_bool),
                ) {
                    self.send_peripheral(
                        id.to_string(),
                        Action::LiftOff {
                            high,
                            reset_calibration_confirmed: confirmed,
                        },
                        proxy,
                    );
                }
            }
            "mousePower" => {
                if let (Some(id), Some(sleep), Some(warning)) = (
                    v.get("id").and_then(Value::as_str),
                    v.get("sleep").and_then(Value::as_u64),
                    v.get("warning").and_then(Value::as_u64),
                ) {
                    self.send_peripheral(
                        id.to_string(),
                        Action::Power {
                            sleep: sleep as u8,
                            warning: warning as u8,
                        },
                        proxy,
                    );
                }
            }
            "keyboardBinding" => {
                if let (Some(id), Some(source), Some(destination)) = (
                    v.get("id").and_then(Value::as_str),
                    v.get("source").and_then(Value::as_u64),
                    v.get("destination").and_then(Value::as_u64),
                ) {
                    let src_u8 = source as u8;
                    if destination as u8 == src_u8 {
                        self.cfg.keyboard_key_labels.remove(&src_u8);
                    } else if let Some(lbl) = v.get("label").and_then(Value::as_str) {
                        self.cfg.keyboard_key_labels.insert(src_u8, lbl.to_string());
                    }
                    self.save_cfg();
                    self.send_peripheral(
                        id.to_string(),
                        Action::KeyboardBinding {
                            source: src_u8,
                            destination: destination as u16,
                        },
                        proxy,
                    );
                }
            }
            "keyboardCombo" => {
                if let (Some(id), Some(source), Some(keys)) = (
                    v.get("id").and_then(Value::as_str),
                    v.get("source").and_then(Value::as_u64),
                    v.get("keys").and_then(Value::as_array),
                ) {
                    let src_u8 = source as u8;
                    let ks: Vec<u8> = keys.iter().filter_map(|x| x.as_u64().map(|n| n as u8)).collect();
                    if let Some(lbl) = v.get("label").and_then(Value::as_str) {
                        self.cfg.keyboard_key_labels.insert(src_u8, lbl.to_string());
                        self.save_cfg();
                    }
                    self.send_peripheral(
                        id.to_string(),
                        Action::KeyboardCombo {
                            source: src_u8,
                            keys: ks,
                        },
                        proxy,
                    );
                }
            }
            "keyboardMacro" => {
                #[derive(Deserialize)]
                struct StepIn {
                    key: u8,
                    press: bool,
                    delay_ms: u16,
                }
                if let (Some(id), Some(source), Some(steps_val)) = (
                    v.get("id").and_then(Value::as_str),
                    v.get("source").and_then(Value::as_u64),
                    v.get("steps"),
                ) {
                    if let Ok(steps_in) = serde_json::from_value::<Vec<StepIn>>(steps_val.clone()) {
                        let src_u8 = source as u8;
                        if let Some(lbl) = v.get("label").and_then(Value::as_str) {
                            self.cfg.keyboard_key_labels.insert(src_u8, lbl.to_string());
                            self.save_cfg();
                        }
                        let steps = steps_in
                            .into_iter()
                            .map(|s| MacroStep {
                                key: s.key,
                                press: s.press,
                                delay_ms: s.delay_ms,
                            })
                            .collect();
                        self.send_peripheral(
                            id.to_string(),
                            Action::KeyboardMacro {
                                source: src_u8,
                                steps,
                            },
                            proxy,
                        );
                    }
                }
            }
            "setLaunchApp" => {
                if let (Some(slot), Some(path)) = (
                    v.get("slot").and_then(Value::as_u64),
                    v.get("path").and_then(Value::as_str),
                ) {
                    if (slot as usize) < 4 {
                        self.cfg.launch_apps[slot as usize] = path.to_string();
                        self.save_cfg();
                    }
                }
            }
            "toggleLauncher" => {
                let want = v.get("active").and_then(Value::as_bool).unwrap_or(false);
                if want {
                    match Launcher::start(self.cfg.launch_apps.clone()) {
                        Ok(l) => {
                            self.launcher = Some(l);
                            self.set_toast("App launch hotkeys registered");
                        }
                        Err(e) => self.set_toast(format!("{e}")),
                    }
                } else {
                    self.launcher = None;
                    self.set_toast("App launch hotkeys disabled");
                }
            }
            "setFanMode" => {
                let target_kind = v.get("kind").and_then(Value::as_str).unwrap_or("board");
                let id = v.get("id").and_then(Value::as_u64).unwrap_or(0) as u32;
                let mode = match v.get("mode").and_then(Value::as_str).unwrap_or("auto") {
                    "fixed" => FanMode::Fixed(v.get("fixed").and_then(Value::as_u64).unwrap_or(80).min(100) as u8),
                    "curve" => {
                        let mut pts = default_curve(id as usize);
                        if let Some(arr) = v.get("points").and_then(Value::as_array) {
                            for (i, item) in arr.iter().take(4).enumerate() {
                                if let Some(pair) = item.as_array() {
                                    let t = pair.first().and_then(Value::as_i64).unwrap_or(50) as i32;
                                    let d = pair.get(1).and_then(Value::as_u64).unwrap_or(70).min(100) as u8;
                                    pts[i] = (t.clamp(20, 100), d);
                                }
                            }
                        }
                        FanMode::Curve(pts)
                    }
                    _ => FanMode::Auto,
                };
                if target_kind == "gpu" {
                    if mode == FanMode::Auto {
                        self.cfg.gpu_fan_modes.remove(&id);
                    } else {
                        self.cfg.gpu_fan_modes.insert(id, mode);
                    }
                } else {
                    let fan_idx = id as u8;
                    if mode == FanMode::Auto {
                        self.cfg.fan_modes.remove(&fan_idx);
                    } else {
                        self.cfg.fan_modes.insert(fan_idx, mode);
                    }
                }
                self.fans.set_modes(&self.cfg.fan_modes, &self.cfg.gpu_fan_modes);
                self.save_cfg();
            }
            "fanPreset" => {
                match v.get("preset").and_then(Value::as_str).unwrap_or("auto") {
                    "max" => {
                        for fan in 0..6u8 {
                            self.cfg.fan_modes.insert(fan, FanMode::Fixed(100));
                        }
                        if let Some(ref g) = self.fans.status.gpu {
                            for f in &g.fans {
                                self.cfg.gpu_fan_modes.insert(f.cooler_id, FanMode::Fixed(100));
                            }
                        }
                        self.set_toast("Full speed applied (100%)");
                    }
                    "aggressive" => {
                        for fan in 0..6u8 {
                            self.cfg.fan_modes.insert(fan, FanMode::Curve(aggressive_curve(fan as usize)));
                        }
                        if let Some(ref g) = self.fans.status.gpu {
                            for f in &g.fans {
                                self.cfg
                                    .gpu_fan_modes
                                    .insert(f.cooler_id, FanMode::Curve(gpu_curve_aggressive()));
                            }
                        }
                        self.set_toast("Turbo curves applied");
                    }
                    "standard" => {
                        for fan in 0..6u8 {
                            self.cfg.fan_modes.insert(fan, FanMode::Curve(default_curve(fan as usize)));
                        }
                        if let Some(ref g) = self.fans.status.gpu {
                            for f in &g.fans {
                                self.cfg
                                    .gpu_fan_modes
                                    .insert(f.cooler_id, FanMode::Curve(gpu_curve_balanced()));
                            }
                        }
                        self.set_toast("Standard curves applied");
                    }
                    "silent" => {
                        for fan in 0..6u8 {
                            let floor = min_duty(fan as usize);
                            self.cfg.fan_modes.insert(
                                fan,
                                FanMode::Curve([(40, floor), (60, (floor + 10).min(100)), (75, 78), (85, 100)]),
                            );
                        }
                        if let Some(ref g) = self.fans.status.gpu {
                            for f in &g.fans {
                                self.cfg.gpu_fan_modes.insert(
                                    f.cooler_id,
                                    FanMode::Curve([(45, 35), (62, 52), (74, 76), (82, 100)]),
                                );
                            }
                        }
                        self.set_toast("Silent curves applied");
                    }
                    _ => {
                        self.cfg.fan_modes.clear();
                        self.cfg.gpu_fan_modes.clear();
                        self.set_toast("BIOS automatic fan control restored");
                    }
                }
                self.fans.set_modes(&self.cfg.fan_modes, &self.cfg.gpu_fan_modes);
                self.save_cfg();
            }
            "setStartMinimized" => {
                if let Some(en) = v.get("enabled").and_then(Value::as_bool) {
                    self.cfg.start_minimized = en;
                    self.save_cfg();
                }
            }
            "setReduceMotion" => {
                if let Some(en) = v.get("enabled").and_then(Value::as_bool) {
                    self.cfg.reduce_motion = en;
                    self.save_cfg();
                }
            }
            "setAutostart" => {
                if let Some(auto) = v.get("enabled").and_then(Value::as_bool) {
                    if !self.preview {
                        let exe = std::env::current_exe().unwrap_or_default();
                        let _ = if auto {
                            std::process::Command::new("schtasks")
                                .args([
                                    "/Create", "/TN", TASK_NAME, "/SC", "ONLOGON", "/RL", "HIGHEST", "/F", "/TR",
                                ])
                                .arg(format!("\"{}\" --tray", exe.display()))
                                .creation_flags_hidden()
                                .status()
                        } else {
                            std::process::Command::new("schtasks")
                                .args(["/Delete", "/TN", TASK_NAME, "/F"])
                                .creation_flags_hidden()
                                .status()
                        };
                        self.autostart = task_exists();
                    } else {
                        self.autostart = auto;
                    }
                }
            }
            "setIrOffButton" => {
                self.cfg.ir_off_button = v.get("name").and_then(Value::as_str).map(String::from);
                self.save_cfg();
            }
            "launchRemote" => {
                if let Ok(exe) = std::env::current_exe() {
                    let remote = exe.with_file_name("rgbit-ir.exe");
                    if let Err(e) = std::process::Command::new(remote).spawn() {
                        self.set_toast(format!("Could not open RGBit Remote: {e}"));
                    }
                }
            }
            "openExternal" => {
                if let Some(url) = v.get("url").and_then(Value::as_str) {
                    if matches!(
                        url,
                        "https://github.com/jokwa135/RGBit" | "https://buymeacoffee.com/jokwa135"
                    ) {
                        let open_w: Vec<u16> = "open\0".encode_utf16().collect();
                        let url_w: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
                        unsafe {
                            windows_sys::Win32::UI::Shell::ShellExecuteW(
                                std::ptr::null_mut(),
                                open_w.as_ptr(),
                                url_w.as_ptr(),
                                std::ptr::null(),
                                std::ptr::null(),
                                windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
                            );
                        }
                    }
                }
            }
            "setDisplayOptions" => {
                if let Some(b) = v.get("show_brands").and_then(Value::as_bool) {
                    self.cfg.show_brands = b;
                }
                if let Some(p) = v.get("show_peripheral_visuals").and_then(Value::as_bool) {
                    self.cfg.show_peripheral_visuals = p;
                }
                self.save_cfg();
            }
            "setDeviceOverride" => {
                if let Some(id) = v.get("id").and_then(Value::as_str) {
                    let entry = self.cfg.device_overrides.entry(id.to_string()).or_default();
                    if let Some(name) = v.get("name").and_then(Value::as_str) {
                        let t = name.trim();
                        entry.name = (!t.is_empty()).then(|| t.to_string());
                    }
                    if let Some(brand) = v.get("brand").and_then(Value::as_str) {
                        let t = brand.trim();
                        entry.brand = (!t.is_empty()).then(|| t.to_string());
                    }
                    if let Some(kind_s) = v.get("kind").and_then(Value::as_str) {
                        entry.kind = parse_device_kind(kind_s);
                    }
                    if let Some(vis) = v.get("visual").and_then(Value::as_str) {
                        let t = vis.trim();
                        entry.visual = (!t.is_empty() && t != "auto").then(|| t.to_string());
                    }
                    if let Some(hidden) = v.get("hidden").and_then(Value::as_bool) {
                        entry.hidden = hidden;
                    }
                    self.save_cfg();
                    self.set_toast("Device display updated");
                }
            }
            "clearDeviceOverride" => {
                if let Some(id) = v.get("id").and_then(Value::as_str) {
                    self.cfg.device_overrides.remove(id);
                    self.save_cfg();
                    self.set_toast("Device reset to auto");
                }
            }
            "setFanName" => {
                if let (Some(key), Some(name)) = (
                    v.get("key").and_then(Value::as_str),
                    v.get("name").and_then(Value::as_str),
                ) {
                    let t = name.trim();
                    if t.is_empty() {
                        self.cfg.fan_names.remove(key);
                    } else {
                        self.cfg.fan_names.insert(key.to_string(), t.to_string());
                    }
                    self.save_cfg();
                }
            }
            "identifyDevice" => {
                if let Some(id) = v.get("id").and_then(Value::as_str) {
                    if self.preview {
                        self.set_toast("Identify pulse simulated");
                    } else {
                        let ok = if let Some(ref engine) = *self.engine.lock().unwrap() {
                            engine.identify(id);
                            true
                        } else {
                            false
                        };
                        if ok {
                            self.set_toast("Flashing device");
                        }
                    }
                }
            }
            "scanDevices" => {
                if self.preview {
                    self.discovery = crate::discover::preview_report();
                    self.scanning = false;
                    self.set_toast(format!("Found {} devices", self.discovery.items.len()));
                } else if !self.scanning {
                    self.scanning = true;
                    let wired_ids: Vec<String> = self.devices.iter().map(|d| d.id.clone()).collect();
                    let custom = self.cfg.custom_devices.clone();
                    let p = proxy.clone();
                    std::thread::spawn(move || {
                        let report = crate::discover::scan_all_buses(&wired_ids, &custom);
                        let _ = p.send_event(UserEvent::ScanDone(report));
                    });
                }
            }
            "rescanHardware" => {
                if self.preview {
                    self.set_toast("Preview mode: hardware rescan simulated");
                } else if !self.scanning {
                    self.scanning = true;
                    let eng = self.engine.clone();
                    let custom = self.cfg.custom_devices.clone();
                    let p = proxy.clone();
                    std::thread::spawn(move || {
                        let log = if let Some(ref mut e) = *eng.lock().unwrap() {
                            e.rescan(&custom)
                        } else {
                            Vec::new()
                        };
                        let _ = p.send_event(UserEvent::RescanDone(log));
                    });
                }
            }
            "addCustomDevice" => {
                match parse_custom_device_spec(&v) {
                    Ok(spec) => {
                        let dev_id = spec.id.clone();
                        let dev_name = spec.name.clone();
                        if self.preview {
                            let info = DeviceInfo {
                                id: spec.id.clone(),
                                name: spec.name.clone(),
                                brand: spec.brand.clone(),
                                transport: transport_for_protocol(&spec.protocol),
                                model_key: None,
                                kind: spec.kind,
                                capabilities: DeviceCapabilities {
                                    direct_rgb: true,
                                    colour_order: true,
                                    custom_wired: true,
                                    identify_blink: true,
                                    ..Default::default()
                                },
                                zones: vec![crate::devices::Zone {
                                    name: "Wired".into(),
                                    leds: leds_for_protocol(&spec.protocol),
                                }],
                                rgb_headers: Vec::new(),
                                led_count: leds_for_protocol(&spec.protocol),
                                positions: (0..leds_for_protocol(&spec.protocol))
                                    .map(|i| i as f32 / leds_for_protocol(&spec.protocol).max(1) as f32)
                                    .collect(),
                                colour_order: true,
                                last_error: Arc::new(Mutex::new(None)),
                                latency_ms: Arc::new(std::sync::atomic::AtomicU32::new(0)),
                            };
                            self.devices.retain(|d| d.id != dev_id);
                            self.devices.push(info);
                            self.cfg.custom_devices.retain(|c| c.id != dev_id);
                            self.cfg.custom_devices.push(spec);
                            self.set_toast(format!("Wired \"{dev_name}\""));
                        } else {
                            match crate::discover::instantiate_custom(&spec) {
                                Ok(dev) => {
                                    let added_info = (*self.engine.lock().unwrap())
                                        .as_ref()
                                        .map(|engine| engine.add_device(dev));
                                    if let Some(info) = added_info {
                                        self.devices.retain(|d| d.id != info.id);
                                        self.devices.push(info);
                                        self.cfg.custom_devices.retain(|c| c.id != dev_id);
                                        self.cfg.custom_devices.push(spec);
                                        self.save_cfg();
                                        self.apply_all();
                                        self.set_toast(format!("Wired \"{dev_name}\""));
                                    } else {
                                        self.set_toast("Hardware still initializing...");
                                    }
                                }
                                Err(e) => self.set_toast(format!("Could not wire device: {e}")),
                            }
                        }
                    }
                    Err(e) => self.set_toast(format!("Invalid device config: {e}")),
                }
            }
            "testCustomDevice" => {
                match parse_custom_device_spec(&v) {
                    Ok(spec) => {
                        if self.preview {
                            self.set_toast(format!("Test pulse simulated for \"{}\"", spec.name));
                        } else {
                            let p = proxy.clone();
                            std::thread::spawn(move || {
                                let msg = match crate::discover::instantiate_custom(&spec)
                                    .and_then(|mut dev| dev.identify())
                                {
                                    Ok(()) => format!("Test pulse sent to \"{}\"", spec.name),
                                    Err(e) => format!("Test failed: {e}"),
                                };
                                let _ = p.send_event(UserEvent::Notice(msg));
                            });
                        }
                    }
                    Err(e) => self.set_toast(format!("Invalid device config: {e}")),
                }
            }
            "removeCustomDevice" => {
                if let Some(id) = v.get("id").and_then(Value::as_str) {
                    if let Some(ref engine) = *self.engine.lock().unwrap() {
                        engine.remove_device(id);
                    }
                    if let Some(img) = self.cfg.device_overrides.get(id).and_then(|o| o.image.clone()) {
                        let _ = crate::user_images::delete_device_image(&img);
                    }
                    self.devices.retain(|d| d.id != id);
                    self.cfg.custom_devices.retain(|c| c.id != id);
                    self.cfg.device_overrides.remove(id);
                    self.save_cfg();
                    self.set_toast("Device removed");
                }
            }
            "uploadDeviceImage" => {
                if let (Some(id), Some(data_url)) = (
                    v.get("id").and_then(Value::as_str),
                    v.get("data_url").and_then(Value::as_str),
                ) {
                    match crate::user_images::save_device_image(id, data_url) {
                        Ok(filename) => {
                            let entry = self.cfg.device_overrides.entry(id.to_string()).or_default();
                            entry.image = Some(filename);
                            self.save_cfg();
                            self.set_toast("Device image saved");
                        }
                        Err(e) => self.set_toast(format!("Image rejected: {e}")),
                    }
                }
            }
            "removeDeviceImage" => {
                if let Some(id) = v.get("id").and_then(Value::as_str) {
                    if let Some(entry) = self.cfg.device_overrides.get_mut(id) {
                        if let Some(img) = entry.image.take() {
                            let _ = crate::user_images::delete_device_image(&img);
                        }
                    }
                    self.save_cfg();
                    self.set_toast("Device image cleared");
                }
            }
            "exportCustomDevices" => {
                match crate::devices::presets::export_bundle_json(&self.cfg.custom_devices) {
                    Ok(bundle_json) => {
                        let _ = proxy.send_event(UserEvent::ExportReady(bundle_json));
                        self.set_toast("Exported device bundle");
                    }
                    Err(e) => self.set_toast(format!("Export failed: {e}")),
                }
            }
            "importCustomDevices" => {
                if let Some(raw_json) = v.get("json").and_then(Value::as_str) {
                    match crate::devices::presets::import_bundle_json(raw_json) {
                        Ok(specs) => {
                            let mut wired_count = 0usize;
                            for spec in specs {
                                let dev_id = spec.id.clone();
                                if self.preview {
                                    let leds = leds_for_protocol(&spec.protocol);
                                    let info = DeviceInfo {
                                        id: spec.id.clone(),
                                        name: spec.name.clone(),
                                        brand: spec.brand.clone(),
                                        transport: transport_for_protocol(&spec.protocol),
                                        model_key: None,
                                        kind: spec.kind,
                                        capabilities: DeviceCapabilities {
                                            direct_rgb: true,
                                            colour_order: true,
                                            custom_wired: true,
                                            identify_blink: true,
                                            ..Default::default()
                                        },
                                        zones: vec![crate::devices::Zone {
                                            name: "Wired".into(),
                                            leds,
                                        }],
                                        rgb_headers: Vec::new(),
                                        led_count: leds,
                                        positions: (0..leds)
                                            .map(|i| i as f32 / leds.max(1) as f32)
                                            .collect(),
                                        colour_order: true,
                                        last_error: Arc::new(Mutex::new(None)),
                                        latency_ms: Arc::new(std::sync::atomic::AtomicU32::new(0)),
                                    };
                                    self.devices.retain(|d| d.id != dev_id);
                                    self.devices.push(info);
                                    self.cfg.custom_devices.retain(|c| c.id != dev_id);
                                    self.cfg.custom_devices.push(spec);
                                    wired_count += 1;
                                } else if let Ok(dev) = crate::discover::instantiate_custom(&spec) {
                                    let added = (*self.engine.lock().unwrap())
                                        .as_ref()
                                        .map(|engine| engine.add_device(dev));
                                    if let Some(info) = added {
                                        self.devices.retain(|d| d.id != info.id);
                                        self.devices.push(info);
                                        self.cfg.custom_devices.retain(|c| c.id != dev_id);
                                        self.cfg.custom_devices.push(spec);
                                        wired_count += 1;
                                    }
                                }
                            }
                            self.save_cfg();
                            self.apply_all();
                            self.set_toast(format!("Imported {wired_count} devices"));
                        }
                        Err(e) => self.set_toast(format!("Import failed: {e}")),
                    }
                }
            }
            _ => {}
        }
    }

    fn to_json(&self) -> Value {
        let lighting_json = |l: &Lighting| -> Value {
            let (name, c) = match l.effect {
                Effect::Off => ("Off", Rgb::BLACK),
                Effect::Static(c) => ("Static", c),
                Effect::Breathing(c) => ("Breathing", c),
                Effect::Spectrum => ("Spectrum", Rgb::new(0, 210, 255)),
                Effect::Wave => ("Wave", Rgb::new(0, 210, 255)),
                Effect::Strobe(c) => ("Strobe", c),
                Effect::Jump => ("Jump", Rgb::new(255, 0, 43)),
                Effect::Fade => ("Fade", Rgb::new(0, 210, 255)),
                Effect::StarryNight(c) => ("StarryNight", c),
                Effect::Comet(c) => ("Comet", c),
                Effect::FlashDash(c) => ("FlashDash", c),
            };
            json!({
                "effect": name,
                "color": [c.r, c.g, c.b],
                "speed": l.speed,
            })
        };

        let mut profiles_map = serde_json::Map::new();
        for (pname, p) in &self.cfg.profiles {
            let mut devs_map = serde_json::Map::new();
            for (did, ds) in &p.devices {
                let mut hdr_map = serde_json::Map::new();
                for (num, hs) in &ds.rgb_headers {
                    hdr_map.insert(
                        num.to_string(),
                        json!({
                            "name": hs.name,
                            "synced": hs.synced,
                            "lighting": lighting_json(&hs.lighting),
                        }),
                    );
                }
                devs_map.insert(
                    did.clone(),
                    json!({
                        "synced": ds.synced,
                        "lighting": lighting_json(&ds.lighting),
                        "leds": ds.leds.as_ref().map(|v| v.iter().map(|c| [c.r, c.g, c.b]).collect::<Vec<_>>()),
                        "brightness": ds.brightness,
                        "rgb_headers": hdr_map,
                        "colour_order": format!("{:?}", ds.colour_order),
                    }),
                );
            }
            profiles_map.insert(
                pname.clone(),
                json!({
                    "brightness": p.brightness,
                    "global": lighting_json(&p.global),
                    "devices": devs_map,
                }),
            );
        }

        let devices_json: Vec<Value> = self
            .devices
            .iter()
            .map(|d| {
                let ov = self.cfg.device_overrides.get(&d.id);
                let name = ov.and_then(|o| o.name.clone()).unwrap_or_else(|| d.name.clone());
                let brand = ov.and_then(|o| o.brand.clone()).unwrap_or_else(|| d.brand.clone());
                let kind = ov.and_then(|o| o.kind).unwrap_or(d.kind);
                let visual = ov.and_then(|o| o.visual.clone());
                let image = ov.and_then(|o| o.image.clone());
                let hidden = ov.map(|o| o.hidden).unwrap_or(false);
                json!({
                    "id": d.id,
                    "name": name,
                    "raw_name": d.name,
                    "brand": brand,
                    "raw_brand": d.brand,
                    "transport": d.transport.label(),
                    "model_key": d.model_key,
                    "visual": visual,
                    "image": image,
                    "hidden": hidden,
                    "kind": format!("{:?}", kind),
                    "capabilities": d.capabilities,
                    "zones": d.zones,
                    "led_count": d.led_count,
                    "colour_order": d.colour_order,
                    "last_error": d.last_error.lock().unwrap().clone(),
                    "rgb_headers": d.rgb_headers.iter().map(|h| json!({"number": h.number, "led_index": h.led_index})).collect::<Vec<_>>(),
                })
            })
            .collect();

        let mut snaps_map = serde_json::Map::new();
        for (id, s) in &self.snapshots {
            snaps_map.insert(
                id.clone(),
                json!({
                    "notes": s.notes,
                    "restore_available": s.restore_available || self.previous_bindings.contains_key(id),
                    "profile": s.profile,
                    "profile_total": s.profile_total,
                    "current_effect": s.current_effect,
                    "dpi_stage": s.dpi_stage,
                    "dpi": s.dpi,
                    "polling": s.polling,
                    "angle": s.angle,
                    "debounce": s.debounce,
                    "lift_off": s.lift_off,
                    "battery": s.battery,
                    "charging": s.charging,
                    "sleep": s.sleep,
                    "warning": s.warning,
                    "bindings": s.bindings,
                }),
            );
        }

        let fan_mode_json = |m: &FanMode| -> Value {
            match m {
                FanMode::Auto => json!({"kind": "auto"}),
                FanMode::Fixed(p) => json!({"kind": "fixed", "fixed": p}),
                FanMode::Curve(pts) => json!({
                    "kind": "curve",
                    "points": pts.iter().map(|(t, d)| [*t, *d as i32]).collect::<Vec<_>>(),
                }),
            }
        };

        let (temps_json, board_fans_json, cpu_temp, board_writable) = match &self.fans.status.reading {
            Some(Ok(r)) => {
                let temps: Vec<Value> = r.temps.iter().map(|(n, c)| json!({"name": n, "c": c})).collect();
                let bf: Vec<Value> = r
                    .fans
                    .iter()
                    .enumerate()
                    .map(|(i, (name, rpm))| {
                        let key = format!("board:{i}");
                        let display_name = self.cfg.fan_names.get(&key).cloned().unwrap_or_else(|| name.clone());
                        let mode = self.cfg.fan_modes.get(&(i as u8)).unwrap_or(&FanMode::Auto);
                        json!({
                            "index": i,
                            "name": display_name,
                            "raw_name": name,
                            "rpm": rpm,
                            "min_duty": min_duty(i),
                            "mode": fan_mode_json(mode),
                        })
                    })
                    .collect();
                let cpu = r.temps.iter().find(|(n, _)| n == "CPU").map(|(_, c)| *c);
                (temps, bf, cpu, r.writable)
            }
            _ => (Vec::new(), Vec::new(), None, false),
        };

        let gpu_list: Vec<&crate::bus::nvapi::GpuCoolingStatus> = if !self.fans.status.gpus.is_empty() {
            self.fans.status.gpus.iter().collect()
        } else {
            self.fans.status.gpu.iter().collect()
        };
        let gpu_name = gpu_list.first().and_then(|g| g.gpu_name.clone());
        let gpu_temp = gpu_list.first().and_then(|g| g.temp_c);
        let mut gpu_fans_json = Vec::new();
        let multi_gpu = gpu_list.len() > 1;
        for g in &gpu_list {
            for (idx, f) in g.fans.iter().enumerate() {
                let key = format!("gpu:{}", f.cooler_id);
                let default_label = if multi_gpu {
                    format!("GPU {} Fan {}", g.gpu_index + 1, idx + 1)
                } else {
                    format!("GPU Fan {}", idx + 1)
                };
                let display_name = self
                    .cfg
                    .fan_names
                    .get(&key)
                    .cloned()
                    .unwrap_or(default_label);
                let mode = self.cfg.gpu_fan_modes.get(&f.cooler_id).unwrap_or(&FanMode::Auto);
                gpu_fans_json.push(json!({
                    "cooler_id": f.cooler_id,
                    "gpu_index": f.gpu_index,
                    "name": display_name,
                    "rpm": f.rpm,
                    "level": f.level,
                    "min_level": f.min_level,
                    "max_level": f.max_level,
                    "mode": fan_mode_json(mode),
                }));
            }
        }

        let mut fan_errors = self.fans.status.control_errors.clone();
        if let Some(Err(ref e)) = self.fans.status.reading {
            fan_errors.push(e.clone());
        }

        let mut gains_map = serde_json::Map::new();
        for (code, g) in &self.cfg.keyboard_gains {
            gains_map.insert(code.to_string(), json!({"r": g.r, "g": g.g, "b": g.b}));
        }

        static PRESETS_JSON: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
        let presets_val = PRESETS_JSON
            .get_or_init(|| serde_json::to_value(crate::devices::presets::builtin_presets()).unwrap_or(Value::Array(Vec::new())))
            .clone();

        json!({
            "version": env!("CARGO_PKG_VERSION"),
            "started": self.started,
            "dark_mode": self.cfg.dark_mode,
            "show_brands": self.cfg.show_brands,
            "show_peripheral_visuals": self.cfg.show_peripheral_visuals,
            "device_overrides": self.cfg.device_overrides,
            "custom_devices": self.cfg.custom_devices,
            "wiring_presets": presets_val,
            "fan_names": self.cfg.fan_names,
            "scanning": self.scanning,
            "discovery": self.discovery,
            "lights_enabled": self.lights_enabled,
            "active_profile": self.cfg.active_profile,
            "reduce_motion": self.cfg.reduce_motion,
            "start_minimized": self.cfg.start_minimized,
            "autostart": self.autostart,
            "white_test": self.white_test,
            "keyboard_brightness": self.cfg.keyboard_brightness,
            "keyboard_gains": gains_map,
            "launch_apps": self.cfg.launch_apps,
            "launcher_active": self.launcher.is_some(),
            "macros": self.cfg.macros,
            "mouse_macro_binds": self.cfg.mouse_macro_binds,
            "keyboard_key_labels": self.cfg.keyboard_key_labels,
            "live_active": self.live.is_some(),
            "live_mode": format!("{:?}", self.live_mode),
            "live_temp_source": self.cfg.live_temp_source,
            "live_low": self.cfg.live_low,
            "live_high": self.cfg.live_high,
            "ir_buttons": self.cfg.ir_buttons.iter().map(|b| &b.name).collect::<Vec<_>>(),
            "ir_off_button": self.cfg.ir_off_button,
            "notice": self.notice,
            "toast": self.toast,
            "toast_seq": self.toast_seq,
            "log": self.log,
            "initial_nav": self.initial_nav,
            "initial_subtab": self.initial_subtab,
            "initial_view": self.initial_view,
            "profiles": profiles_map,
            "devices": devices_json,
            "snapshots": snaps_map,
            "fans": {
                "cpu_temp": cpu_temp,
                "gpu_name": gpu_name,
                "gpu_temp": gpu_temp,
                "board_writable": board_writable,
                "overheat": self.fans.status.overheat,
                "gpu_overheat": self.fans.status.gpu_overheat,
                "errors": fan_errors,
                "temps": temps_json,
                "board_fans": board_fans_json,
                "gpu_fans": gpu_fans_json,
            }
        })
    }

    fn push(&self, webview: &WebView) {
        if let Ok(json_str) = serde_json::to_string(&self.to_json()) {
            let _ = webview.evaluate_script(&format!(
                "window.__rgbitUpdate && window.__rgbitUpdate({json_str});"
            ));
        }
    }
}

fn parse_device_kind(s: &str) -> Option<DeviceKind> {
    match s {
        "Keyboard" => Some(DeviceKind::Keyboard),
        "Mouse" => Some(DeviceKind::Mouse),
        "Headset" => Some(DeviceKind::Headset),
        "Motherboard" => Some(DeviceKind::Motherboard),
        "Ram" => Some(DeviceKind::Ram),
        "Gpu" => Some(DeviceKind::Gpu),
        "LightStrip" => Some(DeviceKind::LightStrip),
        "Fan" => Some(DeviceKind::Fan),
        "Controller" => Some(DeviceKind::Controller),
        "Accessory" => Some(DeviceKind::Accessory),
        _ => None,
    }
}

fn parse_colour_order(s: Option<&str>) -> ColourOrder {
    match s.unwrap_or("Rgb") {
        "Rbg" => ColourOrder::Rbg,
        "Grb" => ColourOrder::Grb,
        "Gbr" => ColourOrder::Gbr,
        "Brg" => ColourOrder::Brg,
        "Bgr" => ColourOrder::Bgr,
        _ => ColourOrder::Rgb,
    }
}

fn parse_ble_variant(s: Option<&str>) -> BleVariant {
    match s.unwrap_or("ElkBledom") {
        "Melk" => BleVariant::Melk,
        "Triones" => BleVariant::Triones,
        "MagicHome" => BleVariant::MagicHome,
        _ => BleVariant::ElkBledom,
    }
}

fn parse_u16_hex_or_dec(v: Option<&Value>) -> Option<u16> {
    let val = v?;
    if let Some(n) = val.as_u64() {
        return Some(n as u16);
    }
    let s = val.as_str()?.trim();
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u16::from_str_radix(hex, 16).ok()
    } else if s.chars().all(|c| c.is_ascii_hexdigit()) && s.len() == 4 {
        u16::from_str_radix(s, 16).ok()
    } else {
        s.parse::<u16>().ok()
    }
}

fn parse_custom_device_spec(v: &Value) -> anyhow::Result<CustomDeviceSpec> {
    let name = v
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("Device name is required"))?
        .to_string();
    let brand = v
        .get("brand")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Custom")
        .to_string();
    let kind = v
        .get("kind")
        .and_then(Value::as_str)
        .and_then(parse_device_kind)
        .unwrap_or(DeviceKind::LightStrip);
    let colour_order = parse_colour_order(v.get("colour_order").and_then(Value::as_str));
    let proto_str = v
        .get("protocol")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow::anyhow!("Protocol is required"))?;

    let (protocol, auto_id) = match proto_str {
        "Wled" => {
            let host = v
                .get("host")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| anyhow::anyhow!("WLED host/IP is required"))?
                .to_string();
            let port = v.get("port").and_then(Value::as_u64).unwrap_or(4048) as u16;
            let leds = v.get("leds").and_then(Value::as_u64).unwrap_or(30).clamp(1, 2048) as usize;
            let id = format!("wled-{}", host.replace(['.', ':'], "-"));
            (CustomProtocol::Wled { host, port, leds }, id)
        }
        "GoveeLan" => {
            let host = v
                .get("host")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| anyhow::anyhow!("Govee IP is required"))?
                .to_string();
            let port = v.get("port").and_then(Value::as_u64).unwrap_or(4003) as u16;
            let id = format!("govee-{}", host.replace(['.', ':'], "-"));
            (CustomProtocol::GoveeLan { host, port }, id)
        }
        "LifxLan" => {
            let host = v
                .get("host")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| anyhow::anyhow!("LIFX host/IP is required"))?
                .to_string();
            let port = v.get("port").and_then(Value::as_u64).unwrap_or(56700) as u16;
            let id = format!("lifx-{}", host.replace(['.', ':'], "-"));
            (CustomProtocol::LifxLan { host, port }, id)
        }
        "YeelightLan" => {
            let host = v
                .get("host")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| anyhow::anyhow!("Yeelight host/IP is required"))?
                .to_string();
            let port = v.get("port").and_then(Value::as_u64).unwrap_or(55443) as u16;
            let id = format!("yeelight-{}", host.replace(['.', ':'], "-"));
            (CustomProtocol::YeelightLan { host, port }, id)
        }
        "ArtNet" => {
            let host = v
                .get("host")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| anyhow::anyhow!("Art-Net host/IP is required"))?
                .to_string();
            let port = v.get("port").and_then(Value::as_u64).unwrap_or(6454) as u16;
            let universe = v.get("universe").and_then(Value::as_u64).unwrap_or(0).min(32767) as u16;
            let start_channel = v.get("start_channel").and_then(Value::as_u64).unwrap_or(1).clamp(1, 510) as u16;
            let leds = v.get("leds").and_then(Value::as_u64).unwrap_or(30).clamp(1, 4096) as usize;
            let id = format!("artnet-{}-u{universe}", host.replace(['.', ':'], "-"));
            (
                CustomProtocol::ArtNet {
                    host,
                    port,
                    universe,
                    start_channel,
                    leds,
                },
                id,
            )
        }
        "Sacn" => {
            let host = v
                .get("host")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .to_string();
            let port = v.get("port").and_then(Value::as_u64).unwrap_or(5568) as u16;
            let universe = v.get("universe").and_then(Value::as_u64).unwrap_or(1).clamp(1, 63999) as u16;
            let start_channel = v.get("start_channel").and_then(Value::as_u64).unwrap_or(1).clamp(1, 510) as u16;
            let leds = v.get("leds").and_then(Value::as_u64).unwrap_or(30).clamp(1, 4096) as usize;
            let suffix = if host.is_empty() {
                "mcast".to_string()
            } else {
                host.replace(['.', ':'], "-")
            };
            let id = format!("sacn-{suffix}-u{universe}");
            (
                CustomProtocol::Sacn {
                    host,
                    port,
                    universe,
                    start_channel,
                    leds,
                },
                id,
            )
        }
        "BleStrip" => {
            let address = v
                .get("address")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| anyhow::anyhow!("Bluetooth address is required"))?
                .to_string();
            let parsed = crate::devices::ble_strip::parse_address(&address)?;
            let ble_name = v
                .get("ble_name")
                .and_then(Value::as_str)
                .unwrap_or(&name)
                .to_string();
            let variant = parse_ble_variant(v.get("variant").and_then(Value::as_str));
            let id = format!("ble-{parsed:012X}");
            (
                CustomProtocol::BleStrip {
                    address: crate::devices::ble_strip::format_address(parsed),
                    ble_name,
                    variant,
                },
                id,
            )
        }
        "SerialAdalight" => {
            let port = v
                .get("serial_port")
                .or_else(|| v.get("port"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| anyhow::anyhow!("Serial COM port is required"))?
                .to_ascii_uppercase();
            let baud = v.get("baud").and_then(Value::as_u64).unwrap_or(115_200) as u32;
            let leds = v.get("leds").and_then(Value::as_u64).unwrap_or(30).clamp(1, 2048) as usize;
            let id = format!("serial-{}", port.to_lowercase());
            (CustomProtocol::SerialAdalight { port, baud, leds }, id)
        }
        "HidTemplate" => {
            let vid = parse_u16_hex_or_dec(v.get("vid"))
                .ok_or_else(|| anyhow::anyhow!("Valid hex USB VID is required"))?;
            let pid = parse_u16_hex_or_dec(v.get("pid"))
                .ok_or_else(|| anyhow::anyhow!("Valid hex USB PID is required"))?;
            let usage_page = parse_u16_hex_or_dec(v.get("usage_page")).unwrap_or(0);
            let interface = v.get("interface").and_then(Value::as_i64).unwrap_or(-1) as i32;
            let report_id = v.get("report_id").and_then(Value::as_u64).unwrap_or(0) as u8;
            let report_size = v.get("report_size").and_then(Value::as_u64).unwrap_or(64) as usize;
            let packet_template = v
                .get("packet_template")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| anyhow::anyhow!("Packet template is required"))?
                .to_string();
            crate::devices::custom_hid::parse_template(&packet_template)?;
            let use_feature_report = v
                .get("use_feature_report")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let leds = v.get("leds").and_then(Value::as_u64).unwrap_or(1).clamp(1, 512) as usize;
            let id = format!("hid-{vid:04x}-{pid:04x}");
            (
                CustomProtocol::HidTemplate {
                    vid,
                    pid,
                    usage_page,
                    interface,
                    report_id,
                    report_size,
                    packet_template,
                    use_feature_report,
                    leds,
                },
                id,
            )
        }
        other => anyhow::bail!("Unsupported protocol '{other}'"),
    };

    let id = v
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or(auto_id);

    Ok(CustomDeviceSpec {
        id,
        name,
        brand,
        kind,
        colour_order,
        protocol,
    })
}

fn transport_for_protocol(p: &CustomProtocol) -> Transport {
    match p {
        CustomProtocol::Wled { .. }
        | CustomProtocol::GoveeLan { .. }
        | CustomProtocol::LifxLan { .. }
        | CustomProtocol::YeelightLan { .. }
        | CustomProtocol::ArtNet { .. }
        | CustomProtocol::Sacn { .. } => Transport::Lan,
        CustomProtocol::BleStrip { .. } => Transport::Ble,
        CustomProtocol::SerialAdalight { .. } => Transport::Serial,
        CustomProtocol::HidTemplate { .. } => Transport::UsbHid,
    }
}

fn leds_for_protocol(p: &CustomProtocol) -> usize {
    match p {
        CustomProtocol::Wled { leds, .. }
        | CustomProtocol::ArtNet { leds, .. }
        | CustomProtocol::Sacn { leds, .. }
        | CustomProtocol::SerialAdalight { leds, .. }
        | CustomProtocol::HidTemplate { leds, .. } => *leds,
        CustomProtocol::GoveeLan { .. }
        | CustomProtocol::LifxLan { .. }
        | CustomProtocol::YeelightLan { .. }
        | CustomProtocol::BleStrip { .. } => 1,
    }
}

pub fn run(args: &[String]) {
    let preview = args.iter().any(|a| a == "--preview");
    let hidden = !preview && (args.iter().any(|a| a == "--tray") || Config::load().start_minimized);

    let size = args
        .iter()
        .find_map(|a| a.strip_prefix("--size="))
        .and_then(|s| s.split_once('x'))
        .and_then(|(w, h)| Some((w.parse::<f64>().ok()?, h.parse::<f64>().ok()?)))
        .unwrap_or((1160.0, 740.0));

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let mut wb = WindowBuilder::new()
        .with_title("RGBit")
        .with_decorations(false)
        .with_inner_size(LogicalSize::new(size.0, size.1))
        .with_min_inner_size(LogicalSize::new(860.0, 580.0))
        .with_visible(!hidden);
    if let Some(ic) = window_icon_image() {
        wb = wb.with_window_icon(Some(ic));
    }
    if let Some(ic) = window_icon_image() {
        wb = wb.with_taskbar_icon(Some(ic));
    }
    if preview && args.iter().any(|a| a == "--offscreen") {
        wb = wb.with_position(PhysicalPosition::new(-4000, 100));
    }
    let window = wb.build(&event_loop).expect("create RGBit window");

    // Keep WebView2 user-data clean: use D:\AI\Temp\Cache on this dev workstation when present;
    // otherwise use %LOCALAPPDATA%\RGBit\WebView2 for Program Files installs or next to the exe
    // for portable folders.
    let cache_root = PathBuf::from(r"D:\AI\Temp\Cache");
    let app_dir = crate::bus::pawnio::app_dir();
    let app_dir_lower = app_dir.to_string_lossy().to_ascii_lowercase();
    let in_program_files = app_dir_lower.contains("program files");
    let data_dir = if cache_root.is_dir() {
        cache_root.join(if preview {
            "RGBit-WebView2-Preview"
        } else {
            "RGBit-WebView2"
        })
    } else if in_program_files {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or(app_dir)
            .join("RGBit")
            .join(if preview {
                "WebView2-Preview"
            } else {
                "WebView2"
            })
    } else {
        app_dir.join(if preview {
            "webview-preview"
        } else {
            "webview-data"
        })
    };
    let _ = std::fs::create_dir_all(&data_dir);
    let mut web_context = WebContext::new(Some(data_dir));

    let ipc_proxy = proxy.clone();
    let initial_dark = args
        .iter()
        .find_map(|a| a.strip_prefix("--theme="))
        .map(|t| t != "light")
        .unwrap_or_else(|| Config::load().dark_mode);
    apply_window_theme(window.hwnd(), initial_dark);
    let bg_color = if initial_dark {
        (10, 10, 10, 255)
    } else {
        (244, 244, 244, 255)
    };
    let webview = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_background_color(bg_color)
        .with_custom_protocol("rgbit".into(), |_id, req| {
            let path = req.uri().path();
            let clean = path.split('?').next().unwrap_or(path);
            if let Some(fname) = clean.strip_prefix("/user-img/") {
                if let Ok((bytes, mime)) = crate::user_images::load_device_image(fname) {
                    return Response::builder()
                        .header("Content-Type", mime)
                        .header("Cache-Control", "no-store")
                        .body(std::borrow::Cow::Owned(bytes))
                        .unwrap();
                }
                return Response::builder()
                    .status(404)
                    .header("Content-Type", "text/plain")
                    .body(std::borrow::Cow::Borrowed(b"Not found" as &[u8]))
                    .unwrap();
            }
            let (bytes, mime) = serve_asset(path);
            Response::builder()
                .header("Content-Type", mime)
                .header("Cache-Control", "no-store")
                .body(std::borrow::Cow::Borrowed(bytes))
                .unwrap()
        })
        .with_url("http://rgbit.localhost/")
        .with_ipc_handler(move |msg| {
            let _ = ipc_proxy.send_event(UserEvent::Ipc(msg.into_body()));
        })
        .with_devtools(cfg!(debug_assertions))
        .build(&window)
        .expect("create WebView2");

    // Native Win32 tray icon + single-instance wakeup window (non-preview mode)
    let tray = if preview {
        None
    } else {
        let p = proxy.clone();
        crate::tray::create(Box::new(move |action| {
            let event = match action {
                crate::tray::TrayAction::Show => UserEvent::TrayShow,
                crate::tray::TrayAction::LightsOff => UserEvent::TrayOff,
                crate::tray::TrayAction::Quit => UserEvent::TrayQuit,
            };
            let _ = p.send_event(event);
        }))
    };

    let hotplug = if preview {
        None
    } else {
        let p = proxy.clone();
        Some(crate::hotplug::HotPlugWatcher::start_default(Box::new(move |diff| {
            let _ = p.send_event(UserEvent::HotPlug(diff));
        })))
    };

    let mut host = HostState::new(args, proxy.clone());
    let mut window_visible = !hidden;

    event_loop.run(move |event, _, control_flow| {
        let _keep_tray_alive = (&tray, &hotplug);
        if host.live.is_some() {
            *control_flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(80));
        } else {
            *control_flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(1000));
        }

        match event {
            Event::NewEvents(_) => {
                host.tick_live();
                if let Some(ref l) = host.launcher {
                    if let Ok(err) = l.errors.try_recv() {
                        host.set_toast(err);
                        if window_visible {
                            host.push(&webview);
                        }
                    }
                }
            }
            Event::UserEvent(ue) => match ue {
                UserEvent::Ipc(raw) => {
                    if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                        match v.get("type").and_then(Value::as_str).unwrap_or("") {
                            "winDrag" => {
                                let _ = window.drag_window();
                                return;
                            }
                            "winMin" => {
                                window.set_minimized(true);
                                return;
                            }
                            "winMax" => {
                                window.set_maximized(!window.is_maximized());
                                return;
                            }
                            "winClose" => {
                                if preview {
                                    *control_flow = ControlFlow::Exit;
                                } else {
                                    window.set_visible(false);
                                    window_visible = false;
                                }
                                return;
                            }
                            _ => {}
                        }
                    }
                    let prev_dark = host.cfg.dark_mode;
                    host.handle_ipc(&raw, &proxy);
                    if host.cfg.dark_mode != prev_dark {
                        apply_window_theme(window.hwnd(), host.cfg.dark_mode);
                    }
                    host.push(&webview);
                }
                UserEvent::EngineReady => {
                    if !host.started {
                        if let Some(ref e) = *host.engine.lock().unwrap() {
                            host.devices = e.devices();
                            host.log = e.log.clone();
                            host.started = true;
                        }
                        if host.started {
                            host.apply_all();
                            host.sync_isleit();
                            if window_visible {
                                host.push(&webview);
                            }
                        }
                    }
                }
                UserEvent::FanTick => {
                    host.fans.poll();
                    host.sync_isleit();
                    if window_visible {
                        host.push(&webview);
                    }
                }
                UserEvent::PeripheralDone { id, result } => {
                    match result {
                        Ok(snap) => {
                            let note = snap.notes.first().cloned().unwrap_or_else(|| "Device updated".into());
                            host.snapshots.insert(id, snap);
                            host.set_toast(note);
                        }
                        Err(e) => host.set_toast(format!("Device error: {e}")),
                    }
                    if window_visible {
                        host.push(&webview);
                    }
                }
                UserEvent::ScanDone(report) => {
                    host.scanning = false;
                    let count = report.items.len();
                    host.discovery = report;
                    host.set_toast(format!("Scan complete ({count} found)"));
                    if window_visible {
                        host.push(&webview);
                    }
                }
                UserEvent::RescanDone(log) => {
                    host.scanning = false;
                    if let Some(ref e) = *host.engine.lock().unwrap() {
                        host.devices = e.devices();
                    }
                    host.log = log;
                    host.apply_all();
                    host.set_toast(format!("{} devices active", host.devices.len()));
                    if window_visible {
                        host.push(&webview);
                    }
                }
                UserEvent::HotPlug(diff) => {
                    if !diff.is_empty() && host.started && !host.scanning {
                        host.scanning = true;
                        let added = diff.added.len();
                        let removed = diff.removed.len();
                        host.set_toast(format!("USB changed (+{added} / -{removed}), rescanning"));
                        let eng = host.engine.clone();
                        let custom = host.cfg.custom_devices.clone();
                        let p = proxy.clone();
                        std::thread::spawn(move || {
                            let log = if let Some(ref mut e) = *eng.lock().unwrap() {
                                e.rescan(&custom)
                            } else {
                                Vec::new()
                            };
                            let _ = p.send_event(UserEvent::RescanDone(log));
                        });
                        if window_visible {
                            host.push(&webview);
                        }
                    }
                }
                UserEvent::ExportReady(bundle_json) => {
                    if let Ok(encoded) = serde_json::to_string(&bundle_json) {
                        let _ = webview.evaluate_script(&format!(
                            "window.__rgbitExportBundle && window.__rgbitExportBundle({encoded});"
                        ));
                    }
                }
                UserEvent::TrayShow => {
                    window.set_visible(true);
                    window.set_minimized(false);
                    window.set_focus();
                    crate::tray::bring_window_to_front(window.hwnd() as _);
                    window_visible = true;
                    host.push(&webview);
                }
                UserEvent::TrayOff => {
                    host.lights_off(&proxy);
                    host.sync_isleit();
                    host.isleit_toast("Lights Off");
                    if window_visible {
                        host.push(&webview);
                    }
                }
                UserEvent::TrayQuit => {
                    match host.fans.shutdown() {
                        Ok(()) => {
                            if let Some(ref mut bridge) = host.isleit {
                                bridge.shutdown();
                            }
                            *control_flow = ControlFlow::Exit;
                        }
                        Err(e) => {
                            window.set_visible(true);
                            crate::tray::bring_window_to_front(window.hwnd() as _);
                            window_visible = true;
                            host.set_toast(e);
                            host.push(&webview);
                        }
                    }
                }
                UserEvent::Notice(msg) => {
                    host.set_toast(msg);
                    if window_visible {
                        host.push(&webview);
                    }
                }
            },
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if preview {
                    *control_flow = ControlFlow::Exit;
                } else {
                    window_visible = false;
                    window.set_visible(false);
                }
            }
            _ => {}
        }
    });
}
