//! Bounded ASUS peripheral transactions. Protocol reference: G-Helper v0.288
//! (GPL-3.0), Peripherals/Mouse/AsusMouse.cs and Keyboard/AsusKeyboard.cs.
//! No transaction runs at startup. Input changes require an explicit UI action.
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NativeLighting {
    pub mode: u8,
    pub zone: u8,
    pub brightness: u8,
    pub colors: [[u8; 3]; 3],
    pub dual: bool,
    pub random: bool,
    pub reverse: bool,
    pub speed: u8,
}
impl Default for NativeLighting {
    fn default() -> Self {
        Self {
            mode: 0,
            zone: 3,
            brightness: 100,
            colors: [[0, 120, 255], [255, 80, 0], [0, 0, 0]],
            dual: false,
            random: false,
            reverse: false,
            speed: 1,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroStep {
    pub key: u8,
    pub press: bool,
    pub delay_ms: u16,
}

#[derive(Clone, Debug)]
pub enum Action {
    Inspect,
    MouseBinding {
        slot: u8,
        destination: u16,
    },
    MouseBindingChecked {
        slot: u8,
        destination: u16,
        profile: u8,
        bindings: [u16; 8],
    },
    RestorePrevious {
        profile: u8,
        bindings: [u16; 8],
    },
    KeyboardBinding {
        source: u8,
        destination: u16,
    },
    KeyboardCombo {
        source: u8,
        keys: Vec<u8>,
    },
    KeyboardMacro {
        source: u8,
        steps: Vec<MacroStep>,
    },
    Profile(u8),
    Dpi {
        stage: u8,
        value: u16,
    },
    DpiStage(u8),
    Polling(u8),
    Angle(bool),
    Debounce(u8),
    LiftOff {
        high: bool,
        reset_calibration_confirmed: bool,
    },
    Power {
        sleep: u8,
        warning: u8,
    },
    Lighting(NativeLighting),
}
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub notes: Vec<String>,
    pub restore_available: bool,
    pub profile: Option<u8>,
    pub profile_total: Option<u8>,
    pub current_effect: Option<u8>,
    pub dpi_stage: Option<u8>,
    pub dpi: Option<[u16; 4]>,
    pub polling: Option<u8>,
    pub angle: Option<bool>,
    pub debounce: Option<u8>,
    pub lift_off: Option<u8>,
    pub battery: Option<u8>,
    pub charging: Option<bool>,
    pub sleep: Option<u8>,
    pub warning: Option<u8>,
    pub bindings: Option<[u16; 8]>,
    pub lighting: Vec<NativeLighting>,
}
pub const BUTTONS: [(u16, &str); 8] = [
    (0x1f0, "Left click"),
    (0x1f1, "Right click"),
    (0x1f2, "Wheel click"),
    (0x1e4, "Side back"),
    (0x1e5, "Side forward"),
    (0x1e6, "DPI button"),
    (0x1e8, "Scroll up"),
    (0x1e9, "Scroll down"),
];

/// Reports include report ID 0, matching hidapi's Windows output contract.
fn report(body: &[u8]) -> [u8; 65] {
    let mut packet = [0; 65];
    packet[1..body.len() + 1].copy_from_slice(body);
    packet
}

pub fn packets(keyboard: bool, action: &Action) -> Result<Vec<[u8; 65]>> {
    let mut bodies: Vec<Vec<u8>> = Vec::new();
    match action {
        Action::Inspect | Action::MouseBindingChecked { .. } | Action::RestorePrevious { .. } => {
            bail!("This action requires a guarded transaction")
        }
        Action::MouseBinding { slot, destination } => {
            ensure!(!keyboard, "Mouse action on keyboard");
            let source = BUTTONS.get(*slot as usize).context("Invalid button")?.0;
            let [a, b] = source.to_le_bytes();
            let [c, d] = destination.to_le_bytes();
            bodies.push(vec![0x51, 0x21, 0, 0, a, b, c, d]);
        }
        Action::KeyboardBinding {
            source,
            destination,
        } => {
            ensure!(
                keyboard && *source != 0 && *destination != 0,
                "Invalid keyboard binding"
            );
            let [a, b] = destination.to_le_bytes();
            bodies.push(vec![0x51, 0x20, *source, 0, a, b]);
        }
        Action::KeyboardCombo { source, keys } => {
            ensure!(
                keyboard
                    && *source != 0
                    && !keys.is_empty()
                    && keys.len() <= 4
                    && !keys.contains(&0),
                "Invalid shortcut"
            );
            bodies.push(vec![0x51, 0x18, 2, 0, *source]);
            let mut records: Vec<[u8; 4]> = keys.iter().map(|k| [*k, 2, 0, 0]).collect();
            records.extend(keys.iter().rev().map(|k| [*k, 1, 0, 0]));
            records.push([0xff, 0, 0, 0]);
            for (i, chunk) in records.chunks(4).enumerate() {
                let mut b = vec![0x53, *source, chunk.len() as u8, u8::from(i > 0)];
                for r in chunk {
                    b.extend_from_slice(r);
                }
                bodies.push(b);
            }
        }
        Action::KeyboardMacro { source, steps } => {
            ensure!(
                keyboard
                    && *source != 0
                    && !steps.is_empty()
                    && steps.len() <= 60
                    && steps.iter().all(|s| s.key != 0),
                "Invalid macro sequence"
            );
            bodies.push(vec![0x51, 0x18, 2, 0, *source]);
            let mut records: Vec<[u8; 4]> = steps
                .iter()
                .map(|s| {
                    let [d_lo, d_hi] = s.delay_ms.to_le_bytes();
                    [s.key, if s.press { 2 } else { 1 }, d_lo, d_hi]
                })
                .collect();
            records.push([0xff, 0, 0, 0]);
            for (i, chunk) in records.chunks(15).enumerate() {
                let mut b = vec![0x53, *source, chunk.len() as u8, u8::from(i > 0)];
                for r in chunk {
                    b.extend_from_slice(r);
                }
                bodies.push(b);
            }
        }
        Action::Profile(p) => {
            ensure!(*p < if keyboard { 6 } else { 5 }, "Invalid profile");
            bodies.push(if keyboard {
                vec![0x51, 0, 0, 0, *p]
            } else {
                vec![0x50, 2, *p]
            });
        }
        Action::Dpi { stage, value } => {
            ensure!(
                !keyboard
                    && (1..=4).contains(stage)
                    && (100..=26000).contains(value)
                    && value % 50 == 0,
                "DPI must be 100–26000 in steps of 50; stage 1–4"
            );
            let [a, b] = (value / 50 - 1).to_le_bytes();
            bodies.push(vec![0x51, 0x31, stage - 1, 0, a, b]);
        }
        Action::DpiStage(stage) => {
            ensure!(!keyboard && (1..=4).contains(stage), "Invalid DPI stage");
            bodies.push(vec![0x51, 0x31, 9, 0, *stage]);
        }
        Action::Polling(v) => {
            ensure!(!keyboard && *v <= 3, "Unsupported polling rate");
            bodies.push(vec![0x51, 0x31, 4, 0, *v]);
        }
        Action::Angle(v) => {
            ensure!(!keyboard, "Mouse action on keyboard");
            bodies.push(vec![0x51, 0x31, 6, 0, u8::from(*v)]);
        }
        Action::Debounce(v) => {
            ensure!(
                !keyboard && (2..=7).contains(v),
                "Debounce must be 12–32 ms"
            );
            bodies.push(vec![0x51, 0x31, 5, 0, *v]);
        }
        Action::LiftOff {
            high,
            reset_calibration_confirmed,
        } => {
            ensure!(
                !keyboard && *reset_calibration_confirmed,
                "Changing lift-off also resets surface calibration; confirm first"
            );
            bodies.push(vec![0x51, 0x35, 0xff, 0, 0xff, u8::from(*high)]);
        }
        Action::Power { sleep, warning } => {
            ensure!(
                !keyboard && (*sleep <= 4 || *sleep == 255) && *warning <= 50 && warning % 5 == 0,
                "Invalid power settings"
            );
            bodies.push(vec![0x51, 0x37, 0, 0, *sleep, 0, *warning]);
        }
        Action::Lighting(s) => {
            ensure!(
                s.brightness <= 100 && s.speed <= 2,
                "Invalid lighting level or speed"
            );
            if keyboard {
                ensure!(s.mode <= 9, "Unsupported keyboard mode");
                let mut b = vec![
                    0x51,
                    0x2c,
                    s.mode,
                    0,
                    [255, 30, 10][s.speed as usize],
                    s.brightness,
                    0,
                    0,
                    2,
                ];
                b[6] = if s.random || matches!(s.mode, 4 | 5 | 7) {
                    1
                } else if s.dual && matches!(s.mode, 1 | 3 | 6 | 8 | 9) {
                    16
                } else {
                    0
                };
                b.extend_from_slice(&s.colors[0]);
                b.extend_from_slice(&if s.dual && matches!(s.mode, 1 | 3 | 6 | 8 | 9) {
                    s.colors[1]
                } else {
                    [0; 3]
                });
                b.extend_from_slice(&if matches!(s.mode, 6 | 8 | 9) {
                    s.colors[2]
                } else {
                    [0; 3]
                });
                bodies.push(b);
            } else {
                ensure!(s.zone <= 3 && s.mode <= 6, "Unsupported mouse mode or zone");
                ensure!(
                    s.zone == 3 || matches!(s.mode, 0 | 1 | 2 | 4),
                    "This mode needs all mouse zones"
                );
                bodies.push(vec![
                    0x51,
                    0x28,
                    s.zone,
                    0,
                    s.mode,
                    s.brightness,
                    s.colors[0][0],
                    s.colors[0][1],
                    s.colors[0][2],
                    u8::from(s.reverse && matches!(s.mode, 3 | 5)),
                    u8::from(s.random && s.mode == 5),
                    if s.mode == 3 {
                        [9, 7, 5][s.speed as usize]
                    } else {
                        0
                    },
                ]);
            }
        }
    }
    // Lighting is transient: no flash writes per slider or animation frame.
    if !keyboard && !matches!(action, Action::Lighting(_)) {
        bodies.push(vec![0x50, 3]);
    }
    if keyboard
        && matches!(
            action,
            Action::KeyboardBinding { .. } | Action::KeyboardCombo { .. } | Action::KeyboardMacro { .. }
        )
    {
        bodies.push(vec![0x50, 0x55]);
    }
    Ok(bodies.iter().map(|b| report(b)).collect())
}

/// Match a bounded reply, never interpret a short or unrelated report as state.
pub fn exchange(
    dev: &hidapi::HidDevice,
    packet: &[u8; 65],
    prefix: usize,
    min_len: usize,
    keyboard: bool,
) -> Result<Vec<u8>> {
    let mut buf = [0; 65];
    for _ in 0..32 {
        if dev.read_timeout(&mut buf, 0)? == 0 {
            break;
        }
    }
    ensure!(dev.write(packet)? == 65, "Short HID write");
    if keyboard {
        std::thread::sleep(Duration::from_millis(20));
    }
    let deadline = Instant::now() + Duration::from_millis(700);
    while Instant::now() < deadline {
        let n = dev.read_timeout(&mut buf, 40)?;
        // hidapi windows-native strips the unused report ID 0, unlike HidSharp.
        let normalized = if n > 0 {
            let mut v = vec![0];
            v.extend_from_slice(&buf[..n]);
            v
        } else {
            Vec::new()
        };
        if normalized.len() >= min_len && normalized.get(1..1 + prefix) == packet.get(1..1 + prefix)
        {
            return Ok(normalized);
        }
        if normalized.get(1..3) == Some(&[0xff, 0xaa]) {
            bail!(
                "Device firmware rejected command {:02X} {:02X}",
                packet[1],
                packet[2]
            );
        }
    }
    bail!(
        "No matching HID reply for {:02X} {:02X}; device may be asleep or busy",
        packet[1],
        packet[2]
    )
}
fn inspect_with_io(
    keyboard: bool,
    io: &mut impl FnMut(&[u8; 65], usize, usize) -> Result<Vec<u8>>,
) -> Result<Snapshot> {
    let mut s = Snapshot::default();
    if keyboard {
        let p = io(&report(&[0x12, 0]), 3, 12)?;
        ensure!((1..=6).contains(&p[11]), "Invalid keyboard profile reply");
        s.profile_total = Some(p[9]);
        s.current_effect = Some(p[10]);
        s.profile = Some(if p[11] == 6 { 0 } else { p[11] });
        return Ok(s);
    }
    let profile = (|| -> Result<()> {
        let p = io(&report(&[0x12, 0]), 3, 13)?;
        ensure!(
            p[11] < 5 && (1..=4).contains(&p[12]),
            "Invalid mouse profile reply"
        );
        s.profile = Some(p[11]);
        s.dpi_stage = Some(p[12]);
        Ok(())
    })();
    if let Err(e) = profile {
        s.notes.push(format!("Profile unavailable: {e:#}"));
    }
    let bindings = (|| -> Result<()> {
        let b = io(&report(&[0x12, 5, 0]), 3, 21)?;
        let bindings = std::array::from_fn(|i| u16::from_le_bytes([b[5 + i * 2], b[6 + i * 2]]));
        ensure!(!bindings.contains(&0xffff), "Unrecognized binding sentinel");
        let p = io(&report(&[0x12, 0]), 3, 13)?;
        ensure!(
            s.profile == Some(p[11]),
            "Profile changed while reading bindings"
        );
        s.bindings = Some(bindings);
        Ok(())
    })();
    if let Err(e) = bindings {
        s.notes.push(format!("Bindings unavailable: {e:#}"));
    }
    let sensor = (|| -> Result<()> {
        let d = io(&report(&[0x12, 4, 0]), 3, 18)?;
        let dpi = std::array::from_fn(|i| {
            (u32::from(u16::from_le_bytes([d[5 + i * 2], d[6 + i * 2]])) * 50 + 50).min(65535)
                as u16
        });
        ensure!(
            dpi.iter().all(|v| (100..=26000).contains(v)),
            "Invalid DPI reply"
        );
        ensure!(
            d[13] & 7 <= 3 && d[15] <= 7 && d[17] <= 1,
            "Invalid sensor settings reply"
        );
        s.dpi = Some(dpi);
        s.polling = Some(d[13] & 7);
        s.debounce = Some(d[15]);
        s.angle = Some(d[17] != 0);
        Ok(())
    })();
    if let Err(e) = sensor {
        s.notes.push(format!("Sensor settings unavailable: {e:#}"));
    }
    let power = (|| -> Result<()> {
        let p = io(&report(&[0x12, 7]), 2, 11)?;
        ensure!(
            p[5] <= 100 && (p[6] <= 4 || p[6] == 255) && p[7] <= 50 && p[7] % 5 == 0,
            "Invalid power reply"
        );
        s.battery = Some(p[5]);
        s.sleep = Some(p[6]);
        s.warning = Some(p[7]);
        s.charging = Some(p[10] != 0);
        Ok(())
    })();
    if let Err(e) = power {
        s.notes
            .push(format!("Battery and sleep unavailable: {e:#}"));
    }
    let lift = (|| -> Result<()> {
        let l = io(&report(&[0x12, 6]), 2, 9)?;
        ensure!(l[8] <= 1, "Invalid lift-off reply");
        s.lift_off = Some(l[8]);
        Ok(())
    })();
    if let Err(e) = lift {
        s.notes.push(format!("Lift-off unavailable: {e:#}"));
    }
    for zone in 0..3 {
        let lighting = (|| -> Result<()> {
            // G-Helper matches 12 03 only; replies do not echo the requested zone.
            let r = io(&report(&[0x12, 3, zone]), 2, 14)?;
            ensure!(
                r[5] <= 6 && r[6] <= 100,
                "Unknown mouse lighting mode; preserved without editing"
            );
            s.lighting.push(NativeLighting {
                mode: r[5],
                zone,
                brightness: r[6],
                colors: [[r[7], r[8], r[9]], [0; 3], [0; 3]],
                dual: false,
                random: r[12] == 1,
                reverse: r[11] == 1,
                speed: match r[13] {
                    9 => 0,
                    5 => 2,
                    _ => 1,
                },
            });
            Ok(())
        })();
        if let Err(e) = lighting {
            s.notes
                .push(format!("Lighting zone {zone} unavailable: {e:#}"));
        }
    }
    ensure!(
        s.profile.is_some() || s.battery.is_some() || s.dpi.is_some() || !s.lighting.is_empty(),
        "No readable mouse settings. {}",
        s.notes.join("; ")
    );
    Ok(s)
}

pub fn inspect(dev: &hidapi::HidDevice, keyboard: bool) -> Result<Snapshot> {
    inspect_with_io(keyboard, &mut |p, prefix, min_len| {
        exchange(dev, p, prefix, min_len, keyboard)
    })
}

pub fn execute(dev: &hidapi::HidDevice, keyboard: bool, action: &Action) -> Result<Snapshot> {
    if matches!(action, Action::Inspect) {
        return inspect(dev, keyboard);
    }
    execute_with_io(keyboard, action, &mut |p, prefix, min_len| {
        exchange(dev, p, prefix, min_len, keyboard)
    })
}

fn execute_with_io(
    keyboard: bool,
    action: &Action,
    io: &mut impl FnMut(&[u8; 65], usize, usize) -> Result<Vec<u8>>,
) -> Result<Snapshot> {
    if matches!(action, Action::Inspect) {
        return inspect_with_io(keyboard, io);
    }
    ensure!(
        !matches!(action, Action::MouseBinding { .. }),
        "Use the guarded mouse button editor"
    );
    // Validate before even querying the device.
    let commands = packets(keyboard, action)?;
    let before = if matches!(action, Action::Lighting(_)) {
        None
    } else {
        Some(inspect_with_io(keyboard, io)?)
    };
    if keyboard
        && matches!(
            action,
            Action::KeyboardBinding { .. } | Action::KeyboardCombo { .. } | Action::KeyboardMacro { .. }
        )
    {
        ensure!(
            inspect_with_io(true, io)?.profile == before.as_ref().unwrap().profile,
            "Keyboard profile changed before applying; no setting commands sent"
        );
    }
    if !keyboard && !matches!(action, Action::Lighting(_)) {
        let before = before.as_ref().unwrap();
        ensure!(
            before.profile.is_some() && before.bindings.is_some(),
            "Profile and all bindings must be readable before changing settings"
        );
        if matches!(action, Action::Power { .. }) {
            ensure!(
                before.sleep.is_some() && before.warning.is_some(),
                "Read current power settings before applying"
            );
        }
        let fresh = inspect_with_io(false, io)?;
        ensure!(
            fresh.profile == before.profile
                && fresh.bindings == before.bindings
                && fresh.sleep == before.sleep
                && fresh.warning == before.warning,
            "Mouse state changed before applying; no setting commands sent"
        );
    }
    for p in &commands {
        if p[1] == 0x50 && ((!keyboard && p[2] == 3) || (keyboard && p[2] == 0x55)) {
            continue;
        }
        io(p, 2, 3)
            .context("Command acknowledgement failed; state uncertain. No automatic retry")?;
    }
    if matches!(action, Action::Lighting(_)) {
        return Ok(Snapshot::default());
    }
    let after = inspect_with_io(keyboard, io).context(
        "Write acknowledged, but read-back failed. Do not assume the change was applied.",
    )?;
    if !keyboard {
        let before = before.as_ref().unwrap();
        if !matches!(action, Action::Profile(_)) {
            ensure!(
                after.profile == before.profile,
                "Active profile changed; not saving to flash"
            );
        }
        if !matches!(action, Action::Profile(_)) {
            ensure!(
                after.bindings == before.bindings,
                "Unexpected binding change detected"
            );
        }
        match action {
            Action::Dpi { stage, value } => ensure!(
                after
                    .dpi
                    .context("DPI read-back unavailable; not saving to flash")?
                    [(*stage - 1) as usize]
                    == *value,
                "DPI read-back mismatch"
            ),
            Action::DpiStage(v) => {
                ensure!(after.dpi_stage == Some(*v), "DPI stage read-back mismatch")
            }
            Action::Polling(v) => ensure!(after.polling == Some(*v), "Polling read-back mismatch"),
            Action::Angle(v) => ensure!(after.angle == Some(*v), "Angle read-back mismatch"),
            Action::Debounce(v) => {
                ensure!(after.debounce == Some(*v), "Debounce read-back mismatch")
            }
            Action::Power { sleep, warning } => ensure!(
                after.sleep == Some(*sleep) && after.warning == Some(*warning),
                "Power read-back mismatch"
            ),
            Action::LiftOff { high, .. } => ensure!(
                after.lift_off == Some(u8::from(*high)),
                "Lift-off read-back mismatch"
            ),
            _ => {}
        }
    }
    if let Action::Profile(p) = action {
        ensure!(after.profile == Some(*p), "Profile read-back mismatch");
    }
    if keyboard
        && matches!(
            action,
            Action::KeyboardBinding { .. } | Action::KeyboardCombo { .. } | Action::KeyboardMacro { .. }
        )
    {
        ensure!(
            after.profile == before.as_ref().unwrap().profile,
            "Keyboard profile changed during mapping"
        );
        io(commands.last().unwrap(), 2, 3)
            .context("Keyboard save acknowledgement failed; persistence unknown")?;
        ensure!(
            inspect_with_io(true, io)?.profile == after.profile,
            "Keyboard profile changed after save"
        );
    }
    if !keyboard {
        io(commands.last().unwrap(), 2, 3)
            .context("Save acknowledgement failed; persistence unknown")?;
        let final_state =
            inspect_with_io(false, io).context("Final read-back failed; state uncertain")?;
        ensure!(
            final_state.profile == after.profile
                && final_state.bindings == after.bindings
                && final_state.sleep == after.sleep
                && final_state.warning == after.warning
                && final_state.dpi == after.dpi
                && final_state.dpi_stage == after.dpi_stage
                && final_state.polling == after.polling
                && final_state.angle == after.angle
                && final_state.debounce == after.debounce
                && final_state.lift_off == after.lift_off,
            "Final settings/profile read-back mismatch; do not assume success"
        );
        return Ok(final_state);
    }
    Ok(after)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires idle physical Gladius and Falchion; read-only settings queries"]
    fn live_peripheral_inspection_readonly() {
        use crate::devices::RgbDevice;
        let api = hidapi::HidApi::new().unwrap();
        let mut mouse = crate::devices::gladius::Gladius::open(&api).unwrap();
        let mouse_state = mouse.peripheral(&Action::Inspect);
        println!("Mouse state: {mouse_state:?}");
        let mut keyboard = crate::devices::falchion::Falchion::open(&api).unwrap();
        let keyboard_state = keyboard.peripheral(&Action::Inspect).unwrap();
        println!("Keyboard state: {keyboard_state:?}");
        let mouse_state = mouse_state.unwrap();
        assert!(
            mouse_state.profile.is_some()
                && mouse_state.bindings.is_some()
                && mouse_state.battery.is_some()
                && mouse_state.sleep.is_some()
        );
        assert_eq!(mouse_state.lighting.len(), 3);
        assert!(mouse_state.notes.is_empty());
        assert!(keyboard_state.profile.is_some());
    }
    #[test]
    fn bindings_target_one_slot_and_keep_primary_click() {
        let p = packets(
            false,
            &Action::MouseBinding {
                slot: 3,
                destination: 0x68,
            },
        )
        .unwrap();
        assert_eq!(&p[0][..9], &[0, 0x51, 0x21, 0, 0, 0xe4, 1, 0x68, 0]);
        assert_eq!(&p[1][..3], &[0, 0x50, 3]);
        assert!(packets(
            false,
            &Action::MouseBinding {
                slot: 0,
                destination: 0
            }
        )
        .is_ok());
        assert!(packets(
            false,
            &Action::MouseBinding {
                slot: 8,
                destination: 0x68
            }
        )
        .is_err());
    }
    #[test]
    fn invalid_tuning_never_creates_packets() {
        for value in [0, 99, 101, 26050] {
            assert!(packets(false, &Action::Dpi { stage: 1, value }).is_err());
        }
        assert_eq!(
            &packets(
                false,
                &Action::Dpi {
                    stage: 4,
                    value: 26000
                }
            )
            .unwrap()[0][..7],
            &[0, 0x51, 0x31, 3, 0, 7, 2]
        );
        assert!(packets(false, &Action::Polling(4)).is_err());
        assert!(packets(
            false,
            &Action::LiftOff {
                high: true,
                reset_calibration_confirmed: false
            }
        )
        .is_err());
        assert!(packets(true, &Action::Profile(6)).is_err());
    }
    #[test]
    fn native_modes_are_model_and_zone_bounded_and_do_not_write_flash() {
        for mode in 0..10 {
            let s = NativeLighting {
                mode,
                ..Default::default()
            };
            assert_eq!(packets(true, &Action::Lighting(s)).unwrap().len(), 1);
        }
        let s = NativeLighting {
            mode: 5,
            zone: 0,
            ..Default::default()
        };
        assert!(packets(false, &Action::Lighting(s)).is_err());
        let s = NativeLighting {
            mode: 6,
            dual: true,
            colors: [[1, 2, 3], [4, 5, 6], [7, 8, 9]],
            ..Default::default()
        };
        let p = packets(true, &Action::Lighting(s)).unwrap();
        assert_eq!(p[0][7], 16);
        assert_eq!(&p[0][10..19], &[1, 2, 3, 4, 5, 6, 7, 8, 9]);
    }
    #[test]
    fn shortcuts_release_in_reverse_order_and_terminate() {
        let p = packets(
            true,
            &Action::KeyboardCombo {
                source: 0x61,
                keys: vec![0x10, 0x61],
            },
        )
        .unwrap();
        assert_eq!(
            &p[1][5..21],
            &[0x10, 2, 0, 0, 0x61, 2, 0, 0, 0x61, 1, 0, 0, 0x10, 1, 0, 0]
        );
        assert_eq!(&p[2][..9], &[0, 0x53, 0x61, 1, 1, 0xff, 0, 0, 0]);
    }

    #[test]
    fn keyboard_colors_and_speed_match_ghelper_without_unused_color_leakage() {
        let mut settings = NativeLighting {
            mode: 0,
            speed: 0,
            colors: [[1, 2, 3], [4, 5, 6], [7, 8, 9]],
            ..Default::default()
        };
        let p = packets(true, &Action::Lighting(settings.clone())).unwrap();
        assert_eq!(p[0][5], 255);
        assert_eq!(&p[0][10..19], &[1, 2, 3, 0, 0, 0, 0, 0, 0]);
        settings.mode = 3;
        settings.dual = true;
        let p = packets(true, &Action::Lighting(settings.clone())).unwrap();
        assert_eq!(p[0][7], 16);
        assert_eq!(&p[0][13..19], &[4, 5, 6, 0, 0, 0]);
        settings.mode = 8;
        assert_eq!(
            &packets(true, &Action::Lighting(settings.clone())).unwrap()[0][16..19],
            &[7, 8, 9]
        );
        for mode in [4, 5, 7] {
            settings.mode = mode;
            assert_eq!(
                packets(true, &Action::Lighting(settings.clone())).unwrap()[0][7],
                1
            );
        }
    }

    struct SettingsMouse {
        bindings: [u16; 8],
        sleep: u8,
        warning: u8,
        writes: Vec<[u8; 65]>,
        reject_aux: bool,
        corrupt_binding: bool,
    }
    impl SettingsMouse {
        fn new() -> Self {
            Self {
                bindings: BUTTONS.map(|b| b.0),
                sleep: 3,
                warning: 20,
                writes: Vec::new(),
                reject_aux: false,
                corrupt_binding: false,
            }
        }
        fn io(&mut self, p: &[u8; 65], _: usize, _: usize) -> Result<Vec<u8>> {
            let mut r = p.to_vec();
            match (p[1], p[2]) {
                (0x12, 0) => {
                    r[11] = 2;
                    r[12] = 1;
                }
                (0x12, 5) => {
                    for (i, b) in self.bindings.iter().enumerate() {
                        r[5 + i * 2..7 + i * 2].copy_from_slice(&b.to_le_bytes());
                    }
                }
                (0x12, 7) => {
                    r[5] = 74;
                    r[6] = self.sleep;
                    r[7] = self.warning;
                }
                (0x12, _) if self.reject_aux => bail!("Unsupported auxiliary query"),
                (0x12, 4) => {
                    for i in 0..4 {
                        r[5 + i * 2] = 15;
                    }
                    r[15] = 2;
                }
                (0x12, 6 | 3) => {}
                (0x51, 0x37) => {
                    self.writes.push(*p);
                    self.sleep = p[5];
                    self.warning = p[7];
                    if self.corrupt_binding {
                        self.bindings[4] = 0;
                    }
                }
                (0x50, 3) => self.writes.push(*p),
                _ => panic!("Unexpected settings packet {p:02X?}"),
            }
            Ok(r)
        }
    }

    #[test]
    fn optional_query_rejection_keeps_bindings_and_battery_readable() {
        let mut mouse = SettingsMouse::new();
        mouse.reject_aux = true;
        let s = inspect_with_io(false, &mut |p, a, b| mouse.io(p, a, b)).unwrap();
        assert_eq!(s.profile, Some(2));
        assert_eq!(s.bindings, Some(mouse.bindings));
        assert_eq!(s.battery, Some(74));
        assert_eq!(s.sleep, Some(3));
        assert_eq!(s.notes.len(), 5);
        assert!(mouse.writes.is_empty());
    }

    #[test]
    fn lighting_queries_do_not_require_an_echo_of_the_zone_selector() {
        let mut mouse = SettingsMouse::new();
        let s = inspect_with_io(false, &mut |p, prefix, min_len| {
            if p[1..3] == [0x12, 3] {
                assert_eq!(
                    prefix, 2,
                    "G-Helper matches only 12 03 for lighting replies"
                );
            }
            mouse.io(p, prefix, min_len)
        })
        .unwrap();
        assert_eq!(s.lighting.len(), 3);
    }

    #[test]
    fn power_is_checked_before_flash_and_unrelated_bindings_are_preserved() {
        for corrupt in [false, true] {
            let mut mouse = SettingsMouse::new();
            mouse.corrupt_binding = corrupt;
            let result = execute_with_io(
                false,
                &Action::Power {
                    sleep: 4,
                    warning: 15,
                },
                &mut |p, a, b| mouse.io(p, a, b),
            );
            assert_eq!(result.is_ok(), !corrupt);
            assert_eq!(mouse.writes.len(), if corrupt { 1 } else { 2 });
            assert_eq!(&mouse.writes[0][..8], &[0, 0x51, 0x37, 0, 0, 4, 0, 15]);
        }
    }
}
