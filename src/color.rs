use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const BLACK: Rgb = Rgb::new(0, 0, 0);
    pub const WHITE: Rgb = Rgb::new(255, 255, 255);

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Hue in degrees (0..360), full saturation and value.
    pub fn from_hue(h: f32) -> Self {
        let h = h.rem_euclid(360.0) / 60.0;
        let x = 1.0 - (h % 2.0 - 1.0).abs();
        let (r, g, b) = match h as u32 {
            0 => (1.0, x, 0.0),
            1 => (x, 1.0, 0.0),
            2 => (0.0, 1.0, x),
            3 => (0.0, x, 1.0),
            4 => (x, 0.0, 1.0),
            _ => (1.0, 0.0, x),
        };
        Self::new((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
    }

    pub fn scale(self, k: f32) -> Self {
        let f = |c: u8| ((c as f32) * k).round().clamp(0.0, 255.0) as u8;
        Self::new(f(self.r), f(self.g), f(self.b))
    }

    /// Increase output without clipping one channel and changing the hue.
    pub fn brightness(self, level: f32) -> Self {
        let peak = self.r.max(self.g).max(self.b);
        if peak == 0 {
            return self;
        }
        let level = if level.is_finite() { level.clamp(0.0, 2.0) } else { 1.0 };
        self.scale(level.min(255.0 / peak as f32))
    }
}

/// Per-LED colour correction: each channel is multiplied by its gain (0.0..=1.0).
/// Used for keys whose LEDs are weaker in one channel (e.g. dim blue).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gain {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl Default for Gain {
    fn default() -> Self {
        Self { r: 1.0, g: 1.0, b: 1.0 }
    }
}

impl Gain {
    pub fn apply(&self, c: Rgb) -> Rgb {
        let f = |v: u8, k: f32| ((v as f32) * k.clamp(0.0, 1.0)).round() as u8;
        Rgb::new(f(c.r, self.r), f(c.g, self.g), f(c.b, self.b))
    }

    pub fn is_identity(&self) -> bool {
        self.r >= 0.999 && self.g >= 0.999 && self.b >= 0.999
    }
}
