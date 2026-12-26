//! Runs each device on its own thread so a slow one never blocks the window or other
//! devices. Supports runtime rescanning, adding, removing, and identifying devices.

use crate::color::{Gain, Rgb};
use crate::config::CustomDeviceSpec;
use crate::devices::{
    ColourOrder, DeviceCapabilities, DeviceKind, Effect, RgbDevice, RgbHeader, Speed, Transport,
    Zone,
};
use parking_lot::RwLock;
use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

pub enum Cmd {
    Peripheral(
        crate::devices::peripheral::Action,
        Sender<Result<crate::devices::peripheral::Snapshot, String>>,
    ),
    Effect(Effect, Speed),
    Leds(Vec<Rgb>),
    Gains(BTreeMap<u8, Gain>),
    Board(BoardLighting),
    ColourOrder(ColourOrder),
    Identify,
}

pub struct HeaderLighting {
    pub led_index: usize,
    pub effect: Effect,
    pub speed: Speed,
}

/// One frame for a multi-output controller (e.g. motherboard + independent RGB headers).
pub struct BoardLighting {
    pub effect: Effect,
    pub speed: Speed,
    pub leds: Option<Vec<Rgb>>,
    pub headers: Vec<HeaderLighting>,
    pub brightness: f32,
}

impl BoardLighting {
    fn colors(&self, t: f32, positions: &[f32]) -> Vec<Rgb> {
        let mut colors = self
            .leds
            .as_ref()
            .map(|leds| leds.iter().map(|c| c.brightness(self.brightness)).collect())
            .unwrap_or_else(|| output_frame(self.effect, self.speed, t, positions, self.brightness));
        colors.resize(positions.len(), Rgb::BLACK);
        colors.truncate(positions.len());
        for header in &self.headers {
            if let Some(color) = colors.get_mut(header.led_index) {
                *color = output_frame(
                    header.effect,
                    header.speed,
                    t,
                    &[positions[header.led_index]],
                    self.brightness,
                )[0];
            }
        }
        colors
    }

    fn is_animated(&self) -> bool {
        (self.leds.is_none() && is_animated(self.effect))
            || self.headers.iter().any(|h| is_animated(h.effect))
    }
}

#[derive(Clone)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub brand: String,
    pub transport: Transport,
    pub model_key: Option<String>,
    pub kind: DeviceKind,
    pub capabilities: DeviceCapabilities,
    pub zones: Vec<Zone>,
    pub rgb_headers: Vec<RgbHeader>,
    pub led_count: usize,
    pub positions: Vec<f32>,
    pub colour_order: bool,
    pub last_error: Arc<Mutex<Option<String>>>,
    /// Smoothed time (ms) the device takes to show a frame; used to send it frames
    /// slightly ahead so slow devices stay in step with fast ones.
    pub latency_ms: Arc<std::sync::atomic::AtomicU32>,
}

struct Worker {
    info: DeviceInfo,
    tx: Sender<Cmd>,
}

/// An effect the app animates itself so every device shows the same colour at the same time.
#[derive(Clone)]
pub struct Animation {
    pub effect: Effect,
    pub speed: Speed,
    pub device_ids: Vec<String>,
}

pub struct Engine {
    workers: Arc<RwLock<Vec<Worker>>>,
    animation: Arc<Mutex<Option<Animation>>>,
    pub log: Vec<String>,
}

/// Seconds per cycle for speed 0 (slowest) .. 4 (fastest).
fn period(effect: Effect, speed: Speed) -> f32 {
    let s = speed.min(4) as usize;
    match effect {
        Effect::Breathing(_) => [7.0, 5.0, 3.5, 2.5, 1.6][s],
        Effect::Strobe(_) => [1.2, 0.8, 0.55, 0.4, 0.27][s],
        Effect::Jump | Effect::Fade => [12.0, 8.0, 5.0, 3.0, 1.5][s],
        Effect::StarryNight(_) => [6.0, 4.2, 2.8, 1.8, 1.1][s],
        Effect::Comet(_) => [3.6, 2.4, 1.6, 1.0, 0.6][s],
        Effect::FlashDash(_) => [2.6, 1.8, 1.2, 0.75, 0.45][s],
        _ => [24.0, 14.0, 8.0, 5.0, 3.0][s],
    }
}

const RGB_STEPS: [Rgb; 3] = [
    Rgb::new(255, 0, 0),
    Rgb::new(0, 255, 0),
    Rgb::new(0, 0, 255),
];

/// Colours for one frame of a synced effect at time `t` seconds.
pub fn frame(effect: Effect, speed: Speed, t: f32, positions: &[f32]) -> Vec<Rgb> {
    let phase = t / period(effect, speed);
    match effect {
        Effect::Spectrum => vec![Rgb::from_hue(phase * 360.0); positions.len()],
        Effect::Wave => positions
            .iter()
            .map(|p| Rgb::from_hue((phase - p) * 360.0))
            .collect(),
        Effect::Breathing(c) => {
            let k = 0.5 - 0.5 * (phase * std::f32::consts::TAU).cos();
            vec![c.scale(k * k); positions.len()] // squared: looks more even to the eye
        }
        Effect::Static(c) => vec![c; positions.len()],
        Effect::Off => vec![Rgb::BLACK; positions.len()],
        // On for the first 35% of each cycle.
        Effect::Strobe(c) => {
            vec![if phase.rem_euclid(1.0) < 0.35 { c } else { Rgb::BLACK }; positions.len()]
        }
        Effect::Jump => vec![RGB_STEPS[(phase.rem_euclid(1.0) * 3.0) as usize % 3]; positions.len()],
        Effect::Fade => {
            let step = phase.rem_euclid(1.0) * 3.0;
            let (i, k) = (step as usize % 3, step.fract());
            let (a, b) = (RGB_STEPS[i], RGB_STEPS[(i + 1) % 3]);
            let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * k).round() as u8;
            vec![Rgb::new(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b)); positions.len()]
        }
        Effect::StarryNight(c) => positions
            .iter()
            .enumerate()
            .map(|(i, _)| {
                let hash = ((i as f32 + 1.0) * 12.9898).sin().abs().fract();
                let wave = 0.5 + 0.5 * ((phase + hash * 6.0) * std::f32::consts::TAU).sin();
                let twinkle = wave.powf(10.0);
                let base = 0.08 + 0.92 * twinkle;
                c.scale(base)
            })
            .collect(),
        Effect::Comet(c) => {
            let head = phase.rem_euclid(1.0);
            positions
                .iter()
                .map(|&p| {
                    let dist = (head - p).rem_euclid(1.0);
                    let intensity = if dist < 0.42 {
                        (1.0 - dist / 0.42).powf(2.4)
                    } else {
                        0.03
                    };
                    c.scale(intensity)
                })
                .collect()
        }
        Effect::FlashDash(c) => {
            let p1 = phase.rem_euclid(1.0);
            let p2 = (phase + 0.5).rem_euclid(1.0);
            positions
                .iter()
                .map(|&p| {
                    let d1 = (p1 - p).abs().min(1.0 - (p1 - p).abs());
                    let d2 = (p2 - p).abs().min(1.0 - (p2 - p).abs());
                    let k = ((1.0 - (d1.min(d2) / 0.14)).clamp(0.0, 1.0)).powf(1.6);
                    c.scale(0.04 + 0.96 * k)
                })
                .collect()
        }
    }
}

pub fn is_animated(effect: Effect) -> bool {
    matches!(
        effect,
        Effect::Breathing(_)
            | Effect::Spectrum
            | Effect::Wave
            | Effect::Strobe(_)
            | Effect::Jump
            | Effect::Fade
            | Effect::StarryNight(_)
            | Effect::Comet(_)
            | Effect::FlashDash(_)
    )
}

/// Effects no device runs in its own hardware; the engine always animates them.
pub fn is_software(effect: Effect) -> bool {
    matches!(
        effect,
        Effect::Strobe(_)
            | Effect::Jump
            | Effect::Fade
            | Effect::StarryNight(_)
            | Effect::Comet(_)
            | Effect::FlashDash(_)
    )
}

/// Boost base colour before the breathing envelope, never normalize a dimmed frame.
pub fn output_frame(effect: Effect, speed: Speed, t: f32, positions: &[f32], level: f32) -> Vec<Rgb> {
    let adjusted = match effect {
        Effect::Static(c) => Effect::Static(c.brightness(level)),
        Effect::Breathing(c) => Effect::Breathing(c.brightness(level)),
        Effect::Strobe(c) => Effect::Strobe(c.brightness(level)),
        Effect::StarryNight(c) => Effect::StarryNight(c.brightness(level)),
        Effect::Comet(c) => Effect::Comet(c.brightness(level)),
        Effect::FlashDash(c) => Effect::FlashDash(c.brightness(level)),
        other => {
            return frame(other, speed, t, positions)
                .into_iter()
                .map(|c| c.brightness(level))
                .collect()
        }
    };
    frame(adjusted, speed, t, positions)
}

fn animation_time() -> f32 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f32()
}

fn animate(workers: Arc<RwLock<Vec<Worker>>>, anim: Arc<Mutex<Option<Animation>>>) {
    let mut n: u64 = 0;
    loop {
        // ~15 frames/s; slow devices simply skip frames.
        std::thread::sleep(std::time::Duration::from_millis(66));
        let animation = anim.lock().unwrap();
        let Some(a) = animation.as_ref() else {
            continue;
        };
        let list = workers.read();
        n += 1;
        if n.is_multiple_of(300) {
            let lat: Vec<String> = list
                .iter()
                .map(|w| {
                    format!(
                        "{}={}ms",
                        w.info.name,
                        w.info.latency_ms.load(std::sync::atomic::Ordering::Relaxed)
                    )
                })
                .collect();
            log_line(&format!("frame times: {}", lat.join(", ")));
        }
        let t = animation_time();
        for w in list.iter().filter(|w| a.device_ids.contains(&w.info.id)) {
            let ahead = w.info.latency_ms.load(std::sync::atomic::Ordering::Relaxed) as f32 / 2000.0;
            let _ = w
                .tx
                .send(Cmd::Leds(frame(a.effect, a.speed, t + ahead, &w.info.positions)));
        }
    }
}

fn run(
    mut dev: Box<dyn RgbDevice>,
    rx: Receiver<Cmd>,
    err: Arc<Mutex<Option<String>>>,
    latency: Arc<std::sync::atomic::AtomicU32>,
) {
    let positions = dev.led_positions();
    let mut board: Option<BoardLighting> = None;
    loop {
        let received = if board.as_ref().is_some_and(BoardLighting::is_animated) {
            rx.recv_timeout(std::time::Duration::from_millis(66))
        } else {
            rx.recv()
                .map_err(|_| std::sync::mpsc::RecvTimeoutError::Disconnected)
        };
        let first = match received {
            Ok(cmd) => Some(cmd),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        };
        let mut latest_light: Option<Cmd> = None;
        let mut gains: Option<BTreeMap<u8, Gain>> = None;
        let mut order: Option<ColourOrder> = None;
        let mut identify = false;
        let mut peripheral = Vec::new();
        let mut take = |c: Cmd| match c {
            Cmd::Peripheral(action, reply) => peripheral.push((action, reply)),
            Cmd::Gains(g) => gains = Some(g),
            Cmd::ColourOrder(o) => order = Some(o),
            Cmd::Identify => identify = true,
            other => latest_light = Some(other),
        };
        if let Some(first) = first {
            take(first);
        }
        while let Ok(c) = rx.try_recv() {
            take(c);
        }
        let peripheral_commands = peripheral;
        if let Some(g) = gains {
            dev.set_gains(&g);
        }
        if let Some(o) = order {
            dev.set_colour_order(o);
        }
        if identify {
            let _ = dev.identify();
        }
        latest_light = match latest_light {
            Some(Cmd::Board(settings)) => {
                board = Some(settings);
                None
            }
            Some(other) => {
                board = None;
                Some(other)
            }
            None => None,
        };
        if let Some(settings) = &board {
            let ahead = latency.load(std::sync::atomic::Ordering::Relaxed) as f32 / 2000.0;
            latest_light = Some(Cmd::Leds(settings.colors(animation_time() + ahead, &positions)));
        }
        let res = match latest_light {
            Some(Cmd::Effect(e, s)) => dev.set_effect(e, s),
            Some(Cmd::Leds(l)) => {
                let t0 = std::time::Instant::now();
                let r = dev.set_leds(&l);
                let ms = t0.elapsed().as_millis().min(2000) as u32;
                let old = latency.load(std::sync::atomic::Ordering::Relaxed);
                let smoothed = if old == 0 { ms } else { (old * 7 + ms) / 8 };
                latency.store(smoothed, std::sync::atomic::Ordering::Relaxed);
                r
            }
            _ => Ok(()),
        };
        let e = res.err().map(|e| e.to_string());
        if let Some(msg) = &e {
            log_line(&format!("{}: {msg}", dev.name()));
        }
        *err.lock().unwrap() = e;
        // Apply explicit transactions after older queued frames; never coalesce them.
        for (action, reply) in peripheral_commands {
            let result = dev.peripheral(&action).map_err(|e| format!("{e:#}"));
            let _ = reply.send(result);
        }
    }
}

/// Append a timestamped line to rgbit.log next to the exe (kept small).
pub fn log_line(msg: &str) {
    use std::io::Write;
    let path = crate::bus::pawnio::data_dir().join("rgbit.log");
    if std::fs::metadata(&path)
        .map(|m| m.len() > 512 * 1024)
        .unwrap_or(false)
    {
        let _ = std::fs::remove_file(&path);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = writeln!(f, "[{t}] {msg}");
    }
}

fn spawn_worker(dev: Box<dyn RgbDevice>) -> (Worker, std::thread::JoinHandle<()>) {
    let info = DeviceInfo {
        id: dev.id(),
        name: dev.name(),
        brand: dev.brand(),
        transport: dev.transport(),
        model_key: dev.model_key(),
        kind: dev.kind(),
        capabilities: dev.capabilities(),
        zones: dev.zones(),
        rgb_headers: dev.rgb_headers(),
        led_count: dev.led_count(),
        positions: dev.led_positions(),
        colour_order: dev.supports_colour_order(),
        last_error: Arc::new(Mutex::new(None)),
        latency_ms: Arc::new(std::sync::atomic::AtomicU32::new(0)),
    };
    let (tx, rx) = channel();
    let err = info.last_error.clone();
    let lat = info.latency_ms.clone();
    let handle = std::thread::spawn(move || run(dev, rx, err, lat));
    (Worker { info, tx }, handle)
}

impl Engine {
    #[cfg(test)]
    pub(crate) fn with_test_device(dev: Box<dyn RgbDevice>) -> (Self, std::thread::JoinHandle<()>) {
        let (worker, thread) = spawn_worker(dev);
        (
            Self {
                workers: Arc::new(RwLock::new(vec![worker])),
                animation: Arc::new(Mutex::new(None)),
                log: Vec::new(),
            },
            thread,
        )
    }

    /// Fake multi-brand device list for `--preview` (UI screenshots): touches no hardware.
    pub fn preview() -> Self {
        type PreviewSpec<'a> = (
            &'a str,
            &'a str,
            Transport,
            Option<&'a str>,
            DeviceKind,
            usize,
            DeviceCapabilities,
        );
        let fake: &[PreviewSpec<'_>] = &[
            (
                "ROG Falchion Ace",
                "ASUS ROG",
                Transport::UsbHid,
                Some("falchion_ace"),
                DeviceKind::Keyboard,
                68,
                DeviceCapabilities {
                    direct_rgb: true,
                    hardware_effects: true,
                    per_key: true,
                    key_remap: true,
                    native_lighting: true,
                    identify_blink: true,
                    ..Default::default()
                },
            ),
            (
                "ROG Gladius III Wireless",
                "ASUS ROG",
                Transport::UsbHid,
                Some("gladius3"),
                DeviceKind::Mouse,
                3,
                DeviceCapabilities {
                    direct_rgb: true,
                    hardware_effects: true,
                    mouse_buttons: true,
                    mouse_dpi: true,
                    battery: true,
                    native_lighting: true,
                    identify_blink: true,
                    ..Default::default()
                },
            ),
            (
                "Keychron Q1 Pro",
                "Keychron",
                Transport::LampArray,
                None,
                DeviceKind::Keyboard,
                82,
                DeviceCapabilities {
                    direct_rgb: true,
                    identify_blink: true,
                    ..Default::default()
                },
            ),
            (
                "ROG STRIX B450-F GAMING",
                "ASUS ROG",
                Transport::SmBus,
                Some("b450f"),
                DeviceKind::Motherboard,
                5,
                DeviceCapabilities {
                    direct_rgb: true,
                    hardware_effects: true,
                    identify_blink: true,
                    ..Default::default()
                },
            ),
            (
                "Memory Module 1",
                "G.Skill",
                Transport::SmBus,
                Some("tridentz"),
                DeviceKind::Ram,
                8,
                DeviceCapabilities {
                    direct_rgb: true,
                    hardware_effects: true,
                    identify_blink: true,
                    ..Default::default()
                },
            ),
            (
                "Memory Module 2",
                "G.Skill",
                Transport::SmBus,
                Some("tridentz"),
                DeviceKind::Ram,
                8,
                DeviceCapabilities {
                    direct_rgb: true,
                    hardware_effects: true,
                    identify_blink: true,
                    ..Default::default()
                },
            ),
            (
                "GeForce RTX GPU",
                "NVIDIA",
                Transport::NvApi,
                Some("rtx3060"),
                DeviceKind::Gpu,
                19,
                DeviceCapabilities {
                    direct_rgb: true,
                    hardware_effects: true,
                    identify_blink: true,
                    ..Default::default()
                },
            ),
            (
                "Desk Strip (WLED)",
                "WLED",
                Transport::Lan,
                None,
                DeviceKind::LightStrip,
                60,
                DeviceCapabilities {
                    direct_rgb: true,
                    colour_order: true,
                    custom_wired: true,
                    identify_blink: true,
                    ..Default::default()
                },
            ),
            (
                "TUF Gaming H3 Wireless",
                "ASUS TUF",
                Transport::UsbHid,
                Some("tuf_h3"),
                DeviceKind::Headset,
                0,
                DeviceCapabilities {
                    battery: true,
                    ..Default::default()
                },
            ),
        ];
        let workers: Vec<Worker> = fake
            .iter()
            .enumerate()
            .map(|(i, (name, brand, transport, model_key, kind, n, caps))| {
                let (tx, rx) = channel::<Cmd>();
                std::thread::spawn(move || while rx.recv().is_ok() {});
                Worker {
                    info: DeviceInfo {
                        id: format!("preview-{i}"),
                        name: (*name).into(),
                        brand: (*brand).into(),
                        transport: *transport,
                        model_key: model_key.map(String::from),
                        kind: *kind,
                        capabilities: *caps,
                        zones: if *n > 0 {
                            vec![Zone {
                                name: "Lights".into(),
                                leds: *n,
                            }]
                        } else {
                            Vec::new()
                        },
                        rgb_headers: if *kind == DeviceKind::Motherboard {
                            vec![
                                RgbHeader {
                                    number: 1,
                                    led_index: 3,
                                },
                                RgbHeader {
                                    number: 2,
                                    led_index: 4,
                                },
                            ]
                        } else {
                            Vec::new()
                        },
                        led_count: *n,
                        positions: (0..*n).map(|j| j as f32 / (*n).max(1) as f32).collect(),
                        colour_order: caps.colour_order,
                        last_error: Arc::new(Mutex::new(None)),
                        latency_ms: Arc::new(std::sync::atomic::AtomicU32::new(0)),
                    },
                    tx,
                }
            })
            .collect();
        Self {
            workers: Arc::new(RwLock::new(workers)),
            animation: Arc::new(Mutex::new(None)),
            log: vec!["Preview mode: multi-brand showcase (no hardware)".into()],
        }
    }

    pub fn start() -> Self {
        Self::start_with_custom(&[])
    }

    pub fn start_with_custom(custom: &[CustomDeviceSpec]) -> Self {
        log_line("detecting devices");
        let detected = crate::detect::detect_all_with_custom(custom);
        for l in &detected.log {
            log_line(l);
        }
        let mut workers = Vec::new();
        for dev in detected.devices {
            let (w, _) = spawn_worker(dev);
            workers.push(w);
        }
        let workers = Arc::new(RwLock::new(workers));
        let animation = Arc::new(Mutex::new(None));
        {
            let (w, a) = (workers.clone(), animation.clone());
            std::thread::spawn(move || animate(w, a));
        }
        Self {
            workers,
            animation,
            log: detected.log,
        }
    }

    /// Replace all running workers with a fresh hardware + custom-device scan.
    pub fn rescan(&mut self, custom: &[CustomDeviceSpec]) -> Vec<String> {
        self.set_animation(None);
        // Drop old workers first so exclusive HID/COM handles are released before re-opening.
        {
            let mut list = self.workers.write();
            list.clear();
        }
        std::thread::sleep(std::time::Duration::from_millis(80));
        let detected = crate::detect::detect_all_with_custom(custom);
        for l in &detected.log {
            log_line(l);
        }
        let mut fresh = Vec::new();
        for dev in detected.devices {
            let (w, _) = spawn_worker(dev);
            fresh.push(w);
        }
        *self.workers.write() = fresh;
        self.log = detected.log.clone();
        detected.log
    }

    /// Hot-wire a new device (or replace an existing one with the same id) at runtime.
    pub fn add_device(&self, dev: Box<dyn RgbDevice>) -> DeviceInfo {
        let (worker, _) = spawn_worker(dev);
        let info = worker.info.clone();
        let mut list = self.workers.write();
        list.retain(|w| w.info.id != info.id);
        list.push(worker);
        info
    }

    /// Remove and shut down a running device worker by id.
    pub fn remove_device(&self, id: &str) -> bool {
        self.exclude_animation(id);
        let mut list = self.workers.write();
        let before = list.len();
        list.retain(|w| w.info.id != id);
        list.len() != before
    }

    /// Blink a device briefly so the user can physically locate it.
    pub fn identify(&self, id: &str) {
        self.send(id, Cmd::Identify);
    }

    /// Start, change or stop (None) the app-driven synced effect.
    pub fn exclude_animation(&self, id: &str) {
        if let Some(a) = self.animation.lock().unwrap().as_mut() {
            a.device_ids.retain(|item| item != id);
        }
    }

    pub fn set_animation(&self, a: Option<Animation>) {
        *self.animation.lock().unwrap() = a;
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        self.workers.read().iter().map(|w| w.info.clone()).collect()
    }

    pub fn send(&self, id: &str, cmd: Cmd) {
        if let Some(w) = self.workers.read().iter().find(|w| w.info.id == id) {
            let _ = w.tx.send(cmd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_colors_do_not_overwrite_the_board_or_other_header() {
        let board = BoardLighting {
            effect: Effect::Static(Rgb::new(10, 20, 30)),
            brightness: 1.0,
            speed: 2,
            leds: None,
            headers: vec![
                HeaderLighting {
                    led_index: 3,
                    effect: Effect::Static(Rgb::new(255, 0, 0)),
                    speed: 2,
                },
                HeaderLighting {
                    led_index: 4,
                    effect: Effect::Off,
                    speed: 2,
                },
            ],
        };
        let colors = board.colors(1.0, &[0.0, 0.2, 0.4, 0.6, 0.8]);
        assert_eq!(&colors[..3], &[Rgb::new(10, 20, 30); 3]);
        assert_eq!(colors[3], Rgb::new(255, 0, 0));
        assert_eq!(colors[4], Rgb::BLACK);
    }

    #[test]
    fn brightness_preserves_hue_and_breathing_envelope() {
        let c = Rgb::new(178, 58, 74);
        assert_eq!(output_frame(Effect::Static(c), 2, 0.0, &[0.0], 1.0), vec![c]);
        assert_eq!(
            output_frame(Effect::Static(c), 2, 0.0, &[0.0], 2.0),
            vec![Rgb::new(255, 83, 106)]
        );
        let effect = Effect::Breathing(c);
        let peak = output_frame(effect, 2, 1.75, &[0.0], 2.0)[0];
        let quarter = output_frame(effect, 2, 0.875, &[0.0], 2.0)[0];
        assert_eq!(peak, Rgb::new(255, 83, 106));
        assert_eq!(quarter, peak.scale(0.25));
        assert_eq!(output_frame(effect, 2, 0.0, &[0.0], 2.0), vec![Rgb::BLACK]);
        for effect in [Effect::Static(c), effect, Effect::Spectrum, Effect::Wave, Effect::Off] {
            assert_eq!(output_frame(effect, 2, 1.0, &[0.0, 0.4], 0.0), vec![Rgb::BLACK; 2]);
        }
    }

    #[test]
    fn a_header_can_animate_while_its_sibling_is_static() {
        let board = BoardLighting {
            effect: Effect::Static(Rgb::WHITE),
            brightness: 1.0,
            speed: 2,
            leds: None,
            headers: vec![
                HeaderLighting {
                    led_index: 3,
                    effect: Effect::Spectrum,
                    speed: 4,
                },
                HeaderLighting {
                    led_index: 4,
                    effect: Effect::Static(Rgb::new(0, 0, 255)),
                    speed: 2,
                },
            ],
        };
        let positions = [0.0, 0.2, 0.4, 0.6, 0.8];
        let first = board.colors(0.0, &positions);
        let second = board.colors(1.0, &positions);
        assert_eq!(&first[..3], &second[..3]);
        assert_ne!(first[3], second[3]);
        assert_eq!(first[4], Rgb::new(0, 0, 255));
        assert_eq!(second[4], first[4]);
    }

    struct RecordingBoard(Sender<Vec<Rgb>>);

    impl RgbDevice for RecordingBoard {
        fn id(&self) -> String {
            "board".into()
        }
        fn name(&self) -> String {
            "Board".into()
        }
        fn kind(&self) -> DeviceKind {
            DeviceKind::Motherboard
        }
        fn zones(&self) -> Vec<Zone> {
            vec![Zone {
                name: "Lights".into(),
                leds: 5,
            }]
        }
        fn set_leds(&mut self, colors: &[Rgb]) -> anyhow::Result<()> {
            self.0.send(colors.to_vec())?;
            Ok(())
        }
        fn set_effect(&mut self, effect: Effect, speed: Speed) -> anyhow::Result<()> {
            self.set_leds(&frame(effect, speed, 0.0, &self.led_positions()))
        }
    }

    #[test]
    fn transactions_are_not_lost_among_lighting_frames() {
        let (colors_tx, _colors_rx) = channel();
        let (engine, worker) = Engine::with_test_device(Box::new(RecordingBoard(colors_tx)));
        let (reply_tx, reply_rx) = channel();
        for _ in 0..8 {
            engine.send(
                "board",
                Cmd::Peripheral(crate::devices::peripheral::Action::Inspect, reply_tx.clone()),
            );
            engine.send("board", Cmd::Effect(Effect::Off, 0));
        }
        for _ in 0..8 {
            let response = reply_rx
                .recv_timeout(std::time::Duration::from_secs(2))
                .expect("each transaction must reply");
            assert!(response.unwrap_err().contains("not supported"));
        }
        drop(engine);
        worker.join().unwrap();
    }

    #[test]
    fn dynamic_add_and_remove_device_works_at_runtime() {
        let engine = Engine::preview();
        let before = engine.devices().len();
        let (tx, _rx) = channel();
        let info = engine.add_device(Box::new(RecordingBoard(tx)));
        assert_eq!(info.id, "board");
        assert_eq!(engine.devices().len(), before + 1);
        assert!(engine.remove_device("board"));
        assert_eq!(engine.devices().len(), before);
    }

    #[test]
    fn worker_animates_a_header_and_lights_off_stops_it() {
        use std::time::Duration;
        let (tx, rx) = channel();
        let (colors_tx, colors_rx) = channel();
        let err = Arc::new(Mutex::new(None));
        let latency = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let worker =
            std::thread::spawn(move || run(Box::new(RecordingBoard(colors_tx)), rx, err, latency));
        tx.send(Cmd::Board(BoardLighting {
            effect: Effect::Static(Rgb::WHITE),
            speed: 2,
            leds: None,
            brightness: 1.0,
            headers: vec![
                HeaderLighting {
                    led_index: 3,
                    effect: Effect::Spectrum,
                    speed: 4,
                },
                HeaderLighting {
                    led_index: 4,
                    effect: Effect::Off,
                    speed: 2,
                },
            ],
        }))
        .unwrap();
        let first = colors_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("initial header frame");
        let second = colors_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("animated header frame");
        assert_eq!(&second[..3], &[Rgb::WHITE; 3]);
        assert_ne!(first[3], second[3]);
        assert_eq!(second[4], Rgb::BLACK);
        tx.send(Cmd::Effect(Effect::Off, 0)).unwrap();
        loop {
            if colors_rx.recv_timeout(Duration::from_secs(2)).unwrap() == vec![Rgb::BLACK; 5] {
                break;
            }
        }
        assert!(matches!(
            colors_rx.recv_timeout(Duration::from_millis(180)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        ));
        drop(tx);
        worker.join().unwrap();
    }

    #[test]
    fn armoury_effects_animate_across_positions_and_respect_zero_brightness() {
        let c = Rgb::new(230, 25, 56);
        let pos = [0.0, 0.25, 0.5, 0.75, 1.0];
        for eff in [Effect::StarryNight(c), Effect::Comet(c), Effect::FlashDash(c)] {
            assert_eq!(
                output_frame(eff, 2, 0.5, &pos, 0.0),
                vec![Rgb::BLACK; pos.len()]
            );
            let a = output_frame(eff, 3, 0.1, &pos, 1.0);
            let b = output_frame(eff, 3, 0.6, &pos, 1.0);
            assert_ne!(a, b, "effect {eff:?} should animate over time");
            assert!(a.iter().chain(b.iter()).any(|px| *px != Rgb::BLACK));
        }
    }
}
