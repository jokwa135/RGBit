//! Native Win32 system tray icon and single-instance wakeup window.
//!
//! Uses direct Win32 calls instead of `tray-icon` because RGBit runs elevated
//! (`requireAdministrator`), while desktop shells (Windows Explorer or RustyFiles Shell)
//! run at medium integrity:
//! 1. Explicitly allows the tray callback, `TaskbarCreated`, and `RGBit.ShowWindow`
//!    messages through UIPI via `ChangeWindowMessageFilterEx`.
//! 2. Never depends on `Shell_NotifyIconGetRect` (which fails in overflow trays and
//!    alternate shells that do not answer rect queries) — positions the context menu
//!    directly from `GetCursorPos`.
//! 3. Uses a unique window class (`RGBitTrayWindow`) so a second launch wakes RGBit
//!    cleanly without colliding with unrelated windows titled `"RGBit"`.

use std::cell::Cell;
use std::mem::size_of;
use std::ptr;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, AppendMenuW, BringWindowToTop, ChangeWindowMessageFilterEx,
    CreateIcon, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, FindWindowW, GetCursorPos, GetWindowLongPtrW, GetWindowThreadProcessId,
    IsIconic, PostMessageW, RegisterClassW, RegisterWindowMessageW, SetForegroundWindow,
    SetMenuDefaultItem, SetWindowLongPtrW, ShowWindow, TrackPopupMenu, CREATESTRUCTW,
    GWLP_USERDATA, HICON, MF_SEPARATOR, MF_STRING, MSGFLT_ALLOW, SW_RESTORE, SW_SHOW,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP,
    WM_CONTEXTMENU, WM_CREATE, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NCCREATE, WM_NULL,
    WM_RBUTTONUP, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};

const TRAY_ICON_ID: u32 = 1;
const WM_TRAY_CALLBACK: u32 = WM_APP + 1;

const CMD_SHOW: usize = 1001;
const CMD_OFF: usize = 1002;
const CMD_QUIT: usize = 1003;

const CLASS_NAME: &str = "RGBitTrayWindow";
const SHOW_MESSAGE_NAME: &str = "RGBit.ShowWindow";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Show,
    LightsOff,
    Quit,
}

fn encode_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn taskbar_created_msg() -> u32 {
    static MSG: OnceLock<u32> = OnceLock::new();
    *MSG.get_or_init(|| {
        let name = encode_wide("TaskbarCreated");
        unsafe { RegisterWindowMessageW(name.as_ptr()) }
    })
}

fn show_existing_msg() -> u32 {
    static MSG: OnceLock<u32> = OnceLock::new();
    *MSG.get_or_init(|| {
        let name = encode_wide(SHOW_MESSAGE_NAME);
        unsafe { RegisterWindowMessageW(name.as_ptr()) }
    })
}

fn create_rgba_icon(rgba: &[u8], width: u32, height: u32) -> HICON {
    let pixel_count = (width * height) as usize;
    if rgba.len() != pixel_count * 4 {
        return ptr::null_mut();
    }
    let mut bgra = rgba.to_vec();
    let mut and_mask = Vec::with_capacity(pixel_count);
    for px in bgra.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
        and_mask.push(px[3].wrapping_sub(u8::MAX));
    }
    unsafe {
        CreateIcon(
            ptr::null_mut(),
            width as i32,
            height as i32,
            1,
            32,
            and_mask.as_ptr(),
            bgra.as_ptr(),
        )
    }
}

struct TrayState {
    hicon: HICON,
    on_action: Box<dyn Fn(TrayAction) + Send + 'static>,
    menu_open: Cell<bool>,
    last_menu_close: Cell<Option<Instant>>,
}

pub struct TrayIcon {
    hwnd: HWND,
    hicon: HICON,
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        unsafe {
            remove_tray_icon(self.hwnd);
            if !self.hwnd.is_null() {
                DestroyWindow(self.hwnd);
            }
            if !self.hicon.is_null() {
                DestroyIcon(self.hicon);
            }
        }
    }
}

pub fn create(on_action: Box<dyn Fn(TrayAction) + Send + 'static>) -> Option<TrayIcon> {
    let hicon = create_rgba_icon(include_bytes!("../assets/rgbit-32.rgba"), 32, 32);
    if hicon.is_null() {
        return None;
    }

    let class_name = encode_wide(CLASS_NAME);
    let show_msg = show_existing_msg();
    let taskbar_msg = taskbar_created_msg();

    unsafe {
        let hinstance = GetModuleHandleW(ptr::null());
        let wnd_class = WNDCLASSW {
            lpfnWndProc: Some(tray_wnd_proc),
            hInstance: hinstance,
            lpszClassName: class_name.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wnd_class);

        let state = Rc::new(TrayState {
            hicon,
            on_action,
            menu_open: Cell::new(false),
            last_menu_close: Cell::new(None),
        });
        let state_ptr = Rc::into_raw(state);

        let hwnd = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            ptr::null(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            state_ptr as _,
        );
        if hwnd.is_null() {
            drop(Rc::from_raw(state_ptr));
            DestroyIcon(hicon);
            return None;
        }

        // Allow tray clicks, taskbar restarts, and second-instance show requests through UIPI.
        ChangeWindowMessageFilterEx(hwnd, WM_TRAY_CALLBACK, MSGFLT_ALLOW, ptr::null_mut());
        if taskbar_msg != 0 {
            ChangeWindowMessageFilterEx(hwnd, taskbar_msg, MSGFLT_ALLOW, ptr::null_mut());
        }
        if show_msg != 0 {
            ChangeWindowMessageFilterEx(hwnd, show_msg, MSGFLT_ALLOW, ptr::null_mut());
        }

        add_tray_icon(hwnd, hicon);
        Some(TrayIcon { hwnd, hicon })
    }
}

/// Ask an already-running RGBit instance to show and focus its main window.
pub fn notify_existing_instance() -> bool {
    let class_name = encode_wide(CLASS_NAME);
    let show_msg = show_existing_msg();
    unsafe {
        let tray_hwnd = FindWindowW(class_name.as_ptr(), ptr::null());
        if !tray_hwnd.is_null() && show_msg != 0 {
            let mut pid = 0u32;
            GetWindowThreadProcessId(tray_hwnd, &mut pid);
            if pid != 0 {
                AllowSetForegroundWindow(pid);
            }
            if PostMessageW(tray_hwnd, show_msg, 0, 0) != 0 {
                return true;
            }
        }
        // Fallback for an older running instance that has no RGBitTrayWindow yet.
        let tao_class = encode_wide("Window Class");
        let title = encode_wide("RGBit");
        let hwnd = FindWindowW(tao_class.as_ptr(), title.as_ptr());
        if !hwnd.is_null() {
            bring_window_to_front(hwnd);
            return true;
        }
    }
    false
}

/// Show, unminimize, and focus a Win32 window handle.
pub fn bring_window_to_front(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        } else {
            ShowWindow(hwnd, SW_SHOW);
        }
        BringWindowToTop(hwnd);
        SetForegroundWindow(hwnd);
    }
}

unsafe fn add_tray_icon(hwnd: HWND, hicon: HICON) -> bool {
    let mut tip = [0u16; 128];
    for (dst, src) in tip.iter_mut().zip(encode_wide("RGBit")) {
        *dst = src;
    }
    let nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY_CALLBACK,
        hIcon: hicon,
        szTip: tip,
        ..std::mem::zeroed()
    };
    Shell_NotifyIconW(NIM_ADD, &nid) != 0
}

unsafe fn remove_tray_icon(hwnd: HWND) {
    let nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        ..std::mem::zeroed()
    };
    Shell_NotifyIconW(NIM_DELETE, &nid);
}

unsafe fn show_context_menu(hwnd: HWND) -> Option<TrayAction> {
    let hmenu = CreatePopupMenu();
    if hmenu.is_null() {
        return None;
    }
    let show_label = encode_wide("Show RGBit");
    let off_label = encode_wide("Lights off");
    let quit_label = encode_wide("Quit");
    AppendMenuW(hmenu, MF_STRING, CMD_SHOW, show_label.as_ptr());
    AppendMenuW(hmenu, MF_STRING, CMD_OFF, off_label.as_ptr());
    AppendMenuW(hmenu, MF_SEPARATOR, 0, ptr::null());
    AppendMenuW(hmenu, MF_STRING, CMD_QUIT, quit_label.as_ptr());
    SetMenuDefaultItem(hmenu, CMD_SHOW as u32, 0);

    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    let selected = TrackPopupMenu(
        hmenu,
        TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
        pt.x,
        pt.y,
        0,
        hwnd,
        ptr::null(),
    ) as usize;
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(hmenu);

    match selected {
        CMD_SHOW => Some(TrayAction::Show),
        CMD_OFF => Some(TrayAction::LightsOff),
        CMD_QUIT => Some(TrayAction::Quit),
        _ => None,
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const TrayState;
    if state_ptr.is_null() {
        return if msg == WM_CREATE {
            -1
        } else {
            DefWindowProcW(hwnd, msg, wparam, lparam)
        };
    }

    if msg == WM_DESTROY {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        drop(Rc::from_raw(state_ptr));
        return 0;
    }

    // Hold an owned Rc for the duration of this dispatch so nested loops (TrackPopupMenu)
    // can never observe freed state if WM_DESTROY runs re-entrantly.
    Rc::increment_strong_count(state_ptr);
    let state = Rc::from_raw(state_ptr);

    if msg == taskbar_created_msg() && msg != 0 {
        remove_tray_icon(hwnd);
        add_tray_icon(hwnd, state.hicon);
        return 0;
    }

    if msg == show_existing_msg() && msg != 0 {
        (state.on_action)(TrayAction::Show);
        return 0;
    }

    if msg == WM_TRAY_CALLBACK {
        let event = (lparam as u32) & 0xFFFF;
        match event {
            WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                (state.on_action)(TrayAction::Show);
                return 0;
            }
            WM_RBUTTONUP | WM_CONTEXTMENU => {
                if state.menu_open.get() {
                    return 0;
                }
                // Some shells send WM_CONTEXTMENU right after WM_RBUTTONUP; avoid reopening.
                if event == WM_CONTEXTMENU
                    && state
                        .last_menu_close
                        .get()
                        .is_some_and(|t| t.elapsed() < Duration::from_millis(250))
                {
                    return 0;
                }
                state.menu_open.set(true);
                let action = show_context_menu(hwnd);
                state.menu_open.set(false);
                state.last_menu_close.set(Some(Instant::now()));
                if let Some(action) = action {
                    (state.on_action)(action);
                }
                return 0;
            }
            _ => return 0,
        }
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    #[test]
    fn tray_window_handles_show_message_without_shell() {
        let shows = Arc::new(AtomicUsize::new(0));
        let counter = shows.clone();
        let tray = create(Box::new(move |action| {
            if action == TrayAction::Show {
                counter.fetch_add(1, Ordering::SeqCst);
            }
        }))
        .expect("create tray window");

        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW(
                tray.hwnd,
                show_existing_msg(),
                0,
                0,
            );
            windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW(
                tray.hwnd,
                WM_TRAY_CALLBACK,
                TRAY_ICON_ID as usize,
                WM_LBUTTONUP as isize,
            );
            windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW(
                tray.hwnd,
                WM_TRAY_CALLBACK,
                TRAY_ICON_ID as usize,
                WM_LBUTTONDBLCLK as isize,
            );
        }

        assert_eq!(shows.load(Ordering::SeqCst), 3);
        drop(tray);
    }
}
