use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Button {
    pub group: String,
    pub name: String,
    pub timings: Vec<u32>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub output: String,
    pub input: String,
    pub buttons: Vec<Button>,
}

fn dir_is_writable(dir: &std::path::Path) -> bool {
    let probe = dir.join(".rgbit-write-probe");
    if std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .is_ok()
    {
        let _ = std::fs::remove_file(&probe);
        true
    } else {
        false
    }
}

impl Config {
    pub fn path() -> PathBuf {
        if let Some(p) = std::env::var_os("RGBIT_IR_CONFIG") {
            return PathBuf::from(p);
        }
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_default();
        if exe_dir.join("ir-config.json").exists() || dir_is_writable(&exe_dir) {
            return exe_dir.join("ir-config.json");
        }
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join("RGBit").join("ir-config.json");
        }
        exe_dir.join("ir-config.json")
    }
    pub fn load() -> Result<Self> {
        let path = Self::path();
        if path.exists() {
            return serde_json::from_slice(&std::fs::read(&path)?)
                .context("Could not read ir-config.json; original file was not changed");
        }
        let legacy = path.with_file_name("config.json");
        if !legacy.exists() {
            return Ok(Self::default());
        }
        let value: serde_json::Value = serde_json::from_slice(&std::fs::read(legacy)?)?;
        Self::from_legacy(&value)
    }
    fn from_legacy(v: &serde_json::Value) -> Result<Self> {
        let mut cfg = Self {
            output: v["ir_output"].as_str().unwrap_or_default().into(),
            input: v["ir_input"].as_str().unwrap_or_default().into(),
            buttons: Vec::new(),
        };
        if let Some(buttons) = v["ir_buttons"].as_array() {
            for b in buttons {
                let old: crate::ir::IrButton = serde_json::from_value(b.clone())?;
                let (group, name) = old.name.split_once('/').unwrap_or(("Fan hub", old.name.as_str()));
                cfg.buttons.push(Button {
                    group: group.into(),
                    name: name.into(),
                    timings: old.timings,
                });
            }
        }
        Ok(cfg)
    }
    pub fn save(&self) -> Result<()> {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.pending");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        // Preserve the previous settings instead of deleting them.
        if path.exists() {
            std::fs::copy(&path, path.with_extension("json.backup"))?;
        }
        std::fs::rename(tmp, path).context("Could not save remote settings")
    }
    pub fn find(&self, name: &str) -> Result<&Button> {
        let found: Vec<_> = self
            .buttons
            .iter()
            .filter(|b| format!("{}/{}", b.group, b.name) == name || b.name == name)
            .collect();
        match found.as_slice() {
            [button] => Ok(*button),
            [] => bail!("No saved button named '{name}'"),
            _ => bail!("Button name is ambiguous; use Remote/Button"),
        }
    }
    pub fn upsert(&mut self, button: Button) -> Result<()> {
        anyhow::ensure!(
            !button.name.trim().is_empty() && !button.group.trim().is_empty(),
            "Remote and button names are required"
        );
        anyhow::ensure!(
            button.name.len() <= 80 && button.group.len() <= 80,
            "Names must be at most 80 bytes"
        );
        anyhow::ensure!(
            !button.name.contains('/') && !button.group.contains('/'),
            "Use separate remote and button names, without slashes"
        );
        validate(&button.timings)?;
        if self
            .buttons
            .iter()
            .any(|b| b.group == button.group && b.name == button.name)
        {
            bail!("That button already exists. Rename it or choose a different name.");
        }
        self.buttons.push(button);
        Ok(())
    }
}

pub fn validate(timings: &[u32]) -> Result<()> {
    anyhow::ensure!((3..=2048).contains(&timings.len()), "Expected 3 to 2048 pulse timings");
    anyhow::ensure!(
        timings.iter().all(|t| *t > 0 && *t <= 5_000_000),
        "Pulse timings must be positive and at most 5 seconds"
    );
    anyhow::ensure!(
        timings.iter().map(|t| *t as u64).sum::<u64>() <= 5_000_000,
        "Signal exceeds the 5-second safety limit"
    );
    Ok(())
}

pub fn import_code(text: &str) -> Result<Vec<u32>> {
    let s = text.trim();
    let words: Vec<_> = s.split_whitespace().collect();
    let timings = if words.first() == Some(&"0000") {
        anyhow::ensure!(words.len() >= 6, "Incomplete Pronto code");
        let values = words
            .iter()
            .map(|w| u16::from_str_radix(w, 16))
            .collect::<std::result::Result<Vec<_>, _>>()
            .context("Invalid Pronto hex word")?;
        let clock = values[1] as f64 * 0.241246;
        anyhow::ensure!(
            clock > 0.0 && (37_000.0..=39_000.0).contains(&(1_000_000.0 / clock)),
            "This sender supports 38 kHz Pronto signals only"
        );
        let count = (values[2] as usize + values[3] as usize) * 2;
        anyhow::ensure!(
            count == values.len() - 4,
            "Pronto pulse count does not match the header"
        );
        values[4..].iter().map(|v| (*v as f64 * clock).round() as u32).collect()
    } else {
        let s = s.strip_prefix("NEC ").or_else(|| s.strip_prefix("nec ")).unwrap_or(s);
        let hex = s.strip_prefix("0x").unwrap_or(s).replace(' ', "");
        anyhow::ensure!(
            hex.len() == 8,
            "Enter NEC plus 8 hex digits, or a complete 0000 Pronto code"
        );
        let code = u32::from_str_radix(&hex, 16).context("Invalid NEC hex code")?;
        let bytes = code.to_be_bytes();
        anyhow::ensure!(bytes[2] ^ bytes[3] == 255, "NEC command and inverse do not match");
        let mut timings = vec![9000, 4500];
        for byte in bytes {
            for bit in 0..8 {
                timings.push(560);
                timings.push(if byte & (1 << bit) != 0 { 1690 } else { 560 });
            }
        }
        timings.push(560);
        timings
    };
    validate(&timings)?;
    Ok(timings)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nec_byte_order_and_inverse_validation() {
        let t = import_code("NEC 00 FF 45 BA").unwrap();
        assert_eq!(t.len(), 67);
        assert_eq!(&t[..4], &[9000, 4500, 560, 560]);
        assert_eq!(t[2 + 8 * 2 + 1], 1690);
        assert!(import_code("NEC 00FF4500").is_err());
    }
    #[test]
    fn pronto_requires_supported_carrier_and_exact_length() {
        assert!(import_code("0000 006D 0002 0000 0156 00AB 0015 0015").is_ok());
        assert!(import_code("0000 006D 0002 0000 0156").is_err());
        assert!(import_code("0000 0010 0002 0000 0156 00AB 0015 0015").is_err());
    }
    #[test]
    fn legacy_migration_keeps_codes_and_audio_choices() {
        let c=Config::from_legacy(&serde_json::json!({"ir_output":"Rear output","ir_input":"Mic","ir_buttons":[{"name":"Power","timings":[9000,4500,560]}]})).unwrap();
        assert_eq!(c.output, "Rear output");
        assert_eq!(c.buttons[0].group, "Fan hub");
        assert_eq!(c.buttons[0].timings, vec![9000, 4500, 560]);
    }
    #[test]
    fn qualified_lookup_rejects_ambiguous_names() {
        let mut c = Config::default();
        for group in ["Fan hub", "TV"] {
            c.upsert(Button {
                group: group.into(),
                name: "Power".into(),
                timings: vec![9000, 4500, 560],
            })
            .unwrap();
        }
        assert!(c.find("Power").is_err());
        assert_eq!(c.find("TV/Power").unwrap().group, "TV");
        assert!(c.upsert(c.buttons[0].clone()).is_err());
    }
    #[test]
    fn malformed_and_unbounded_signals_are_rejected() {
        assert!(validate(&[]).is_err());
        assert!(validate(&[1, 0, 1]).is_err());
        assert!(validate(&[3_000_000, 3_000_000, 1]).is_err());
    }
}
