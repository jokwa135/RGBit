//! Opt-in live lighting inputs. No microphone, disk recording or network access.
use crate::color::Rgb;
use anyhow::{ensure, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Mode {
    #[default]
    AudioPulse,
    AudioColor,
    Screen,
    Temperature,
}
#[derive(Clone)]
struct AudioValue {
    level: f32,
    hue: f32,
    at: Instant,
    error: Option<String>,
}
pub struct LiveInput {
    pub mode: Mode,
    pub low: f32,
    pub high: f32,
    pub color: Rgb,
    audio: Arc<Mutex<AudioValue>>,
    _stream: Option<cpal::Stream>,
}
/// RMS controls brightness; weighted band energy controls hue.
fn spectrum(samples: &[f32], rate: f32) -> (f32, f32) {
    if samples.is_empty() {
        return (0.0, 0.0);
    }
    let n = samples.len().min(1024);
    let data = &samples[..n];
    let rms = (data.iter().map(|v| v * v).sum::<f32>() / n as f32).sqrt();
    let mut energies = [0.0f32; 3];
    for (band, freq) in [120.0, 800.0, 4000.0].iter().enumerate() {
        let coeff = 2.0 * (std::f32::consts::TAU * freq / rate).cos();
        let (mut a, mut b) = (0.0, 0.0);
        for (i, x) in data.iter().enumerate() {
            let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos();
            let q = x * w + coeff * a - b;
            b = a;
            a = q;
        }
        energies[band] = (a * a + b * b - coeff * a * b).max(0.0);
    }
    let sum = energies.iter().sum::<f32>();
    let hue = if sum > 1e-9 {
        (energies[1] * 120.0 + energies[2] * 240.0) / sum
    } else {
        0.0
    };
    ((rms * 5.0).clamp(0.0, 1.0), hue)
}
impl LiveInput {
    pub fn start(mode: Mode, color: Rgb, low: f32, high: f32) -> Result<Self> {
        ensure!(
            low.is_finite() && high.is_finite() && high > low,
            "Temperature thresholds must be ordered"
        );
        let audio = Arc::new(Mutex::new(AudioValue {
            level: 0.0,
            hue: 0.0,
            at: Instant::now(),
            error: None,
        }));
        let stream = if matches!(mode, Mode::AudioPulse | Mode::AudioColor) {
            let device = cpal::default_host()
                .default_output_device()
                .context("No default audio output")?;
            let config = device.default_output_config()?;
            ensure!(
                config.sample_format() == cpal::SampleFormat::F32,
                "Audio output must support float loopback"
            );
            let channels = config.channels() as usize;
            let rate = config.sample_rate() as f32;
            let data = audio.clone();
            let error = audio.clone();
            let mut mono = Vec::with_capacity(1024);
            // WASAPI input on an output endpoint uses loopback, not the microphone.
            let stream = device.build_input_stream(
                config.config(),
                move |samples: &[f32], _| {
                    for frame in samples.chunks(channels) {
                        mono.push(frame.iter().sum::<f32>() / channels as f32);
                        if mono.len() == 1024 {
                            let (level, hue) = spectrum(&mono, rate);
                            mono.clear();
                            if let Ok(mut v) = data.lock() {
                                v.level = level;
                                v.hue = hue;
                                v.at = Instant::now();
                            }
                        }
                    }
                },
                move |e| {
                    if let Ok(mut v) = error.lock() {
                        v.error = Some(format!("Audio loopback: {e}"));
                    }
                },
                None,
            )?;
            stream.play()?;
            Some(stream)
        } else {
            None
        };
        Ok(Self {
            mode,
            color,
            low,
            high,
            audio,
            _stream: stream,
        })
    }
    pub fn frame(&self, temperature: Option<f32>) -> Result<Rgb> {
        match self.mode {
            Mode::Screen => screen_color(),
            Mode::Temperature => {
                let t = temperature.context("CPU temperature unavailable; live lighting paused")?;
                Ok(temperature_color(t, self.low, self.high))
            }
            Mode::AudioPulse | Mode::AudioColor => {
                let v = self.audio.lock().unwrap();
                if let Some(e) = &v.error {
                    anyhow::bail!("{e}");
                }
                let level = if v.at.elapsed() > Duration::from_millis(500) {
                    0.0
                } else {
                    v.level
                };
                Ok(if self.mode == Mode::AudioPulse {
                    self.color
                } else {
                    Rgb::from_hue(v.hue)
                }
                .scale(level))
            }
        }
    }
}
fn temperature_color(t: f32, low: f32, high: f32) -> Rgb {
    let k = ((t - low) / (high - low)).clamp(0.0, 1.0);
    Rgb::from_hue((1.0 - k) * 240.0)
}
fn screen_color() -> Result<Rgb> {
    use windows_sys::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC, CLR_INVALID};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    unsafe {
        let dc = GetDC(std::ptr::null_mut());
        ensure!(!dc.is_null(), "Desktop capture unavailable");
        let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let mut sums = [0u32; 3];
        let mut count = 0;
        for y in 0..5 {
            for x in 0..5 {
                let c = GetPixel(dc, w * (2 * x + 1) / 10, h * (2 * y + 1) / 10);
                if c != CLR_INVALID {
                    sums[0] += c & 255;
                    sums[1] += (c >> 8) & 255;
                    sums[2] += (c >> 16) & 255;
                    count += 1;
                }
            }
        }
        ReleaseDC(std::ptr::null_mut(), dc);
        ensure!(count > 0, "No desktop pixels available");
        Ok(Rgb::new(
            (sums[0] / count) as u8,
            (sums[1] / count) as u8,
            (sums[2] / count) as u8,
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires an interactive Windows desktop and default audio output; no HID writes"]
    fn live_inputs_open_and_release() {
        let audio = LiveInput::start(Mode::AudioPulse, Rgb::WHITE, 40.0, 80.0).unwrap();
        std::thread::sleep(Duration::from_millis(250));
        println!("Audio loopback sample: {:?}", audio.frame(None).unwrap());
        drop(audio);
        println!("Desktop sample: {:?}", screen_color().unwrap());
    }
    #[test]
    fn silence_and_temperature_boundaries() {
        assert_eq!(spectrum(&[0.0; 1024], 48000.0).0, 0.0);
        assert_eq!(temperature_color(100.0, 40.0, 80.0), Rgb::new(255, 0, 0));
    }
    #[test]
    fn audio_color_distinguishes_low_and_high_bands() {
        let tone = |f: f32| -> Vec<f32> {
            (0..1024)
                .map(|i| 0.1 * (std::f32::consts::TAU * f * i as f32 / 48000.0).sin())
                .collect()
        };
        let low = spectrum(&tone(120.0), 48000.0);
        let high = spectrum(&tone(4000.0), 48000.0);
        assert!(low.0 > 0.1 && high.0 > 0.1);
        assert!(high.1 > low.1 + 100.0);
    }
}
