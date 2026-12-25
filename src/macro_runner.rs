//! In-process Win32 macro runner for Gladius III Wireless mouse buttons.
//!
//! Maps mouse buttons assigned to saved macros onto unused F14..F20 triggers
//! (never touching F13, which is reserved for user shortcuts like Howl).
//! Zero external daemons, zero services, zero ASUS SDK DLLs.

use crate::config::SavedMacro;
use crate::devices::peripheral::MacroStep;
use std::collections::BTreeMap;
use std::mem::size_of;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::Duration;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, SendInput, UnregisterHotKey, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MOD_NOREPEAT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{PeekMessageW, MSG, PM_REMOVE, WM_HOTKEY};

/// First HID usage code used for RGBit mouse-macro triggers (F14 = 0x69 .. F20 = 0x6F).
pub const MOUSE_MACRO_HID_BASE: u16 = 0x0069;
/// Windows virtual-key base matching F14..F20 (VK_F14 = 0x7D .. VK_F20 = 0x83).
const VK_F14: u32 = 0x7D;
const HOTKEY_ID_BASE: i32 = 0x5300;
pub const MAX_MOUSE_MACRO_SLOTS: usize = 7; // F14..=F20

/// Returns the HID destination code (`0x69..=0x6F`, i.e. F14..=F20) for a mouse button slot
/// (skipping slot 0 = Left Click, which stays protected).
pub fn hid_trigger_for_slot(slot: u8) -> Option<u16> {
    if (1..=MAX_MOUSE_MACRO_SLOTS as u8).contains(&slot) {
        Some(MOUSE_MACRO_HID_BASE + (slot - 1) as u16)
    } else {
        None
    }
}

pub struct MacroRunner {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl MacroRunner {
    /// Start listening for any configured mouse-macro trigger keys (F14..=F20).
    /// Returns `None` if no valid mouse macro bindings are active.
    pub fn start(
        binds: &BTreeMap<u8, String>,
        macros: &[SavedMacro],
    ) -> Option<Self> {
        let mut active: Vec<(u8, u32, Vec<MacroStep>)> = Vec::new();
        for (&slot, macro_id) in binds {
            if !(1..=MAX_MOUSE_MACRO_SLOTS as u8).contains(&slot) {
                continue;
            }
            if let Some(m) = macros.iter().find(|m| m.id == *macro_id && !m.steps.is_empty()) {
                active.push((slot, VK_F14 + (slot - 1) as u32, m.steps.clone()));
            }
        }
        if active.is_empty() {
            return None;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let signal = stop.clone();
        let thread = std::thread::spawn(move || unsafe {
            let mut registered = Vec::new();
            for (slot, vk, _) in &active {
                let id = HOTKEY_ID_BASE + *slot as i32;
                if RegisterHotKey(std::ptr::null_mut(), id, MOD_NOREPEAT, *vk) != 0 {
                    registered.push(id);
                }
            }
            let mut msg: MSG = std::mem::zeroed();
            while !signal.load(Ordering::Relaxed) {
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if msg.message == WM_HOTKEY {
                        let slot = (msg.wParam as i32 - HOTKEY_ID_BASE) as u8;
                        if let Some((_, _, steps)) = active.iter().find(|(s, _, _)| *s == slot) {
                            let steps_clone = steps.clone();
                            let stop_flag = signal.clone();
                            std::thread::spawn(move || play_steps(&steps_clone, &stop_flag));
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(12));
            }
            for id in registered {
                UnregisterHotKey(std::ptr::null_mut(), id);
            }
        });
        Some(Self {
            stop,
            thread: Some(thread),
        })
    }
}

impl Drop for MacroRunner {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn play_steps(steps: &[MacroStep], stop: &AtomicBool) {
    for step in steps {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if let Some((vk, extended)) = falchion_code_to_vk(step.key) {
            send_vk(vk, step.press, extended);
        }
        if step.delay_ms > 0 {
            std::thread::sleep(Duration::from_millis(step.delay_ms.min(5000) as u64));
        }
    }
}

fn send_vk(vk: u16, press: bool, extended: bool) {
    let mut flags = 0u32;
    if !press {
        flags |= KEYEVENTF_KEYUP;
    }
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        SendInput(1, &input, size_of::<INPUT>() as i32);
    }
}

/// Translate an ASUS Falchion M602 action code (used in `MacroStep.key`) to `(VK_*, is_extended)`.
pub fn falchion_code_to_vk(code: u8) -> Option<(u16, bool)> {
    let pair = match code {
        0x6e => (0x1B, false), // Esc
        0x01 => (0xC0, false), // `
        0x02 => (0x31, false), // 1
        0x03 => (0x32, false), // 2
        0x04 => (0x33, false), // 3
        0x05 => (0x34, false), // 4
        0x06 => (0x35, false), // 5
        0x07 => (0x36, false), // 6
        0x08 => (0x37, false), // 7
        0x09 => (0x38, false), // 8
        0x0a => (0x39, false), // 9
        0x0b => (0x30, false), // 0
        0x0c => (0xBD, false), // -
        0x0d => (0xBB, false), // =
        0x0f => (0x08, false), // Backspace
        0x10 => (0x09, false), // Tab
        0x11 => (0x51, false), // Q
        0x12 => (0x57, false), // W
        0x13 => (0x45, false), // E
        0x14 => (0x52, false), // R
        0x15 => (0x54, false), // T
        0x16 => (0x59, false), // Y
        0x17 => (0x55, false), // U
        0x18 => (0x49, false), // I
        0x19 => (0x4F, false), // O
        0x1a => (0x50, false), // P
        0x1b => (0xDB, false), // [
        0x1c => (0xDD, false), // ]
        0x1d => (0xDC, false), // \
        0x1e => (0x14, false), // Caps Lock
        0x1f => (0x41, false), // A
        0x20 => (0x53, false), // S
        0x21 => (0x44, false), // D
        0x22 => (0x46, false), // F
        0x23 => (0x47, false), // G
        0x24 => (0x48, false), // H
        0x25 => (0x4A, false), // J
        0x26 => (0x4B, false), // K
        0x27 => (0x4C, false), // L
        0x28 => (0xBA, false), // ;
        0x29 => (0xDE, false), // '
        0x2b => (0x0D, false), // Enter
        0x2c => (0xA0, false), // Left Shift
        0x2e => (0x5A, false), // Z
        0x2f => (0x58, false), // X
        0x30 => (0x43, false), // C
        0x31 => (0x56, false), // V
        0x32 => (0x42, false), // B
        0x33 => (0x4E, false), // N
        0x34 => (0x4D, false), // M
        0x35 => (0xBC, false), // ,
        0x36 => (0xBE, false), // .
        0x37 => (0xBF, false), // /
        0x39 => (0xA1, true),  // Right Shift
        0x3a => (0xA2, false), // Left Ctrl
        0x3b => (0x5B, true),  // Left Win
        0x3c => (0xA4, false), // Left Alt
        0x3d => (0x20, false), // Space
        0x3e => (0xA5, true),  // Right Alt
        0x40 => (0xA3, true),  // Right Ctrl
        0x41 => (0x5D, true),  // Menu / Apps
        0x4b => (0x2D, true),  // Insert
        0x4c => (0x2E, true),  // Delete
        0x4f => (0x25, true),  // Left
        0x50 => (0x24, true),  // Home
        0x51 => (0x23, true),  // End
        0x53 => (0x26, true),  // Up
        0x54 => (0x28, true),  // Down
        0x55 => (0x21, true),  // Page Up
        0x56 => (0x22, true),  // Page Down
        0x59 => (0x27, true),  // Right
        0x70..=0x7b => (0x70 + (code - 0x70) as u16, false), // F1..F12
        0x7c => (0x2C, true),  // Print Screen
        0x7d => (0x91, false), // Scroll Lock
        0x7e => (0x13, false), // Pause
        0x80 => (0x5C, true),  // Right Win
        0xb4 => (0xB1, true),  // Previous Track
        0xb5 => (0xB0, true),  // Next Track
        0xb6 => (0xB2, true),  // Stop
        0xb7 => (0xB3, true),  // Play/Pause
        0xb8 => (0xAD, true),  // Volume Mute
        0xbb => (0xAF, true),  // Volume Up
        0xbc => (0xAE, true),  // Volume Down
        _ => return None,
    };
    Some(pair)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_macro_triggers_skip_left_click_and_f13() {
        assert_eq!(hid_trigger_for_slot(0), None);
        assert_eq!(hid_trigger_for_slot(1), Some(0x0069)); // F14 (F13 = 0x68 stays untouched)
        assert_eq!(hid_trigger_for_slot(7), Some(0x006F)); // F20
        assert_eq!(hid_trigger_for_slot(8), None);
    }

    #[test]
    fn falchion_codes_map_to_expected_windows_vks() {
        assert_eq!(falchion_code_to_vk(0x3a), Some((0xA2, false))); // LCtrl
        assert_eq!(falchion_code_to_vk(0x30), Some((0x43, false))); // C
        assert_eq!(falchion_code_to_vk(0x6e), Some((0x1B, false))); // Esc
        assert_eq!(falchion_code_to_vk(0x70), Some((0x70, false))); // F1
        assert_eq!(falchion_code_to_vk(0xb7), Some((0xB3, true)));  // Media Play/Pause
    }
}
