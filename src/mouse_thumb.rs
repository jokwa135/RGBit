//! Guarded Gladius thumb-button remap, using G-Helper v0.288 action codes.
use crate::devices::{gladius, peripheral};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::Path};

const ENTER: u16 = 0x0028;
const F13: u16 = 0x0068;

fn target_slot(bindings: &[u16; 8]) -> Result<usize> {
    ensure!(
        bindings[0] == 0x1f0 && !bindings.contains(&0xffff),
        "Unrecognized button bindings; refusing to write"
    );
    match (bindings[3] == ENTER, bindings[4] == ENTER) {
        (true, false) => Ok(4),
        (false, true) => Ok(3),
        _ => anyhow::bail!("Exactly one thumb button must be mapped to Enter; refusing to guess"),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct State {
    profile: u8,
    bindings: [u16; 8],
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Backup {
    version: u8,
    identity: String,
    before: State,
}

fn packet(body: &[u8]) -> [u8; 65] {
    let mut p = [0; 65];
    p[1..1 + body.len()].copy_from_slice(body);
    p
}

fn parse_bindings(reply: &[u8]) -> Result<[u16; 8]> {
    ensure!(
        reply.len() >= 21 && reply.get(1..4) == Some(&[0x12, 5, 0]),
        "Invalid or short button-binding reply"
    );
    Ok(std::array::from_fn(|i| {
        u16::from_le_bytes([reply[5 + i * 2], reply[6 + i * 2]])
    }))
}

fn parse_profile(reply: &[u8]) -> Result<u8> {
    ensure!(
        reply.len() >= 13
            && reply.get(1..4) == Some(&[0x12, 0, 0])
            && reply[11] < 5
            && (1..=4).contains(&reply[12]),
        "Invalid or short profile reply"
    );
    Ok(reply[11])
}

fn read_state(io: &mut impl FnMut(&[u8; 65], usize, usize) -> Result<Vec<u8>>) -> Result<State> {
    let profile = parse_profile(&io(&packet(&[0x12, 0]), 3, 13)?)?;
    let bindings = parse_bindings(&io(&packet(&[0x12, 5, 0]), 3, 21)?)?;
    let confirmed = parse_profile(&io(&packet(&[0x12, 0]), 3, 13)?)?;
    ensure!(
        profile == confirmed,
        "Active profile changed while reading; refusing to write"
    );
    Ok(State { profile, bindings })
}

fn save_backup(path: &Path, backup: &Backup) -> Result<()> {
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    {
        Ok(mut file) => {
            file.write_all(&serde_json::to_vec_pretty(backup)?)?;
            file.sync_all()?;
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            let previous: Backup = serde_json::from_slice(&fs::read(path)?)
                .context("Existing undo backup is invalid; preserved without overwriting")?;
            ensure!(previous == *backup, "Undo backup belongs to different settings or device; preserved without overwriting");
        }
        Err(e) => return Err(e.into()),
    }
    Ok(())
}

fn remap(
    undo: bool,
    identity: &str,
    backup_path: &Path,
    mut io: impl FnMut(&[u8; 65], usize, usize) -> Result<Vec<u8>>,
) -> Result<String> {
    let before = read_state(&mut io)
        .context("Could not read current mouse profile and bindings; no setting commands sent")?;
    let slot = target_slot(&before.bindings)?;
    let destination = if undo {
        let backup: Backup =
            serde_json::from_slice(&fs::read(backup_path).context("No readable undo backup")?)?;
        ensure!(
            backup.version == 1 && backup.identity == identity,
            "Undo backup is for a different device or version"
        );
        ensure!(
            backup.before.profile == before.profile
                && target_slot(&backup.before.bindings)? == slot,
            "Profile or Enter button differs from backup; refusing to write"
        );
        ensure!(
            backup.before.bindings[slot] != F13,
            "Backup does not contain an original binding"
        );
        if before == backup.before {
            return Ok("Original binding is already restored. No setting commands sent.".into());
        }
        let mut applied = backup.before.clone();
        applied.bindings[slot] = F13;
        ensure!(
            before == applied,
            "Current bindings differ from the saved F13 change; refusing to write"
        );
        backup.before.bindings[slot]
    } else {
        if before.bindings[slot] == F13 {
            return Ok(
                "The non-Enter thumb button is already F13. No setting commands sent.".into(),
            );
        }
        save_backup(
            backup_path,
            &Backup {
                version: 1,
                identity: identity.into(),
                before: before.clone(),
            },
        )
        .context("Could not preserve the original binding; no setting commands sent")?;
        F13
    };
    // Recheck after disk I/O, so stale state cannot choose the Enter button.
    ensure!(
        read_state(&mut io)? == before,
        "Mouse state changed before applying; no setting commands sent"
    );
    let commands = peripheral::packets(
        false,
        &peripheral::Action::MouseBinding {
            slot: slot as u8,
            destination,
        },
    )?;
    io(&commands[0], 2, 3)
        .context("Binding acknowledgement failed; state is uncertain. Keep the undo backup")?;
    let mut expected = before;
    expected.bindings[slot] = destination;
    ensure!(
        read_state(&mut io).context("Binding sent but read-back failed; keep the undo backup")?
            == expected,
        "Binding/profile read-back mismatch; not saving to flash. Keep the undo backup"
    );
    io(&commands[1], 2, 3)
        .context("Binding read back, but save acknowledgement failed; persistence is unknown")?;
    ensure!(
        read_state(&mut io).context("Save acknowledged but final read-back failed")? == expected,
        "Final binding/profile read-back mismatch; do not assume success"
    );
    Ok(format!("{} (slot {slot}, source 0x{:04X}) = 0x{destination:04X}{}. Active profile {} preserved.\nAll other bindings, including Enter, read back unchanged. No DPI, lighting or profile-selection commands sent.\nPhysical key behavior still needs checking in Howl. Undo backup: {}",
        peripheral::BUTTONS[slot].1, peripheral::BUTTONS[slot].0, if destination == F13 { " (F13)" } else { " (original binding restored)" }, expected.profile + 1, backup_path.display()))
}

#[derive(Debug, Serialize, Deserialize)]
struct BindingBackup {
    version: u8,
    identity: String,
    slot: u8,
    before: State,
    after: State,
}

fn backup_prefix(identity: &str, profile: u8) -> String {
    let hash = identity.bytes().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("binding-{hash:016x}-{profile}-")
}

fn previous_binding(dir: &Path, identity: &str, profile: u8) -> Result<BindingBackup> {
    let prefix = backup_prefix(identity, profile);
    let latest = fs::read_dir(dir)
        .context("No previous button change saved")?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<std::io::Result<Vec<_>>>()?
        .into_iter()
        .filter(|path| {
            path.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".json"))
        })
        .max()
        .context("No previous change for this mouse and profile")?;
    let backup: BindingBackup = serde_json::from_slice(&fs::read(latest)?)
        .context("Previous binding backup is invalid; preserved without overwriting")?;
    ensure!(
        backup.version == 1
            && backup.identity == identity
            && backup.before.profile == profile
            && backup.after.profile == profile
            && backup.slot < 8,
        "Previous binding backup belongs to another device or profile"
    );
    let mut expected = backup.before.clone();
    expected.bindings[backup.slot as usize] = backup.after.bindings[backup.slot as usize];
    ensure!(
        expected == backup.after
            && backup.before.bindings.contains(&0x1f0)
            && !backup.before.bindings.contains(&0xffff),
        "Invalid previous binding backup"
    );
    Ok(backup)
}

pub(crate) fn can_restore(dir: &Path, identity: &str, snapshot: &peripheral::Snapshot) -> bool {
    snapshot
        .profile
        .zip(snapshot.bindings)
        .is_some_and(|(profile, bindings)| {
            previous_binding(dir, identity, profile)
                .is_ok_and(|b| b.after.bindings == bindings && b.before != b.after)
        })
}

/// UI transaction uses the displayed state as a precondition, and immutable undo files.
pub(crate) fn edit_binding(
    identity: &str,
    dir: &Path,
    action: &peripheral::Action,
    mut io: impl FnMut(&[u8; 65], usize, usize) -> Result<Vec<u8>>,
) -> Result<peripheral::Snapshot> {
    use peripheral::Action;
    let (profile, bindings) = match action {
        Action::MouseBindingChecked {
            profile,
            bindings,
            slot,
            destination,
        } => {
            peripheral::packets(
                false,
                &Action::MouseBinding {
                    slot: *slot,
                    destination: *destination,
                },
            )?;
            (*profile, *bindings)
        }
        Action::RestorePrevious { profile, bindings } => (*profile, *bindings),
        _ => anyhow::bail!("Expected a guarded mouse button action"),
    };
    let before =
        read_state(&mut io).context("Could not read mouse state; no setting commands sent")?;
    ensure!(
        before == State { profile, bindings },
        "Mouse profile or bindings changed since displayed. Read current device settings again"
    );
    ensure!(
        before.bindings.contains(&0x1f0) && !before.bindings.contains(&0xffff),
        "Unrecognized bindings or no primary click; refusing to write"
    );
    let (slot, after) = match action {
        Action::MouseBindingChecked {
            slot, destination, ..
        } => {
            let mut after = before.clone();
            after.bindings[*slot as usize] = *destination;
            ensure!(
                after.bindings.contains(&0x1f0) && *destination != 0xffff,
                "Keep Left click on at least one button before remapping this slot"
            );
            (*slot, after)
        }
        Action::RestorePrevious { .. } => {
            let backup = previous_binding(dir, identity, profile)?;
            if before == backup.before {
                return Ok(binding_snapshot(before, false));
            }
            ensure!(
                before == backup.after,
                "Bindings differ from the saved change; refusing to restore over other edits"
            );
            (backup.slot, backup.before)
        }
        _ => unreachable!(),
    };
    if before == after {
        return Ok(binding_snapshot(
            before,
            can_restore(dir, identity, &binding_snapshot(after, false)),
        ));
    }
    if matches!(action, Action::MouseBindingChecked { .. }) {
        fs::create_dir_all(dir)
            .context("Could not create undo directory; no setting commands sent")?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos();
        let path = dir.join(format!(
            "{}{stamp:039}.json",
            backup_prefix(identity, profile)
        ));
        let backup = BindingBackup {
            version: 1,
            identity: identity.into(),
            slot,
            before: before.clone(),
            after: after.clone(),
        };
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .context("Could not preserve undo backup; no setting commands sent")?;
        file.write_all(&serde_json::to_vec_pretty(&backup)?)?;
        file.sync_all()?;
    }
    ensure!(
        read_state(&mut io)? == before,
        "Mouse state changed before applying; no setting commands sent"
    );
    let commands = peripheral::packets(
        false,
        &Action::MouseBinding {
            slot,
            destination: after.bindings[slot as usize],
        },
    )?;
    io(&commands[0], 2, 3)
        .context("Binding acknowledgement failed; state uncertain. Keep the undo backup")?;
    ensure!(
        read_state(&mut io).context("Binding sent but read-back failed; keep the undo backup")?
            == after,
        "Binding/profile read-back mismatch; not saving to flash. Keep the undo backup"
    );
    io(&commands[1], 2, 3)
        .context("Save acknowledgement failed; persistence unknown. Keep the undo backup")?;
    ensure!(
        read_state(&mut io).context("Final read-back failed; state uncertain")? == after,
        "Final binding/profile mismatch; do not assume success"
    );
    let restore = matches!(action, Action::MouseBindingChecked { .. });
    Ok(binding_snapshot(after, restore))
}

fn binding_snapshot(state: State, restore_available: bool) -> peripheral::Snapshot {
    peripheral::Snapshot {
        profile: Some(state.profile),
        bindings: Some(state.bindings),
        restore_available,
        ..Default::default()
    }
}

fn run(operation: &str, backup_path: &Path) -> Result<String> {
    ensure!(
        ["inspect", "apply", "undo"].contains(&operation),
        "Usage: --mouse-thumb-f13 inspect|apply|undo"
    );
    let api = hidapi::HidApi::new()?;
    let mut devices = api.device_list().filter(|d| {
        d.vendor_id() == gladius::VID
            && d.product_id() == gladius::PID
            && d.interface_number() == 0
            && d.usage_page() == 0xff01
    });
    let info = devices
        .next()
        .context("Gladius III Wireless dongle 0B05:197F not found")?;
    ensure!(
        devices.next().is_none(),
        "Multiple matching Gladius dongles; refusing to choose a device"
    );
    let identity = format!(
        "0B05:197F|{}|{}",
        info.path().to_string_lossy(),
        info.serial_number().unwrap_or("")
    );
    let dev = info.open_device(&api)?;
    let io = |p: &[u8; 65], prefix, min_len| peripheral::exchange(&dev, p, prefix, min_len, false);
    if operation == "inspect" {
        // Exactly one read-only HID query, without invoking general device detection.
        let bindings = parse_bindings(&io(&packet(&[0x12, 5, 0]), 3, 21)?)?;
        let mut result =
            String::from("Read-only bindings for 0B05:197F. No setting commands sent.\n");
        for (i, (_, name)) in peripheral::BUTTONS.iter().enumerate() {
            result.push_str(&format!(
                "Slot {i} {name}: 0x{:04X}{}\n",
                bindings[i],
                if bindings[i] == ENTER { " (Enter)" } else { "" }
            ));
        }
        match target_slot(&bindings) {
            Ok(slot) => result.push_str(&format!(
                "F13 target: slot {slot} ({})",
                peripheral::BUTTONS[slot].1
            )),
            Err(e) => result.push_str(&format!("Apply would refuse: {e}")),
        }
        return Ok(result);
    }
    remap(operation == "undo", &identity, backup_path, io)
}

/// The GUI executable has no console. The command launcher prints this result.
pub fn dispatch(args: &[String], exclusive: bool) -> i32 {
    let app_dir = match std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
    {
        Some(path) => path,
        None => return 2,
    };
    let result = (|| {
        ensure!(
            args.len() == 1,
            "Usage: --mouse-thumb-f13 inspect|apply|undo"
        );
        ensure!(
            exclusive,
            "Quit RGBit from its tray menu first; another instance is running"
        );
        run(&args[0], &app_dir.join("gladius-thumb-f13-backup.json"))
    })();
    let (code, text) = match result {
        Ok(text) => (0, text),
        Err(e) => (1, format!("F13 action stopped: {e:#}\nNo automatic retries or rollback. If a setting command was sent, keep gladius-thumb-f13-backup.json.\nWake the mouse, confirm 2.4 GHz mode and close competing controllers before retrying manually.")),
    };
    if fs::write(app_dir.join("gladius-thumb-f13-result.txt"), text).is_err() {
        return 2;
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn bindings() -> [u16; 8] {
        [0x1f0, 0x1f1, 0x1f2, 0, ENTER, 0x1e6, 0x1e8, 0x1e9]
    }

    fn ui_action(state: &State, slot: u8, destination: u16) -> peripheral::Action {
        peripheral::Action::MouseBindingChecked {
            slot,
            destination,
            profile: state.profile,
            bindings: state.bindings,
        }
    }

    #[test]
    fn ui_binding_and_restore_preserve_exact_state_and_durable_history() {
        let dir = backup_path().parent().unwrap().to_path_buf();
        let mut mouse = Mouse::new();
        let original = mouse.state.clone();
        let action = ui_action(&original, 3, F13);
        let result = edit_binding("mouse-one", &dir, &action, |p, a, b| {
            if p[1] == 0x51 {
                assert!(previous_binding(&dir, "mouse-one", original.profile).is_ok());
            }
            mouse.exchange(p, a, b)
        })
        .unwrap();
        assert!(result.restore_available);
        assert_eq!(mouse.state.bindings[4], ENTER);
        let writes = mouse.writes();
        assert_eq!(&writes[0][..9], &[0, 0x51, 0x21, 0, 0, 0xe4, 1, 0x68, 0]);
        assert_eq!(&writes[1][..3], &[0, 0x50, 3]);
        let undo = peripheral::Action::RestorePrevious {
            profile: original.profile,
            bindings: mouse.state.bindings,
        };
        edit_binding("mouse-one", &dir, &undo, |p, a, b| mouse.exchange(p, a, b)).unwrap();
        assert_eq!(mouse.state, original);
        assert!(previous_binding(&dir, "mouse-one", original.profile).is_ok());
        mouse.sent.clear();
        let noop = peripheral::Action::RestorePrevious {
            profile: original.profile,
            bindings: original.bindings,
        };
        edit_binding("mouse-one", &dir, &noop, |p, a, b| mouse.exchange(p, a, b)).unwrap();
        assert!(mouse.writes().is_empty());
    }

    #[test]
    fn ui_refuses_stale_state_lost_click_bad_backup_and_changed_restore_state() {
        for mode in 0..7 {
            let dir = backup_path().parent().unwrap().to_path_buf();
            let mut mouse = Mouse::new();
            let original = mouse.state.clone();
            let mut action = ui_action(&original, 3, F13);
            let mut identity = "mouse-one";
            match mode {
                0 => mouse.state.profile += 1,
                1 => mouse.state.bindings[2] = 0,
                2 => action = ui_action(&original, 0, 0),
                3 => {
                    std::fs::write(dir.join("blocked"), "preserve").unwrap();
                }
                _ => {
                    edit_binding(identity, &dir, &action, |p, a, b| mouse.exchange(p, a, b))
                        .unwrap();
                    if mode == 4 {
                        identity = "another-mouse";
                    }
                    if mode == 5 {
                        mouse.state.bindings[4] = 0;
                    }
                    if mode == 6 {
                        mouse.state.profile += 1;
                    }
                    action = peripheral::Action::RestorePrevious {
                        profile: mouse.state.profile,
                        bindings: mouse.state.bindings,
                    };
                    mouse.sent.clear();
                }
            }
            let target = if mode == 3 { dir.join("blocked") } else { dir };
            assert!(
                edit_binding(identity, &target, &action, |p, a, b| mouse
                    .exchange(p, a, b))
                .is_err(),
                "mode {mode}"
            );
            assert!(mouse.writes().is_empty(), "mode {mode}");
        }
    }

    #[test]
    fn ui_bad_readback_stops_before_flash_and_keeps_undo() {
        let dir = backup_path().parent().unwrap().to_path_buf();
        let mut mouse = Mouse::new();
        mouse.corrupt_readback = true;
        let original = mouse.state.clone();
        assert!(edit_binding(
            "mouse-one",
            &dir,
            &ui_action(&original, 3, F13),
            |p, a, b| mouse.exchange(p, a, b)
        )
        .is_err());
        assert_eq!(mouse.writes().len(), 1);
        assert!(previous_binding(&dir, "mouse-one", original.profile).is_ok());
    }

    #[test]
    fn ui_noop_and_rejected_queries_never_write_or_create_a_backup() {
        for reject in [false, true] {
            let dir = backup_path().parent().unwrap().to_path_buf();
            let mut mouse = Mouse::new();
            mouse.fail_query = reject;
            let action = ui_action(&mouse.state, 3, mouse.state.bindings[3]);
            let result = edit_binding("mouse-one", &dir, &action, |p, a, b| {
                mouse.exchange(p, a, b)
            });
            assert_eq!(result.is_err(), reject);
            assert!(mouse.writes().is_empty());
            assert_eq!(std::fs::read_dir(dir).unwrap().count(), 0);
        }
    }

    #[test]
    fn ui_profile_races_and_acknowledgement_failures_do_not_retry() {
        for failure in [3, 4, 0x51, 0x50, 0xff] {
            let dir = backup_path().parent().unwrap().to_path_buf();
            let mut mouse = Mouse::new();
            let action = ui_action(&mouse.state, 3, F13);
            let mut calls = 0;
            let mut saved = false;
            assert!(edit_binding("mouse-one", &dir, &action, |p, a, b| {
                calls += 1;
                if (failure == 3 || failure == 4) && calls == failure {
                    mouse.state.profile += 1;
                }
                let r = mouse.exchange(p, a, b)?;
                if p[1] as usize == failure || failure == 0xff && saved {
                    anyhow::bail!("Simulated lost acknowledgement");
                }
                if p[1] == 0x50 {
                    saved = true;
                }
                Ok(r)
            })
            .is_err());
            assert_eq!(
                mouse.writes().len(),
                match failure {
                    3 | 4 => 0,
                    0x51 => 1,
                    _ => 2,
                }
            );
        }
    }

    #[test]
    fn ui_keeps_each_backup_and_restores_only_the_latest_edit() {
        let dir = backup_path().parent().unwrap().to_path_buf();
        let mut mouse = Mouse::new();
        for (slot, destination) in [(3, F13), (2, 0)] {
            let action = ui_action(&mouse.state, slot, destination);
            edit_binding("mouse-one", &dir, &action, |p, a, b| {
                mouse.exchange(p, a, b)
            })
            .unwrap();
        }
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        let undo = peripheral::Action::RestorePrevious {
            profile: mouse.state.profile,
            bindings: mouse.state.bindings,
        };
        edit_binding("mouse-one", &dir, &undo, |p, a, b| mouse.exchange(p, a, b)).unwrap();
        assert_eq!(mouse.state.bindings[2], 0x1f2);
        assert_eq!(mouse.state.bindings[3], F13);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
    }

    #[test]
    fn selects_only_the_thumb_button_that_is_not_enter() {
        let mut b = bindings();
        assert_eq!(target_slot(&b).unwrap(), 3);
        b.swap(3, 4);
        assert_eq!(target_slot(&b).unwrap(), 4);
    }

    #[test]
    fn ambiguous_or_unreadable_bindings_fail_closed() {
        for b in [[0; 8], [ENTER; 8], [0xffff; 8]] {
            assert!(target_slot(&b).is_err());
        }
        let mut b = bindings();
        b[3] = ENTER;
        assert!(target_slot(&b).is_err());
        b[3] = 0xffff;
        assert!(target_slot(&b).is_err());
    }

    struct Mouse {
        state: State,
        sent: Vec<[u8; 65]>,
        fail_query: bool,
        corrupt_readback: bool,
    }

    impl Mouse {
        fn new() -> Self {
            Self {
                state: State {
                    profile: 2,
                    bindings: bindings(),
                },
                sent: Vec::new(),
                fail_query: false,
                corrupt_readback: false,
            }
        }

        fn exchange(&mut self, p: &[u8; 65], _: usize, _: usize) -> Result<Vec<u8>> {
            self.sent.push(*p);
            let mut reply = p.to_vec();
            match (p[1], p[2]) {
                (0x12, _) if self.fail_query => anyhow::bail!("Device firmware rejected command"),
                (0x12, 0) => {
                    reply[11] = self.state.profile;
                    reply[12] = 1;
                }
                (0x12, 5) => {
                    for (i, binding) in self.state.bindings.iter().enumerate() {
                        reply[5 + i * 2..7 + i * 2].copy_from_slice(&binding.to_le_bytes());
                    }
                }
                (0x51, 0x21) => {
                    let source = u16::from_le_bytes([p[5], p[6]]);
                    let slot = crate::devices::peripheral::BUTTONS
                        .iter()
                        .position(|b| b.0 == source)
                        .unwrap();
                    self.state.bindings[slot] = u16::from_le_bytes([p[7], p[8]]);
                    if self.corrupt_readback {
                        self.state.bindings[4] = 0;
                    }
                }
                (0x50, 3) => {}
                _ => panic!("Unexpected packet: {p:02X?}"),
            }
            Ok(reply)
        }

        fn writes(&self) -> Vec<[u8; 65]> {
            self.sent.iter().filter(|p| p[1] != 0x12).copied().collect()
        }
    }

    fn backup_path() -> std::path::PathBuf {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "rgbit-f13-test-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        path.join("backup.json")
    }

    #[test]
    fn apply_and_undo_preserve_enter_profile_and_every_other_binding() {
        let path = backup_path();
        let mut mouse = Mouse::new();
        let original = mouse.state.clone();
        remap(false, "mouse-one", &path, |p, a, b| mouse.exchange(p, a, b)).unwrap();
        let backup = std::fs::read(&path).unwrap();
        assert_eq!(mouse.state.bindings[3], F13);
        assert_eq!(mouse.state.bindings[4], ENTER);
        assert_eq!(mouse.state.profile, original.profile);
        assert_eq!(
            mouse.writes(),
            crate::devices::peripheral::packets(
                false,
                &crate::devices::peripheral::Action::MouseBinding {
                    slot: 3,
                    destination: F13
                }
            )
            .unwrap()
        );
        remap(true, "mouse-one", &path, |p, a, b| mouse.exchange(p, a, b)).unwrap();
        assert_eq!(mouse.state, original);
        assert_eq!(std::fs::read(&path).unwrap(), backup);
        // Reapplying safely reuses, rather than overwrites, the original backup.
        remap(false, "mouse-one", &path, |p, a, b| mouse.exchange(p, a, b)).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), backup);
    }

    #[test]
    fn rejection_or_ambiguous_enter_never_sends_a_setting_command() {
        for mode in 0..3 {
            let path = backup_path();
            let mut mouse = Mouse::new();
            if mode == 0 {
                mouse.fail_query = true;
            }
            if mode == 1 {
                mouse.state.bindings[4] = 0x1e5;
            }
            if mode == 2 {
                mouse.state.bindings[3] = ENTER;
            }
            assert!(remap(false, "mouse-one", &path, |p, a, b| mouse.exchange(p, a, b)).is_err());
            assert!(mouse.writes().is_empty());
            assert!(!path.exists());
        }
    }

    #[test]
    fn undo_refuses_another_device_profile_or_changed_bindings() {
        let path = backup_path();
        let mut mouse = Mouse::new();
        remap(false, "mouse-one", &path, |p, a, b| mouse.exchange(p, a, b)).unwrap();
        let applied = mouse.state.clone();
        for mode in 0..3 {
            mouse.state = applied.clone();
            mouse.sent.clear();
            if mode == 1 {
                mouse.state.profile += 1;
            }
            if mode == 2 {
                mouse.state.bindings[2] = 0;
            }
            let identity = if mode == 0 {
                "another-mouse"
            } else {
                "mouse-one"
            };
            assert!(remap(true, identity, &path, |p, a, b| mouse.exchange(p, a, b)).is_err());
            assert!(mouse.writes().is_empty());
        }
    }

    #[test]
    fn failed_readback_does_not_save_to_flash_and_keeps_backup() {
        let path = backup_path();
        let mut mouse = Mouse::new();
        mouse.corrupt_readback = true;
        assert!(remap(false, "mouse-one", &path, |p, a, b| mouse.exchange(p, a, b)).is_err());
        assert_eq!(mouse.writes().len(), 1);
        assert!(path.exists());
    }

    #[test]
    fn already_f13_is_a_noop_and_backup_failure_prevents_writes() {
        let path = backup_path();
        let mut mouse = Mouse::new();
        mouse.state.bindings[3] = F13;
        remap(false, "mouse-one", &path, |p, a, b| mouse.exchange(p, a, b)).unwrap();
        assert!(mouse.writes().is_empty());
        assert!(!path.exists());
        mouse.state.bindings[3] = 0;
        std::fs::write(&path, "invalid backup, preserve this").unwrap();
        assert!(remap(false, "mouse-one", &path, |p, a, b| mouse.exchange(p, a, b)).is_err());
        assert!(mouse.writes().is_empty());
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "invalid backup, preserve this"
        );
    }

    #[test]
    fn swapped_thumb_buttons_and_original_back_action_roundtrip() {
        let path = backup_path();
        let mut mouse = Mouse::new();
        mouse.state.bindings.swap(3, 4);
        mouse.state.bindings[4] = 0x1e5;
        let original = mouse.state.clone();
        remap(false, "mouse-one", &path, |p, a, b| {
            if p[1] == 0x51 {
                assert!(
                    path.exists(),
                    "Undo must be durable before the binding write"
                );
            }
            mouse.exchange(p, a, b)
        })
        .unwrap();
        assert_eq!(mouse.state.bindings[3], ENTER);
        assert_eq!(mouse.state.bindings[4], F13);
        assert_eq!(
            &mouse.writes()[0][..9],
            &[0, 0x51, 0x21, 0, 0, 0xe5, 1, 0x68, 0]
        );
        remap(true, "mouse-one", &path, |p, a, b| mouse.exchange(p, a, b)).unwrap();
        assert_eq!(mouse.state, original);
    }

    #[test]
    fn short_unrelated_or_rejected_binding_replies_prevent_writes() {
        for mode in 0..4 {
            let path = backup_path();
            let mut mouse = Mouse::new();
            assert!(remap(false, "mouse-one", &path, |p, a, b| {
                let mut reply = mouse.exchange(p, a, b)?;
                if p[1..3] == [0x12, 5] {
                    match mode {
                        0 => reply.truncate(20),
                        1 => reply[2] = 4,
                        2 => reply[3] = 1,
                        _ => {
                            reply[1] = 0xff;
                            reply[2] = 0xaa;
                        }
                    }
                }
                Ok(reply)
            })
            .is_err());
            assert!(mouse.writes().is_empty());
            assert!(!path.exists());
        }
    }

    #[test]
    fn profile_change_during_read_and_state_change_before_write_are_refused() {
        for change_at in [3, 4] {
            let path = backup_path();
            let mut mouse = Mouse::new();
            let mut queries = 0;
            assert!(remap(false, "mouse-one", &path, |p, a, b| {
                queries += 1;
                if queries == change_at {
                    mouse.state.profile += 1;
                }
                mouse.exchange(p, a, b)
            })
            .is_err());
            assert!(mouse.writes().is_empty());
        }
    }

    #[test]
    fn missing_undo_or_different_existing_backup_prevents_writes() {
        let path = backup_path();
        let mut mouse = Mouse::new();
        assert!(remap(true, "mouse-one", &path, |p, a, b| mouse.exchange(p, a, b)).is_err());
        assert!(mouse.writes().is_empty());
        let backup = Backup {
            version: 1,
            identity: "another-mouse".into(),
            before: mouse.state.clone(),
        };
        let saved = serde_json::to_vec(&backup).unwrap();
        std::fs::write(&path, &saved).unwrap();
        assert!(remap(false, "mouse-one", &path, |p, a, b| mouse.exchange(p, a, b)).is_err());
        assert!(mouse.writes().is_empty());
        assert_eq!(std::fs::read(&path).unwrap(), saved);
    }

    #[test]
    fn acknowledgement_and_final_read_failures_report_uncertain_state_without_retry() {
        for failure in [0x51, 0x50, 0x12] {
            let path = backup_path();
            let mut mouse = Mouse::new();
            let mut saved = false;
            let result = remap(false, "mouse-one", &path, |p, a, b| {
                let reply = mouse.exchange(p, a, b)?;
                if (failure == 0x12 && saved) || (failure != 0x12 && p[1] == failure) {
                    anyhow::bail!("Simulated timeout");
                }
                if p[1] == 0x50 {
                    saved = true;
                }
                Ok(reply)
            });
            assert!(result.is_err());
            assert!(path.exists());
            assert_eq!(mouse.writes().len(), if failure == 0x51 { 1 } else { 2 });
        }
    }

    #[test]
    fn invalid_operation_and_short_profile_reply_fail_before_device_access() {
        assert!(run("not-an-action", &backup_path())
            .unwrap_err()
            .to_string()
            .contains("Usage:"));
        assert!(parse_profile(&[0, 0x12, 0]).is_err());
        let mut reply = [0; 13];
        reply[1] = 0x12;
        reply[11] = 5;
        reply[12] = 1;
        assert!(parse_profile(&reply).is_err());
        reply[11] = 0;
        reply[3] = 1;
        assert!(parse_profile(&reply).is_err());
    }
}
