//! ASUS ROG Falchion Ace (USB 0B05:1A64), Aura "TUF keyboard" HID protocol.
//! Protocol from OpenRGB AsusAuraTUFKeyboardController; key codes and the
//! 20 ms per-packet pacing were verified on the real keyboard.

use super::{DeviceCapabilities, DeviceKind, Effect, RgbDevice, Speed, Transport, Zone};
use crate::color::{Gain, Rgb};
use anyhow::{anyhow, Result};
use std::collections::HashMap;
use std::time::Duration;

pub const VID: u16 = 0x0B05;
pub const PID: u16 = 0x1A64;

/// The keyboard acks instantly but drops packets that arrive within ~20 ms.
const PACKET_GAP: Duration = Duration::from_millis(20);

/// One physical key: LED code, label and position on a 16-unit-wide grid.
pub struct Key {
    pub code: u8,
    pub label: &'static str,
    pub x: f32,
    pub y: f32,
    pub w: f32,
}

macro_rules! row {
    ($y:expr; $( ($code:expr, $label:expr, $w:expr) ),* $(,)?) => {{
        let mut x = 0.0f32;
        let mut v = Vec::new();
        $( v.push(Key { code: $code, label: $label, x, y: $y, w: $w }); x += $w; )*
        let _ = x;
        v
    }};
}

/// US layout, 68 keys. Codes = column * 8 + row, confirmed by per-key calibration.
pub fn layout() -> Vec<Key> {
    let mut k = Vec::with_capacity(68);
    k.extend(row![0.0;
        (0x00,"Esc",1.0),(0x08,"1",1.0),(0x10,"2",1.0),(0x18,"3",1.0),(0x20,"4",1.0),(0x28,"5",1.0),
        (0x30,"6",1.0),(0x38,"7",1.0),(0x40,"8",1.0),(0x48,"9",1.0),(0x50,"0",1.0),(0x58,"-",1.0),
        (0x60,"=",1.0),(0x68,"Bksp",2.0),(0x70,"Ins",1.0)]);
    k.extend(row![1.0;
        (0x01,"Tab",1.5),(0x09,"Q",1.0),(0x11,"W",1.0),(0x19,"E",1.0),(0x21,"R",1.0),(0x29,"T",1.0),
        (0x31,"Y",1.0),(0x39,"U",1.0),(0x41,"I",1.0),(0x49,"O",1.0),(0x51,"P",1.0),(0x59,"[",1.0),
        (0x61,"]",1.0),(0x69,"\\",1.5),(0x71,"Del",1.0)]);
    k.extend(row![2.0;
        (0x02,"Caps",1.75),(0x0A,"A",1.0),(0x12,"S",1.0),(0x1A,"D",1.0),(0x22,"F",1.0),(0x2A,"G",1.0),
        (0x32,"H",1.0),(0x3A,"J",1.0),(0x42,"K",1.0),(0x4A,"L",1.0),(0x52,";",1.0),(0x5A,"'",1.0),
        (0x6A,"Enter",2.25),(0x72,"PgUp",1.0)]);
    k.extend(row![3.0;
        (0x03,"Shift",2.25),(0x13,"Z",1.0),(0x1B,"X",1.0),(0x23,"C",1.0),(0x2B,"V",1.0),(0x33,"B",1.0),
        (0x3B,"N",1.0),(0x43,"M",1.0),(0x4B,",",1.0),(0x53,".",1.0),(0x5B,"/",1.0),(0x63,"Shift",1.75),
        (0x6B,"Up",1.0),(0x73,"PgDn",1.0)]);
    k.extend(row![4.0;
        (0x04,"Ctrl",1.25),(0x0C,"Win",1.25),(0x14,"Alt",1.25),(0x34,"Space",6.25),(0x4C,"Alt",1.0),
        (0x54,"Fn",1.0),(0x5C,"Ctrl",1.0),(0x64,"Left",1.0),(0x6C,"Down",1.0),(0x74,"Right",1.0)]);
    k
}

pub struct Falchion {
    dev: hidapi::HidDevice,
    serial: String,
    codes: Vec<u8>,
    /// Per-key correction by LED code.
    pub gains: HashMap<u8, Gain>,
}

impl Falchion {
    pub fn open(api: &hidapi::HidApi) -> Result<Self> {
        let info = api
            .device_list()
            .find(|d| {
                d.vendor_id() == VID
                    && d.product_id() == PID
                    && d.interface_number() == 1
                    && d.usage_page() == 0xFF00
            })
            .ok_or_else(|| anyhow!("Falchion Ace not found"))?;
        let dev = info.open_device(api)?;
        dev.set_blocking_mode(false)?;
        let serial = info.serial_number().unwrap_or("").to_string();
        Ok(Self { dev, serial, codes: layout().iter().map(|k| k.code).collect(), gains: HashMap::new() })
    }

    fn drain(&self) {
        let mut buf = [0u8; 65];
        while matches!(self.dev.read(&mut buf), Ok(n) if n > 0) {}
    }

    fn send(&self, body: &[u8]) -> Result<()> {
        let mut buf = [0u8; 65];
        buf[1..1 + body.len()].copy_from_slice(body);
        self.drain();
        self.dev.write(&buf)?;
        std::thread::sleep(PACKET_GAP);
        Ok(())
    }

    /// Direct-mode colours by LED code, 15 keys per packet.
    pub fn send_codes(&self, entries: &[(u8, Rgb)]) -> Result<()> {
        for chunk in entries.chunks(15) {
            let mut body = vec![0xC0, 0x81, chunk.len() as u8, 0x00];
            for (code, c) in chunk {
                body.extend_from_slice(&[*code, c.r, c.g, c.b]);
            }
            self.send(&body)?;
        }
        Ok(())
    }

    /// Write the current mode to the keyboard's flash so it survives power-off.
    /// Not called automatically: flash has limited write cycles.
    pub fn save_to_flash(&self) -> Result<()> {
        self.send(&[0x50, 0x55])
    }

    pub fn codes(&self) -> &[u8] {
        &self.codes
    }
}

/// Keyboard speed scale: 255 = slowest .. 0 = fastest (OpenRGB default 30).
fn kb_speed(s: Speed) -> u8 {
    [200, 120, 60, 30, 10][s.min(4) as usize]
}

impl RgbDevice for Falchion {
    fn peripheral(&mut self, action: &super::peripheral::Action) -> Result<super::peripheral::Snapshot> {
        super::peripheral::execute(&self.dev, true, action)
    }
    fn id(&self) -> String {
        format!("falchion-ace-{}", self.serial)
    }
    fn name(&self) -> String {
        "ROG Falchion Ace".into()
    }
    fn brand(&self) -> String {
        "ASUS ROG".into()
    }
    fn transport(&self) -> Transport {
        Transport::UsbHid
    }
    fn model_key(&self) -> Option<String> {
        Some("falchion_ace".into())
    }
    fn kind(&self) -> DeviceKind {
        DeviceKind::Keyboard
    }
    fn capabilities(&self) -> DeviceCapabilities {
        DeviceCapabilities {
            direct_rgb: true,
            hardware_effects: true,
            per_key: true,
            key_remap: true,
            native_lighting: true,
            identify_blink: true,
            ..Default::default()
        }
    }
    fn zones(&self) -> Vec<Zone> {
        vec![Zone { name: "Keys".into(), leds: self.codes.len() }]
    }

    fn led_positions(&self) -> Vec<f32> {
        layout().iter().map(|k| (k.x + k.w / 2.0) / 16.0).collect()
    }

    fn set_gains(&mut self, gains: &std::collections::BTreeMap<u8, Gain>) {
        self.gains = gains.iter().map(|(k, v)| (*k, *v)).collect();
    }

    fn set_leds(&mut self, colors: &[Rgb]) -> Result<()> {
        let entries: Vec<(u8, Rgb)> = self
            .codes
            .iter()
            .zip(colors)
            .map(|(&code, &c)| (code, self.gains.get(&code).map_or(c, |g| g.apply(c))))
            .collect();
        self.send_codes(&entries)
    }

    fn set_effect(&mut self, effect: Effect, speed: Speed) -> Result<()> {
        // Solid colours go through direct mode so per-key correction applies.
        let (mode, color) = match effect {
            Effect::Off => return self.set_leds(&vec![Rgb::BLACK; self.codes.len()]),
            Effect::Static(c) => return self.set_leds(&vec![c; self.codes.len()]),
            Effect::Breathing(c) => (1u8, Some(c)),
            Effect::Spectrum => (2, None),
            Effect::Wave => (4, None),
            other @ (Effect::Strobe(_)
            | Effect::Jump
            | Effect::Fade
            | Effect::StarryNight(_)
            | Effect::Comet(_)
            | Effect::FlashDash(_)) => {
                return self.set_leds(&vec![other.still_color(); self.codes.len()])
            }
        };
        // 51 2C mode 00 speed brightness color_mode direction 02 ...
        let mut body = vec![0x51, 0x2C, mode, 0x00, kb_speed(speed), 100, 0x00, 0x00, 0x02];
        match (mode, color) {
            (4, _) => {
                // Rainbow wave: count, then [position %, r, g, b] per colour.
                let hues = [0.0, 60.0, 120.0, 180.0, 240.0, 300.0];
                body.push(hues.len() as u8);
                for (i, h) in hues.iter().enumerate() {
                    let c = Rgb::from_hue(*h);
                    let pos = (100.0 / hues.len() as f32 * (i + 1) as f32) as u8;
                    body.extend_from_slice(&[pos, c.r, c.g, c.b]);
                }
            }
            (_, Some(c)) => body.extend_from_slice(&[c.r, c.g, c.b]),
            _ => {}
        }
        self.send(&body)
    }
}
