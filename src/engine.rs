//! Runs each device on its own thread so a slow one (the keyboard needs ~20 ms per
//! packet) never blocks the window or the other devices. Only the newest command
//! is applied when several queue up (e.g. while dragging a colour picker).

use crate::color::{Gain, Rgb};
use crate::devices::{DeviceKind, Effect, RgbDevice, RgbHeader, Speed, Zone};
use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

pub enum Cmd {
    Effect(Effect, Speed),
    Leds(Vec<Rgb>),
    Gains(BTreeMap<u8, Gain>),
    Board(BoardLighting),
}

pub struct HeaderLighting {
    pub led_index: usize,
    pub effect: Effect,
    pub speed: Speed,
}

/// One frame for the shared motherboard controller, with independent RGB outputs.
pub struct BoardLighting {
    pub effect: Effect,
    pub speed: Speed,
    pub leds: Option<Vec<Rgb>>,
    pub headers: Vec<HeaderLighting>,
}

impl BoardLighting {
    fn colors(&self, t: f32, positions: &[f32]) -> Vec<Rgb> {
        let mut colors = self.leds.clone().unwrap_or_else(|| frame(self.effect, self.speed, t, positions));
        colors.resize(positions.len(), Rgb::BLACK);
        colors.truncate(positions.len());
        for header in &self.headers {
            if let Some(color) = colors.get_mut(header.led_index) {
                *color = frame(header.effect, header.speed, t, &[positions[header.led_index]])[0];
            }
        }
        colors
    }

    fn is_animated(&self) -> bool {
        (self.leds.is_none() && is_animated(self.effect)) || self.headers.iter().any(|h| is_animated(h.effect))
    }
}

#[derive(Clone)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub kind: DeviceKind,
    pub zones: Vec<Zone>,
    pub rgb_headers: Vec<RgbHeader>,
    pub led_count: usize,
    pub positions: Vec<f32>,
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
    workers: Arc<Vec<Worker>>,
    animation: Arc<Mutex<Option<Animation>>>,
    pub log: Vec<String>,
}

/// Seconds per cycle for speed 0 (slowest) .. 4 (fastest).
fn period(effect: Effect, speed: Speed) -> f32 {
    let s = speed.min(4) as usize;
    match effect {
        Effect::Breathing(_) => [7.0, 5.0, 3.5, 2.5, 1.6][s],
        _ => [24.0, 14.0, 8.0, 5.0, 3.0][s],
    }
}

/// Colours for one frame of a synced effect at time `t` seconds.
pub fn frame(effect: Effect, speed: Speed, t: f32, positions: &[f32]) -> Vec<Rgb> {
    let phase = t / period(effect, speed);
    match effect {
        Effect::Spectrum => vec![Rgb::from_hue(phase * 360.0); positions.len()],
        Effect::Wave => positions.iter().map(|p| Rgb::from_hue((phase - p) * 360.0)).collect(),
        Effect::Breathing(c) => {
            let k = 0.5 - 0.5 * (phase * std::f32::consts::TAU).cos();
            vec![c.scale(k * k); positions.len()] // squared: looks more even to the eye
        }
        Effect::Static(c) => vec![c; positions.len()],
        Effect::Off => vec![Rgb::BLACK; positions.len()],
    }
}

pub fn is_animated(effect: Effect) -> bool {
    matches!(effect, Effect::Breathing(_) | Effect::Spectrum | Effect::Wave)
}

fn animation_time() -> f32 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f32()
}

fn animate(workers: Arc<Vec<Worker>>, anim: Arc<Mutex<Option<Animation>>>) {
    let mut n: u64 = 0;
    loop {
        // ~15 frames/s; slow devices (keyboard, mouse) simply skip frames.
        std::thread::sleep(std::time::Duration::from_millis(66));
        let Some(a) = anim.lock().unwrap().clone() else { continue };
        n += 1;
        if n % 300 == 0 {
            let lat: Vec<String> = workers
                .iter()
                .map(|w| format!("{}={}ms", w.info.name, w.info.latency_ms.load(std::sync::atomic::Ordering::Relaxed)))
                .collect();
            log_line(&format!("frame times: {}", lat.join(", ")));
        }
        let t = animation_time();
        for w in workers.iter().filter(|w| a.device_ids.contains(&w.info.id)) {
            // Half the apply time ~ when the frame becomes visible on average.
            let ahead = w.info.latency_ms.load(std::sync::atomic::Ordering::Relaxed) as f32 / 2000.0;
            let _ = w.tx.send(Cmd::Leds(frame(a.effect, a.speed, t + ahead, &w.info.positions)));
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
            rx.recv().map_err(|_| std::sync::mpsc::RecvTimeoutError::Disconnected)
        };
        let first = match received {
            Ok(cmd) => Some(cmd),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        };
        let mut latest_light: Option<Cmd> = None;
        let mut gains: Option<BTreeMap<u8, Gain>> = None;
        let mut take = |c: Cmd| match c {
            Cmd::Gains(g) => gains = Some(g),
            other => latest_light = Some(other),
        };
        if let Some(first) = first {
            take(first);
        }
        while let Ok(c) = rx.try_recv() {
            take(c);
        }
        if let Some(g) = gains {
            dev.set_gains(&g);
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
    }
}

/// Append a timestamped line to rgbit.log next to the exe (kept small).
pub fn log_line(msg: &str) {
    use std::io::Write;
    let path = crate::bus::pawnio::app_dir().join("rgbit.log");
    if std::fs::metadata(&path).map(|m| m.len() > 512 * 1024).unwrap_or(false) {
        let _ = std::fs::remove_file(&path);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "[{t}] {msg}");
    }
}

impl Engine {
    #[cfg(test)]
    pub(crate) fn with_test_device(dev: Box<dyn RgbDevice>) -> (Self, std::thread::JoinHandle<()>) {
        let info = DeviceInfo {
            id: dev.id(), name: dev.name(), kind: dev.kind(), zones: dev.zones(),
            rgb_headers: dev.rgb_headers(), led_count: dev.led_count(), positions: dev.led_positions(),
            last_error: Arc::new(Mutex::new(None)),
            latency_ms: Arc::new(std::sync::atomic::AtomicU32::new(0)),
        };
        let (tx, rx) = channel();
        let err = info.last_error.clone();
        let latency = info.latency_ms.clone();
        let thread = std::thread::spawn(move || run(dev, rx, err, latency));
        (Self {
            workers: Arc::new(vec![Worker { info, tx }]),
            animation: Arc::new(Mutex::new(None)),
            log: Vec::new(),
        }, thread)
    }

    /// Fake device list for `--preview` (UI screenshots): touches no hardware.
    pub fn preview() -> Self {
        let fake = [
            ("ROG Falchion Ace", DeviceKind::Keyboard, 68),
            ("ROG Gladius III Wireless", DeviceKind::Mouse, 3),
            ("ROG STRIX B450-F GAMING", DeviceKind::Motherboard, 5),
            ("RAM stick 1", DeviceKind::Ram, 8),
            ("RAM stick 2", DeviceKind::Ram, 8),
            ("RAM stick 3", DeviceKind::Ram, 8),
            ("RAM stick 4", DeviceKind::Ram, 8),
            ("ROG Strix RTX 3060", DeviceKind::Gpu, 19),
        ];
        let workers = fake
            .iter()
            .enumerate()
            .map(|(i, (name, kind, n))| {
                let (tx, rx) = channel::<Cmd>();
                std::thread::spawn(move || while rx.recv().is_ok() {});
                Worker {
                    info: DeviceInfo {
                        id: format!("preview-{i}"),
                        name: (*name).into(),
                        kind: *kind,
                        zones: vec![Zone { name: "Lights".into(), leds: *n }],
                        rgb_headers: if *kind == DeviceKind::Motherboard {
                            vec![RgbHeader { number: 1, led_index: 3 }, RgbHeader { number: 2, led_index: 4 }]
                        } else {
                            Vec::new()
                        },
                        led_count: *n,
                        positions: (0..*n).map(|j| j as f32 / *n as f32).collect(),
                        last_error: Arc::new(Mutex::new(None)),
                        latency_ms: Arc::new(std::sync::atomic::AtomicU32::new(0)),
                    },
                    tx,
                }
            })
            .collect();
        Self { workers: Arc::new(workers), animation: Arc::new(Mutex::new(None)), log: vec!["Preview mode: no hardware".into()] }
    }

    pub fn start() -> Self {
        log_line("detecting devices");
        let detected = crate::detect::detect_all();
        for l in &detected.log {
            log_line(l);
        }
        let mut workers = Vec::new();
        for dev in detected.devices {
            let info = DeviceInfo {
                id: dev.id(),
                name: dev.name(),
                kind: dev.kind(),
                zones: dev.zones(),
                rgb_headers: dev.rgb_headers(),
                led_count: dev.led_count(),
                positions: dev.led_positions(),
                last_error: Arc::new(Mutex::new(None)),
                latency_ms: Arc::new(std::sync::atomic::AtomicU32::new(0)),
            };
            let (tx, rx) = channel();
            let err = info.last_error.clone();
            let lat = info.latency_ms.clone();
            std::thread::spawn(move || run(dev, rx, err, lat));
            workers.push(Worker { info, tx });
        }
        let workers = Arc::new(workers);
        let animation = Arc::new(Mutex::new(None));
        {
            let (w, a) = (workers.clone(), animation.clone());
            std::thread::spawn(move || animate(w, a));
        }
        Self { workers, animation, log: detected.log }
    }

    /// Start, change or stop (None) the app-driven synced effect.
    pub fn set_animation(&self, a: Option<Animation>) {
        *self.animation.lock().unwrap() = a;
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        self.workers.iter().map(|w| w.info.clone()).collect()
    }

    pub fn send(&self, id: &str, cmd: Cmd) {
        if let Some(w) = self.workers.iter().find(|w| w.info.id == id) {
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
            speed: 2,
            leds: None,
            headers: vec![
                HeaderLighting { led_index: 3, effect: Effect::Static(Rgb::new(255, 0, 0)), speed: 2 },
                HeaderLighting { led_index: 4, effect: Effect::Off, speed: 2 },
            ],
        };
        let colors = board.colors(1.0, &[0.0, 0.2, 0.4, 0.6, 0.8]);
        assert_eq!(&colors[..3], &[Rgb::new(10, 20, 30); 3]);
        assert_eq!(colors[3], Rgb::new(255, 0, 0));
        assert_eq!(colors[4], Rgb::BLACK);
    }

    #[test]
    fn a_header_can_animate_while_its_sibling_is_static() {
        let board = BoardLighting {
            effect: Effect::Static(Rgb::WHITE),
            speed: 2,
            leds: None,
            headers: vec![
                HeaderLighting { led_index: 3, effect: Effect::Spectrum, speed: 4 },
                HeaderLighting { led_index: 4, effect: Effect::Static(Rgb::new(0, 0, 255)), speed: 2 },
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
        fn id(&self) -> String { "board".into() }
        fn name(&self) -> String { "Board".into() }
        fn kind(&self) -> DeviceKind { DeviceKind::Motherboard }
        fn zones(&self) -> Vec<Zone> { vec![Zone { name: "Lights".into(), leds: 5 }] }
        fn set_leds(&mut self, colors: &[Rgb]) -> anyhow::Result<()> {
            self.0.send(colors.to_vec())?;
            Ok(())
        }
        fn set_effect(&mut self, effect: Effect, speed: Speed) -> anyhow::Result<()> {
            self.set_leds(&frame(effect, speed, 0.0, &self.led_positions()))
        }
    }

    #[test]
    fn worker_animates_a_header_and_lights_off_stops_it() {
        use std::time::Duration;
        let (tx, rx) = channel();
        let (colors_tx, colors_rx) = channel();
        let err = Arc::new(Mutex::new(None));
        let latency = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let worker = std::thread::spawn(move || run(Box::new(RecordingBoard(colors_tx)), rx, err, latency));
        tx.send(Cmd::Board(BoardLighting {
            effect: Effect::Static(Rgb::WHITE), speed: 2, leds: None,
            headers: vec![
                HeaderLighting { led_index: 3, effect: Effect::Spectrum, speed: 4 },
                HeaderLighting { led_index: 4, effect: Effect::Off, speed: 2 },
            ],
        })).unwrap();
        let first = colors_rx.recv_timeout(Duration::from_secs(2)).expect("initial header frame");
        let second = colors_rx.recv_timeout(Duration::from_secs(2)).expect("animated header frame");
        assert_eq!(&second[..3], &[Rgb::WHITE; 3]);
        assert_ne!(first[3], second[3]);
        assert_eq!(second[4], Rgb::BLACK);
        tx.send(Cmd::Effect(Effect::Off, 0)).unwrap();
        loop {
            if colors_rx.recv_timeout(Duration::from_secs(2)).unwrap() == vec![Rgb::BLACK; 5] {
                break;
            }
        }
        assert!(matches!(colors_rx.recv_timeout(Duration::from_millis(180)), Err(std::sync::mpsc::RecvTimeoutError::Timeout)));
        drop(tx);
        worker.join().unwrap();
    }
}
