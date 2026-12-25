//! Four opt-in app-launch shortcuts; executable paths only, no shell interpolation.
use anyhow::{ensure, Result};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use std::time::Duration;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{PeekMessageW, MSG, PM_REMOVE, WM_HOTKEY};
pub struct Launcher {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
    pub errors: mpsc::Receiver<String>,
}
impl Launcher {
    pub fn start(paths: [String; 4]) -> Result<Self> {
        for p in paths.iter().filter(|p| !p.is_empty()) {
            let path = std::path::Path::new(p);
            ensure!(
                path.is_absolute()
                    && path.is_file()
                    && path
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("exe")),
                "Choose an existing absolute .exe path"
            );
        }
        ensure!(
            paths.iter().any(|p| !p.is_empty()),
            "Configure at least one application"
        );
        let stop = Arc::new(AtomicBool::new(false));
        let signal = stop.clone();
        let (ready_tx, ready_rx) = mpsc::channel();
        let (error_tx, errors) = mpsc::channel();
        let thread = std::thread::spawn(move || unsafe {
            let mut ids = Vec::new();
            for (slot, path) in paths.iter().enumerate().filter(|(_, p)| !p.is_empty()) {
                let id = 0x5200 + slot as i32;
                if RegisterHotKey(
                    std::ptr::null_mut(),
                    id,
                    MOD_CONTROL | MOD_SHIFT | MOD_ALT | MOD_NOREPEAT,
                    0x70 + slot as u32,
                ) == 0
                {
                    for id in ids {
                        UnregisterHotKey(std::ptr::null_mut(), id);
                    }
                    let _ = ready_tx.send(Err(format!(
                        "Ctrl+Shift+Alt+F{} is already registered or unavailable",
                        slot + 1
                    )));
                    return;
                }
                let _ = path;
                ids.push(id);
            }
            let _ = ready_tx.send(Ok(()));
            let mut msg: MSG = std::mem::zeroed();
            while !signal.load(Ordering::Relaxed) {
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    if msg.message == WM_HOTKEY {
                        let slot = msg.wParam.saturating_sub(0x5200);
                        if let Some(path) = paths.get(slot).filter(|p| !p.is_empty()) {
                            if let Err(e) = std::process::Command::new(path).spawn() {
                                let _ = error_tx.send(format!("Could not launch application: {e}"));
                            }
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(30));
            }
            for id in ids {
                UnregisterHotKey(std::ptr::null_mut(), id);
            }
        });
        match ready_rx.recv_timeout(Duration::from_secs(2)) {
            Ok(Ok(())) => Ok(Self {
                stop,
                thread: Some(thread),
                errors,
            }),
            result => {
                stop.store(true, Ordering::Relaxed);
                let _ = thread.join();
                anyhow::bail!(
                    "{}",
                    match result {
                        Ok(Err(e)) => e,
                        _ => "Launch shortcut registration timed out".into(),
                    }
                );
            }
        }
    }
}
impl Drop for Launcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
