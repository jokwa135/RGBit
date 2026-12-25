//! User-wired generic USB HID packet-template driver.
//! Allows users to bind any connected USB HID peripheral by VID/PID/UsagePage/Interface
//! and a hex packet template containing `{r}`, `{g}`, `{b}`, and optional `{br}` tokens.

use super::{ColourOrder, DeviceCapabilities, DeviceKind, Effect, RgbDevice, Speed, Transport, Zone};
use crate::color::Rgb;
use anyhow::{anyhow, bail, Result};
use hidapi::{HidApi, HidDevice};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TemplateToken {
    Literal(u8),
    R,
    G,
    B,
    Brightness,
}

/// Parse a space/comma-separated packet template like `"51 28 03 00 00 64 {r} {g} {b}"`.
pub fn parse_template(raw: &str) -> Result<Vec<TemplateToken>> {
    let mut out = Vec::new();
    for part in raw.split(|c: char| c.is_whitespace() || c == ',' || c == ':') {
        let tok = part.trim();
        if tok.is_empty() {
            continue;
        }
        let lower = tok.to_ascii_lowercase();
        match lower.as_str() {
            "{r}" | "r" | "{red}" => out.push(TemplateToken::R),
            "{g}" | "g" | "{green}" => out.push(TemplateToken::G),
            "{b}" | "b" | "{blue}" => out.push(TemplateToken::B),
            "{br}" | "{brightness}" => out.push(TemplateToken::Brightness),
            _ => {
                let hex = lower.strip_prefix("0x").unwrap_or(&lower);
                let byte = u8::from_str_radix(hex, 16)
                    .map_err(|_| anyhow!("Invalid hex token '{tok}' in HID packet template"))?;
                out.push(TemplateToken::Literal(byte));
            }
        }
    }
    if out.is_empty() {
        bail!("HID packet template cannot be empty");
    }
    Ok(out)
}

/// Render a parsed template into a full HID report buffer (report_id + payload padded to report_size).
pub fn render_report(
    tokens: &[TemplateToken],
    report_id: u8,
    report_size: usize,
    color: Rgb,
    order: ColourOrder,
) -> Vec<u8> {
    let [c0, c1, c2] = order.bytes(color);
    let br = color.r.max(color.g).max(color.b);
    let len = report_size.clamp(8, 512) + 1;
    let mut buf = vec![0u8; len];
    buf[0] = report_id;
    for (i, tok) in tokens.iter().enumerate() {
        if i + 1 >= buf.len() {
            break;
        }
        buf[i + 1] = match tok {
            TemplateToken::Literal(b) => *b,
            TemplateToken::R => c0,
            TemplateToken::G => c1,
            TemplateToken::B => c2,
            TemplateToken::Brightness => br,
        };
    }
    buf
}

pub struct CustomHidDevice {
    id: String,
    name: String,
    brand: String,
    kind: DeviceKind,
    vid: u16,
    pid: u16,
    usage_page: u16,
    interface: i32,
    report_id: u8,
    report_size: usize,
    use_feature_report: bool,
    leds: usize,
    order: ColourOrder,
    tokens: Vec<TemplateToken>,
    dev: Option<HidDevice>,
}

impl CustomHidDevice {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: String,
        name: String,
        brand: String,
        kind: DeviceKind,
        vid: u16,
        pid: u16,
        usage_page: u16,
        interface: i32,
        report_id: u8,
        report_size: usize,
        packet_template: &str,
        use_feature_report: bool,
        leds: usize,
        order: ColourOrder,
    ) -> Result<Self> {
        let tokens = parse_template(packet_template)?;
        Ok(Self {
            id,
            name,
            brand,
            kind,
            vid,
            pid,
            usage_page,
            interface,
            report_id,
            report_size: report_size.clamp(8, 512),
            use_feature_report,
            leds: leds.clamp(1, 512),
            order,
            tokens,
            dev: None,
        })
    }

    fn ensure_open(&mut self) -> Result<&HidDevice> {
        if self.dev.is_none() {
            let api = HidApi::new()?;
            let info = api
                .device_list()
                .find(|d| {
                    d.vendor_id() == self.vid
                        && d.product_id() == self.pid
                        && (self.usage_page == 0 || d.usage_page() == self.usage_page)
                        && (self.interface < 0 || d.interface_number() == self.interface)
                })
                .ok_or_else(|| {
                    anyhow!(
                        "USB HID {:04X}:{:04X} not connected",
                        self.vid,
                        self.pid
                    )
                })?;
            self.dev = Some(info.open_device(&api)?);
        }
        Ok(self.dev.as_ref().unwrap())
    }

    fn send_color(&mut self, color: Rgb) -> Result<()> {
        let pkt = render_report(
            &self.tokens,
            self.report_id,
            self.report_size,
            color,
            self.order,
        );
        let use_feat = self.use_feature_report;
        let res = {
            let dev = self.ensure_open()?;
            if use_feat {
                dev.send_feature_report(&pkt).map(|_| ())
            } else {
                dev.write(&pkt).map(|_| ())
            }
        };
        if res.is_err() {
            self.dev = None;
        }
        res.map_err(|e| anyhow!("HID write failed: {e}"))
    }
}

impl RgbDevice for CustomHidDevice {
    fn id(&self) -> String {
        self.id.clone()
    }
    fn name(&self) -> String {
        self.name.clone()
    }
    fn brand(&self) -> String {
        self.brand.clone()
    }
    fn transport(&self) -> Transport {
        Transport::UsbHid
    }
    fn kind(&self) -> DeviceKind {
        self.kind
    }
    fn capabilities(&self) -> DeviceCapabilities {
        DeviceCapabilities {
            direct_rgb: true,
            colour_order: true,
            custom_wired: true,
            identify_blink: true,
            ..Default::default()
        }
    }
    fn zones(&self) -> Vec<Zone> {
        vec![Zone {
            name: "Custom HID".into(),
            leds: self.leds,
        }]
    }
    fn supports_colour_order(&self) -> bool {
        true
    }
    fn set_colour_order(&mut self, order: ColourOrder) {
        self.order = order;
    }
    fn set_leds(&mut self, colors: &[Rgb]) -> Result<()> {
        let c = colors.first().copied().unwrap_or(Rgb::BLACK);
        self.send_color(c)
    }
    fn set_effect(&mut self, effect: Effect, speed: Speed) -> Result<()> {
        let c = crate::engine::frame(effect, speed, 0.0, &[0.0])[0];
        self.send_color(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_parser_and_renderer_substitute_rgb_and_brightness() {
        let tokens = parse_template("51 28 03 00 {r} {g} {b} {br}").unwrap();
        let pkt = render_report(&tokens, 0x00, 64, Rgb::new(10, 200, 50), ColourOrder::Rgb);
        assert_eq!(pkt.len(), 65);
        assert_eq!(&pkt[0..9], &[0x00, 0x51, 0x28, 0x03, 0x00, 10, 200, 50, 200]);

        let grb = render_report(&tokens, 0x02, 16, Rgb::new(10, 200, 50), ColourOrder::Grb);
        assert_eq!(grb.len(), 17);
        assert_eq!(&grb[0..9], &[0x02, 0x51, 0x28, 0x03, 0x00, 200, 10, 50, 200]);
    }
}
