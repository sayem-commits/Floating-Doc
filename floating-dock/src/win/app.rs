//! Application controller: owns the windows, the message loop, hotkeys and
//! keeps every component in sync.

use std::cell::RefCell;

use crate::config::{self, Config};
use super::ffi::*;
use super::shellops;
use super::util::*;
use super::window::DockState;

const HOTKEY_SPOTLIGHT: i32 = 0x1001;
const HOTKEY_LAUNCHPAD: i32 = 0x1002;

/// Global controller state (single UI thread).
pub struct App {
    pub hwnd: HWND,
    pub dock: DockState,
    pub cfg: Config,
    pub menubar_hwnd: HWND,
    pub search_hwnd: HWND,
    pub launchpad_hwnd: HWND,
    pub settings_hwnd: HWND,
    pub tray_hwnd: HWND,
    pub search_hotkey: Option<(u32, u32)>,
    pub launchpad_hotkey: Option<(u32, u32)>,
}

thread_local! {
    static APP: RefCell<Option<Box<App>>> = const { RefCell::new(None) };
}

/// Access the dock state (used by its window procedure and timers).
pub fn with_dock<T>(f: impl FnOnce(&mut DockState) -> T) -> Option<T> {
    // Re-entrancy safe: modal menus (TrackPopupMenuEx) pump messages, which can
    // deliver a timer back into this thread while the state is borrowed.
    APP.with(|a| {
        let mut a = a.try_borrow_mut().ok()?;
        a.as_mut().map(|app| f(&mut app.dock))
    })
}

/// The main controller window (handles hotkeys, timers, tray messages).
pub fn root_hwnd() -> HWND {
    APP.with(|a| a.borrow().as_ref().map(|app| app.hwnd).unwrap_or(0))
}

impl App {
    fn new(hwnd: HWND, dock: DockState, cfg: Config) -> App {
        App {
            hwnd,
            dock,
            cfg,
            menubar_hwnd: 0,
            search_hwnd: 0,
            launchpad_hwnd: 0,
            settings_hwnd: 0,
            tray_hwnd: 0,
            search_hotkey: None,
            launchpad_hotkey: None,
        }
    }

    pub fn register_hotkeys(&mut self) {
        unsafe {
            if self.search_hotkey.is_some() {
                UnregisterHotKey(self.hwnd, HOTKEY_SPOTLIGHT);
            }
            if self.launchpad_hotkey.is_some() {
                UnregisterHotKey(self.hwnd, HOTKEY_LAUNCHPAD);
            }
        }
        self.search_hotkey = config::parse_hotkey(&self.cfg.search_hotkey);
        self.launchpad_hotkey = config::parse_hotkey(&self.cfg.launchpad_hotkey);
        unsafe {
            if let Some((mods, vk)) = self.search_hotkey {
                if RegisterHotKey(self.hwnd, HOTKEY_SPOTLIGHT, mods, vk) == 0 {
                    self.search_hotkey = None;
                }
            }
            if let Some((mods, vk)) = self.launchpad_hotkey {
                if RegisterHotKey(self.hwnd, HOTKEY_LAUNCHPAD, mods, vk) == 0 {
                    self.launchpad_hotkey = None;
                }
            }
        }
    }

    pub fn apply_config(&mut self) {
        self.cfg = config::load();
        self.dock.reload_config(self.cfg.clone());
        self.register_hotkeys();
        let _ = shellops::set_autostart(self.cfg.autostart);
        super::menubar::reload(self.cfg.clone());
    }

    pub fn on_hotkey(&mut self, id: i32) {
        match id {
            HOTKEY_SPOTLIGHT => {
                super::search::toggle();
            }
            HOTKEY_LAUNCHPAD => {
                super::launchpad::toggle();
            }
            _ => {}
        }
    }
}

pub unsafe extern "system" fn root_wndproc(hwnd: HWND, msg: UINT, w: WPARAM, l: LPARAM) -> LRESULT {
    // Explorer restarts broadcast this message; re-add the tray icon.
    let taskbar_created = RegisterWindowMessageW(to_wide("TaskbarCreated").as_ptr());
    if taskbar_created != 0 && msg == taskbar_created {
        super::tray::init(hwnd);
        return 0;
    }
    match msg {
        WM_FD_TRAY => {
            super::tray::handle_message(hwnd, l);
            0
        }
        WM_HOTKEY => {
            APP.with(|a| {
                if let Ok(mut a) = a.try_borrow_mut() {
                    if let Some(app) = a.as_mut() {
                        app.on_hotkey(w as i32);
                    }
                }
            });
            0
        }
        WM_FD_RELOAD => {
            APP.with(|a| {
                if let Ok(mut a) = a.try_borrow_mut() {
                    if let Some(app) = a.as_mut() {
                        app.apply_config();
                    }
                }
            });
            0
        }
        WM_FD_SETTINGS => {
            super::settings_ui::open();
            0
        }
        WM_FD_SPOTLIGHT => {
            super::search::toggle();
            0
        }
        WM_FD_LAUNCHPAD => {
            super::launchpad::toggle();
            0
        }
        WM_SETTINGCHANGE => {
            // Windows colour / theme / DPI / work area change.
            APP.with(|a| {
                if let Ok(mut a) = a.try_borrow_mut() {
                    if let Some(app) = a.as_mut() {
                        let cfg = config::load();
                        app.cfg = cfg.clone();
                        app.dock.reload_config(cfg.clone());
                        super::menubar::reload(cfg);
                    }
                }
            });
            0
        }
        WM_DISPLAYCHANGE => {
            APP.with(|a| {
                if let Ok(mut a) = a.try_borrow_mut() {
                    if let Some(app) = a.as_mut() {
                        app.dock.relayout();
                        super::menubar::relayout();
                    }
                }
            });
            0
        }
        WM_TIMER => 0,
        WM_ENDSESSION | WM_QUERYENDSESSION => {
            if msg == WM_QUERYENDSESSION {
                // Allow the session to end; dock has nothing to lose.
                1
            } else {
                PostQuitMessage(0);
                0
            }
        }
        WM_CLOSE => {
            PostQuitMessage(0);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

/// Load the settings file, creating it with defaults on first launch so the
/// user has something to edit at `%APPDATA%\\FloatingDock\\config.ini`.
fn load_or_create_config() -> Config {
    let cfg = config::load();
    let path = config::config_path();
    if !std::path::Path::new(&path).exists() {
        let _ = config::save(&cfg);
    }
    cfg
}

fn register_root_class() -> HWND {
    let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };
    let class_w = to_wide("FloatingDockRoot");
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as UINT,
        style: 0,
        lpfnWndProc: Some(root_wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: 0,
        hCursor: 0,
        hbrBackground: 0,
        lpszMenuName: std::ptr::null(),
        lpszClassName: class_w.as_ptr(),
        hIconSm: 0,
    };
    unsafe {
        RegisterClassExW(&wc);
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_w.as_ptr(),
            class_w.as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            0,
            0,
            hinstance,
            std::ptr::null_mut(),
        )
    }
}

/// Show a fatal startup error in a message box. Release builds use the
/// Windows GUI subsystem, so there is no console to print to.
fn fatal(title: &str, text: &str) {
    unsafe {
        let t = to_wide(text);
        let c = to_wide(title);
        MessageBoxW(0, t.as_ptr(), c.as_ptr(), MB_OK | MB_ICONERROR);
    }
}

pub fn run() {
    // Install a panic hook that reports the failure instead of vanishing.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = format!("Floating Dock hit an unexpected error:\n\n{info}\n\nIf this keeps happening, delete %APPDATA%\\FloatingDock\\config.ini and try again.");
        unsafe {
            let t = to_wide(&msg);
            let c = to_wide("Floating Dock");
            MessageBoxW(0, t.as_ptr(), c.as_ptr(), MB_OK | MB_ICONERROR);
        }
        default_hook(info);
    }));
    unsafe {
        // Per-monitor DPI awareness (v2) where available, system DPI otherwise.
        #[cfg(windows)]
        {
            let wide: Vec<u16> = "user32.dll".encode_utf16().chain(std::iter::once(0)).collect();
            let m = LoadLibraryExW(wide.as_ptr(), 0, 0);
            if m != 0 {
                let name = b"SetProcessDpiAwarenessContext\0";
                let f = GetProcAddress(m, name.as_ptr());
                if !f.is_null() {
                    let func: extern "system" fn(isize) -> BOOL = std::mem::transmute(f);
                    let _ = (func)(-4); // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2
                }
            }
            let _ = SetProcessDPIAware();
        }
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        // Single instance: a named mutex. If one is already running, exit quietly.
        let mutex_name: Vec<u16> = "Local\\FloatingDockSingleInstance".encode_utf16().chain(std::iter::once(0)).collect();
        let mutex = CreateMutexW(std::ptr::null(), 0, mutex_name.as_ptr());
        if mutex != 0 && GetLastError() == 183 {
            // ERROR_ALREADY_EXISTS
            fatal("Floating Dock", "Floating Dock is already running.\n\nLook for the dock at the bottom of the screen, or the tray icon in the notification area. If it is stuck, end floating-dock.exe in Task Manager and start it again.");
            return;
        }
    }
    let cfg = load_or_create_config();
    let root = register_root_class();
    if root == 0 {
        fatal("Floating Dock could not start", "Could not create the main controller window (RegisterClassExW/CreateWindowExW failed).");
        return;
    }
    let Some(dock) = DockState::new(cfg.clone()) else {
        fatal("Floating Dock could not start", "Could not create the Dock window. Your screen resolution may be too small, or the desktop is not accepting layered windows.");
        return;
    };
    let dock_hwnd = dock.hwnd;
    dock.attach_timers();
    let app = App::new(root, dock, cfg);
    APP.with(|a| *a.borrow_mut() = Some(Box::new(app)));
    APP.with(|a| {
        if let Some(app) = a.borrow_mut().as_mut() {
            app.register_hotkeys();
            let auto = app.cfg.autostart;
            let _ = shellops::set_autostart(auto);
        }
    });
    // Create the other components.
    super::menubar::init();
    super::search::init();
    super::launchpad::init();
    super::settings_ui::init();
    super::tray::init(root);
    // Animate the dock once.
    with_dock(|d| d.render());
    let _ = dock_hwnd;

    // Message loop.
    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    // Cleanup.
    unsafe {
        let _ = UnregisterHotKey(root, HOTKEY_SPOTLIGHT);
        let _ = UnregisterHotKey(root, HOTKEY_LAUNCHPAD);
        CoUninitialize();
    }
}
