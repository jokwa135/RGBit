//! Infrared through the sound card: an IR LED wired across the Left and Right wires
//! of a 3.5 mm plug.
//!
//! * Send (plugged into an output jack): Left and Right play the same 38 kHz square
//!   wave with opposite sign, so the LED sees double the swing and lights on every
//!   cycle. Needs a 96 kHz+ output for 38 kHz. At 48 kHz we fall back to 19 kHz per
//!   channel, which only works with two LEDs wired back-to-back.
//! * Record (plugged into the mic jack): the LED works as a weak light sensor. The
//!   38 kHz carrier is filtered out by the sound card, but the on/off envelope of
//!   each burst survives; we threshold it into mark/space timings.

use anyhow::{anyhow, bail, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IrButton {
    pub name: String,
    /// Alternating mark/space durations in microseconds, starting with a mark.
    pub timings: Vec<u32>,
}

pub fn output_devices() -> Vec<String> {
    let host = cpal::default_host();
    host.output_devices()
        .map(|it| {
            it.filter_map(|d| d.description().ok().map(|x| x.name().to_string()))
                .collect()
        })
        .unwrap_or_default()
}

pub fn input_devices() -> Vec<String> {
    let host = cpal::default_host();
    host.input_devices()
        .map(|it| {
            it.filter_map(|d| d.description().ok().map(|x| x.name().to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn find(name: &str, output: bool) -> Result<cpal::Device> {
    let host = cpal::default_host();
    let mut it: Box<dyn Iterator<Item = cpal::Device>> = if output {
        Box::new(host.output_devices()?)
    } else {
        Box::new(host.input_devices()?)
    };
    it.find(|d| d.description().map(|x| x.name() == name).unwrap_or(false))
        .ok_or_else(|| anyhow!("audio device '{name}' not found (is the plug in?)"))
}

/// What the output can do, for the UI.
pub fn output_info(name: &str) -> Result<String> {
    let d = find(name, true)?;
    let c = d.default_output_config()?;
    let rate = c.sample_rate();
    let mode = if rate >= 96_000 {
        "38 kHz direct (1 or 2 LEDs)"
    } else {
        "19 kHz (needs 2 LEDs back-to-back)"
    };
    Ok(format!("{} Hz, {} channels: {mode}", rate, c.channels()))
}

/// Plays the given mark/space timings as IR. Blocks until done.
pub fn send(device: &str, timings: &[u32]) -> Result<()> {
    anyhow::ensure!(
        !timings.is_empty()
            && timings.len() <= 2048
            && timings.iter().all(|v| *v > 0)
            && timings.iter().map(|v| *v as u64).sum::<u64>() <= 5_000_000,
        "IR signal exceeds safe limits"
    );
    let d = find(device, true)?;
    let cfg = d.default_output_config()?;
    if cfg.sample_format() != cpal::SampleFormat::F32 {
        bail!(
            "output format {:?} not supported (expected 32-bit float)",
            cfg.sample_format()
        );
    }
    let rate = cfg.sample_rate() as f64;
    let channels = cfg.channels() as usize;
    anyhow::ensure!(channels >= 2, "The IR cable requires a stereo output");
    anyhow::ensure!(
        rate >= 48_000.0,
        "IR transmission requires an output of at least 48 kHz"
    );
    // 5.1/7.1: use the rear pair (black jack). Stereo: front pair.
    let (left, right) = if channels >= 6 { (4, 5) } else { (0, 1) };
    let carrier = if rate >= 96_000.0 { 38_000.0 } else { 19_000.0 };

    // Build the mono IR waveform (+1/-1 square during marks, 0 during spaces).
    let mut wave: Vec<f32> = Vec::new();
    let lead_in = (rate * 0.02) as usize; // let the output wake up
    wave.resize(lead_in, 0.0);
    let mut t = 0.0f64;
    for (i, us) in timings.iter().enumerate() {
        let n = (*us as f64 * rate / 1e6).round() as usize;
        for _ in 0..n {
            let v = if i % 2 == 0 {
                if (t * carrier).fract() < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            } else {
                0.0
            };
            wave.push(v);
            t += 1.0 / rate;
        }
    }
    wave.resize(wave.len() + (rate * 0.05) as usize, 0.0);

    let total = wave.len();
    let wave = Arc::new(wave);
    let pos = Arc::new(Mutex::new(0usize));
    let (w, p) = (wave.clone(), pos.clone());
    let stream_error = Arc::new(Mutex::new(None::<String>));
    let callback_error = stream_error.clone();
    let stream = d.build_output_stream(
        cfg.config(),
        move |out: &mut [f32], _| {
            let mut i = p.lock().unwrap();
            for frame in out.chunks_mut(channels) {
                let v = w.get(*i).copied().unwrap_or(0.0);
                for s in frame.iter_mut() {
                    *s = 0.0;
                }
                if left < frame.len() && right < frame.len() {
                    frame[left] = v;
                    frame[right] = -v;
                }
                *i += 1;
            }
        },
        move |e| {
            *callback_error.lock().unwrap() = Some(e.to_string());
        },
        None,
    )?;
    stream.play()?;
    let secs = total as f64 / rate + 0.15;
    std::thread::sleep(Duration::from_secs_f64(secs));
    drop(stream);
    if let Some(error) = stream_error.lock().unwrap().as_ref() {
        bail!("Audio output failed: {error}");
    }
    Ok(())
}

/// A steady carrier for `secs` seconds, for checking the LED with a phone camera.
pub fn test_carrier(device: &str, secs: f32) -> Result<()> {
    send(device, &[(secs * 1e6) as u32])
}

/// Records `secs` seconds from the input and extracts IR mark/space timings.
pub fn record(device: &str, secs: f32) -> Result<Vec<u32>> {
    let d = find(device, false)?;
    let cfg = d.default_input_config()?;
    if cfg.sample_format() != cpal::SampleFormat::F32 {
        bail!(
            "input format {:?} not supported (expected 32-bit float)",
            cfg.sample_format()
        );
    }
    let rate = cfg.sample_rate() as f64;
    let channels = cfg.channels() as usize;
    let buf = Arc::new(Mutex::new(Vec::<f32>::new()));
    let b = buf.clone();
    let stream_error = Arc::new(Mutex::new(None::<String>));
    let callback_error = stream_error.clone();
    let stream = d.build_input_stream(
        cfg.config(),
        move |data: &[f32], _| {
            let mut v = b.lock().unwrap();
            // Left minus right: the LED sits across both wires.
            for f in data.chunks(channels) {
                let l = f[0];
                let r = if channels > 1 { f[1] } else { 0.0 };
                v.push(l - r);
            }
        },
        move |e| {
            *callback_error.lock().unwrap() = Some(e.to_string());
        },
        None,
    )?;
    stream.play()?;
    std::thread::sleep(Duration::from_secs_f32(secs));
    drop(stream);
    if let Some(error) = stream_error.lock().unwrap().as_ref() {
        bail!("Audio recording failed: {error}");
    }
    let samples = buf.lock().unwrap().clone();
    decode_envelope(&samples, rate)
}

/// Turn a recording into mark/space timings.
fn decode_envelope(x: &[f32], rate: f64) -> Result<Vec<u32>> {
    anyhow::ensure!(
        x.iter().all(|v| v.is_finite()),
        "Audio recording contains invalid samples"
    );
    if x.len() < 100 {
        bail!("nothing recorded");
    }
    // Distance from the resting level (median: a button press is ~70 ms of a 3 s
    // recording), then smooth over ~150 µs to get the burst envelope.
    let rest = {
        let mut v: Vec<f32> = x.to_vec();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v[v.len() / 2] as f64
    };
    let smooth_n = ((rate * 0.00015) as usize).max(1);
    let hp: Vec<f64> = x.iter().map(|v| (*v as f64 - rest).abs()).collect();
    let mut env = Vec::with_capacity(hp.len());
    let mut s = 0.0f64;
    for i in 0..hp.len() {
        s += hp[i];
        if i >= smooth_n {
            s -= hp[i - smooth_n];
        }
        env.push(s / smooth_n as f64);
    }
    let peak = env.iter().cloned().fold(0.0, f64::max);
    let noise = {
        let mut v = env.clone();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v[v.len() / 2]
    };
    if peak < noise * 4.0 || peak < 1e-4 {
        bail!("no IR signal found: hold the remote right against the LED and press the button");
    }
    let thr = noise + (peak - noise) * 0.35;

    // Edges -> durations.
    let us_per = 1e6 / rate;
    let mut out: Vec<u32> = Vec::new();
    let mut state = false;
    let mut run = 0usize;
    let mut started = false;
    for e in &env {
        let on = *e > thr;
        if on != state {
            if started {
                out.push((run as f64 * us_per) as u32);
            }
            started = true;
            state = on;
            run = 0;
        }
        run += 1;
        // A space longer than 60 ms ends the signal. Shorter gaps are kept, because many
        // AC remotes send their state in two or three parts 10-40 ms apart.
        if started && !state && run as f64 * us_per > 60_000.0 {
            break;
        }
    }
    // Merge glitches shorter than 150 µs into neighbours.
    let mut merged: Vec<u32> = Vec::new();
    for d in out {
        if d < 150 && !merged.is_empty() {
            *merged.last_mut().unwrap() += d;
        } else {
            merged.push(d);
        }
    }
    if merged.len() % 2 == 0 {
        merged.pop(); // end on a mark
    }
    if merged.len() < 3 {
        bail!("signal too short to be a remote button; try again closer");
    }
    Ok(merged)
}

/// NEC protocol decode for display ("address 0x00, command 0x45"). None if not NEC.
pub fn describe(t: &[u32]) -> String {
    let near = |v: u32, target: u32| (v as i64 - target as i64).unsigned_abs() < target as u64 * 35 / 100 + 150;
    if t.len() >= 67 && near(t[0], 9000) && near(t[1], 4500) {
        let mut bits: u32 = 0;
        for i in 0..32 {
            let space = t[3 + i * 2];
            if near(space, 1690) {
                bits |= 1 << i;
            } else if !near(space, 560) {
                return format!("{} pulses (raw)", t.len());
            }
        }
        let (a, na, c, nc) = (
            bits & 0xFF,
            (bits >> 8) & 0xFF,
            (bits >> 16) & 0xFF,
            (bits >> 24) & 0xFF,
        );
        let ok = c ^ nc == 0xFF;
        return format!(
            "NEC address 0x{:02X}{}, command 0x{c:02X}{}",
            a,
            if a ^ na == 0xFF {
                String::new()
            } else {
                format!("{na:02X}")
            },
            if ok { "" } else { " (check failed)" }
        );
    }
    format!("{} pulses (raw)", t.len())
}
