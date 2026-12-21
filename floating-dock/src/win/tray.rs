//! Notification-area (system tray) icon.
//!
//! It gives a reliable way back into Floating Dock's windows — open Settings,
//! Spotlight or Launchpad, or quit — even if the Dock is auto-hidden.

use super::ffi::*;
use super::shellops;
use super::util::*;

const TRAY_UID: UINT = 1;

pub fn init(root: HWND) {
    unsafe {
        let mut data = NOTIFYICONDATAW::default();
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as DWORD;
        data.hWnd = root;
        data.uID = TRAY_UID;
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = WM_FD_TRAY;
        data.hIcon = LoadIconW(0, 32512 as *const u16); // IDI_APPLICATION
        let tip = "Floating Dock";
        for (i, ch) in tip.encode_utf16().enumerate() {
            data.szTip[i] = ch;
        }
        Shell_NotifyIconW(NIM_ADD, &data);
    }
}

pub fn handle_message(root: HWND, l: LPARAM) {
    let event = (l & 0xFFFF) as u32;
    match event {
        // WM_RBUTTONUP / WM_CONTEXTMENU
        0x0205 | 0x007B => {
            let mut pt = POINT::default();
            unsafe {
                GetCursorPos(&mut pt);
                let menu = CreatePopupMenu();
                if menu == 0 {
                    return;
                }
                let items = [
                    ("Open Settings...", 1usize),
                    ("Open Spotlight", 2),
                    ("Open Launchpad", 3),
                    ("Open Settings folder", 4),
                ];
                for (text, id) in items {
                    let w = to_wide(text);
                    AppendMenuW(menu, MF_STRING, id, w.as_ptr());
                }
                AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
                let quit = to_wide("Quit Floating Dock");
                AppendMenuW(menu, MF_STRING, 9, quit.as_ptr());
                let cmd = TrackPopupMenuEx(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, root, std::ptr::null());
                DestroyMenu(menu);
                match cmd {
                    1 => {
                        PostMessageW(root, WM_FD_SETTINGS, 0, 0);
                    }
                    2 => {
                        PostMessageW(root, WM_FD_SPOTLIGHT, 0, 0);
                    }
                    3 => {
                        PostMessageW(root, WM_FD_LAUNCHPAD, 0, 0);
                    }
                    4 => {
                        let path = crate::config::config_path();
                        let dir = match path.rfind('\\') {
                            Some(i) => path[..i].to_string(),
                            None => path,
                        };
                        shellops::open(&dir);
                    }
                    9 => {
                        let mut data = NOTIFYICONDATAW::default();
                        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as DWORD;
                        data.hWnd = root;
                        data.uID = TRAY_UID;
                        Shell_NotifyIconW(NIM_DELETE, &data);
                        PostMessageW(root, WM_CLOSE, 0, 0);
                    }
                    _ => {}
                }
            }
        }
        // WM_LBUTTONUP / WM_LBUTTONDBLCLK: open Settings.
        0x0202 | 0x0203 => unsafe {
            PostMessageW(root, WM_FD_SETTINGS, 0, 0);
        },
        _ => {}
    }
}
