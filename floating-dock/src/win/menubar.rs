//! The macOS-style menu bar at the top of the screen.
//!
//! Left: Apple-style menu (About, Settings, Sleep, Restart, Shut Down, Lock,
//! Sign out, Force Quit). Next: the app in front. Right: focus timer, input
//! language, Wi-Fi, volume, battery, clock and Control Centre.

use std::cell::RefCell;

use crate::gfx::{Color, Image};

use super::ffi::*;
use super::glyphs;
use super::paint;
use super::render::{self, Layered};
use super::shellops;
use super::theme::{current_palette, Palette};
use super::util::*;
use crate::config::Config;

pub const CLASS: &str = "FloatingDockMenuBar";
const TIMER: usize = 9;

struct Bar {
    layered: Layered,
    cfg: Config,
    pal: Palette,
    scale: f32,
    height: i32,
    width: i32,
    visible: bool,
    hover: Option<usize>,
    apps: Vec<MenuItem>,
    app_name: String,
    lang: String,
    last_sig: String,
}

#[derive(Clone)]
struct MenuItem {
    x0: i32,
    x1: i32,
    kind: ItemKind,
}

#[derive(Clone, Copy, PartialEq)]
enum ItemKind {
    Apple,
    AppMenu,
    Input,
    Wifi,
    Volume,
    Battery,
    Clock,
    Control,
}

thread_local! {
    static BAR: RefCell<Option<Box<Bar>>> = const { RefCell::new(None) };
}

fn bar_width() -> i32 {
    render::primary_monitor_rect().width().max(1)
}

fn bar_height(scale: f32) -> i32 {
    (26.0 * scale).round() as i32
}

pub fn init() {
    let cfg = crate::config::load();
    let pal = current_palette(&cfg);
    let scale = render::primary_scale();
    let w = bar_width();
    let h = bar_height(scale);
    let Some(layered) = Layered::new(CLASS, w, h, false, wndproc) else {
        return;
    };
    let hwnd = layered.hwnd;
    let bar = Bar {
        layered,
        cfg: cfg.clone(),
        pal,
        scale,
        height: h,
        width: w,
        visible: cfg.show_menubar,
        hover: None,
        apps: Vec::new(),
        app_name: String::new(),
        lang: input_language(),
        last_sig: String::new(),
    };
    BAR.with(|b| *b.borrow_mut() = Some(Box::new(bar)));
    set_visible(cfg.show_menubar);
    unsafe {
        SetTimer(hwnd, TIMER, 500, None);
    }
    refresh_texts();
}

pub fn set_visible(visible: bool) {
    BAR.with(|bar| {
        let mut guard = bar.borrow_mut();
        if let Some(bar) = guard.as_mut() {
            bar.visible = visible;
            if visible {
                bar.layered.resize(bar.width, bar.height);
                bar.layered.set_pos(0, 0);
                bar.layered.show();
            } else {
                bar.layered.hide();
            }
        }
    });
    refresh_texts();
}

/// Recompute size after a DPI / resolution change.
pub fn relayout() {
    BAR.with(|bar| {
        let mut guard = bar.borrow_mut();
        if let Some(bar) = guard.as_mut() {
            bar.scale = render::primary_scale();
            bar.width = bar_width();
            bar.height = bar_height(bar.scale);
            bar.layered.resize(bar.width, bar.height);
            bar.layered.set_pos(0, 0);
            bar.last_sig.clear();
        }
    });
    refresh_texts();
}

pub fn is_visible() -> bool {
    BAR.with(|bar| bar.borrow().as_ref().map(|b| b.visible).unwrap_or(false))
}

pub fn reload(cfg: Config) {
    BAR.with(|bar| {
        let mut guard = bar.borrow_mut();
        if let Some(bar) = guard.as_mut() {
            bar.cfg = cfg.clone();
            bar.pal = current_palette(&cfg);
            bar.visible = cfg.show_menubar;
            bar.last_sig.clear();
            if bar.visible {
                bar.layered.resize(bar.width, bar.height);
                bar.layered.show();
            } else {
                bar.layered.hide();
            }
        }
    });
    refresh_texts();
}

/// Refresh the dynamic text (app in front, language) and repaint.
pub fn refresh_texts() {
    let app_name = foreground_app().0;
    let lang = input_language();
    let st = local_time();
    let clock = format_clock(&st);
    let (has_bat, level, charging) = battery_state();
    let sig = format!("{app_name}|{lang}|{clock}|{has_bat}|{:.2}|{charging}", level);
    BAR.with(|bar| {
        let mut guard = bar.borrow_mut();
        if let Some(bar) = guard.as_mut() {
            bar.app_name = app_name;
            bar.lang = lang;
            if bar.visible && (bar.last_sig != sig || bar.apps.is_empty()) {
                bar.last_sig = sig;
                render_once(bar);
            }
        }
    });
}

/// Language indicator from the foreground thread's keyboard layout.
fn input_language() -> String {
    let fg = unsafe { GetForegroundWindow() };
    let tid = unsafe { GetWindowThreadProcessId(fg, std::ptr::null_mut()) };
    let hkl = unsafe { GetKeyboardLayout(tid) };
    let lang = (hkl as u32) & 0xFFFF;
    match lang & 0x3FF {
        0x09 => "ENG".into(),
        0x0C => "FRA".into(),
        0x07 => "DEU".into(),
        0x0A => "ESP".into(),
        0x22 => "UKR".into(),
        0x19 => "RUS".into(),
        0x11 => "JPN".into(),
        0x12 => "KOR".into(),
        0x04 => "CHS".into(),
        0x01 => "ARA".into(),
        0x45 => "BNG".into(),
        0x2A => "VIE".into(),
        0x1F => "TUR".into(),
        0x29 => "FAS".into(),
        _ => "ENG".into(),
    }
}

/// Name and process path of the foreground window's app.
pub fn foreground_app() -> (String, String) {
    let fg = unsafe { GetForegroundWindow() };
    if fg == 0 {
        return ("Finder".into(), String::new());
    }
    let mut pid: DWORD = 0;
    unsafe { GetWindowThreadProcessId(fg, &mut pid) };
    if pid == 0 {
        return ("Finder".into(), String::new());
    }
    let path = pid_path(pid);
    if path.is_empty() {
        return ("Finder".into(), String::new());
    }
    let name = display_name(&path);
    if name.eq_ignore_ascii_case("explorer") {
        let mut buf = [0u16; 260];
        let n = unsafe { GetWindowTextW(fg, buf.as_mut_ptr(), 260) };
        if n > 0 {
            let title = String::from_utf16_lossy(&buf[..n as usize]);
            let t = title.trim();
            if !t.is_empty() {
                return (t.to_string(), path);
            }
        }
        return ("File Explorer".into(), path);
    }
    (name, path)
}

fn battery_state() -> (bool, f32, bool) {
    let mut st = SYSTEM_POWER_STATUS::default();
    let ok = unsafe { GetSystemPowerStatus(&mut st) };
    if ok == 0 {
        return (false, 0.0, false);
    }
    let has = st.BatteryFlag != 128 && st.BatteryFlag != 255;
    let level = if st.BatteryLifePercent <= 100 { st.BatteryLifePercent as f32 / 100.0 } else { 1.0 };
    let charging = (st.BatteryFlag & 8) != 0 || st.ACLineStatus == 1;
    (has, level, charging)
}

fn layout_items(bar: &Bar) -> Vec<MenuItem> {
    let s = bar.scale;
    let px = (13.0 * s).round() as i32;
    let pad = (14.0 * s) as i32;
    let mut items = Vec::new();
    let mut x = pad;
    let apple_w = (32.0 * s) as i32;
    items.push(MenuItem { x0: 0, x1: x + apple_w, kind: ItemKind::Apple });
    x += apple_w + (2.0 * s) as i32;
    let name = if bar.app_name.is_empty() { "Floating Dock" } else { bar.app_name.as_str() };
    let name_w = paint::text_width(name, px, true).min((240.0 * s) as i32);
    let app_w = name_w + pad * 2;
    items.push(MenuItem { x0: x, x1: x + app_w, kind: ItemKind::AppMenu });

    let mut right: Vec<MenuItem> = Vec::new();
    let mut rx = bar.width - pad;
    let cw = (34.0 * s) as i32;
    rx -= cw;
    right.push(MenuItem { x0: rx, x1: rx + cw, kind: ItemKind::Control });
    rx -= (4.0 * s) as i32;
    let clock_text = format_clock(&local_time());
    let clock_w = paint::text_width(&clock_text, px, false) + pad * 2;
    rx -= clock_w;
    right.push(MenuItem { x0: rx, x1: rx + clock_w, kind: ItemKind::Clock });
    if bar.cfg.show_battery && battery_state().0 {
        let bw = (36.0 * s) as i32;
        rx -= bw;
        right.push(MenuItem { x0: rx, x1: rx + bw, kind: ItemKind::Battery });
    }
    let vw = (34.0 * s) as i32;
    rx -= vw;
    right.push(MenuItem { x0: rx, x1: rx + vw, kind: ItemKind::Volume });
    let ww = (34.0 * s) as i32;
    rx -= ww;
    right.push(MenuItem { x0: rx, x1: rx + ww, kind: ItemKind::Wifi });
    let lang_w = paint::text_width(&bar.lang, px, false) + (10.0 * s) as i32;
    rx -= lang_w;
    right.push(MenuItem { x0: rx, x1: rx + lang_w, kind: ItemKind::Input });
    right.reverse();
    items.extend(right);
    items
}

fn render_once(bar: &mut Bar) {
    // Snapshot what is drawn so the 500 ms timer can skip identical frames.
    let st = local_time();
    let clock = format_clock(&st);
    let (has_bat, level, charging) = battery_state();
    bar.last_sig = format!("{}|{}|{}|{}|{:.2}|{}", bar.app_name, bar.lang, clock, has_bat, level, charging);
    let s = bar.scale;
    let pal = bar.pal;
    let h = bar.height;
    let w = bar.layered.img.w;
    let px = (13.0 * s).round() as i32;
    let items = layout_items(bar);
    bar.apps = items.clone();
    let mut img = std::mem::replace(&mut bar.layered.img, Image::new(1, 1));
    img.px.fill(0);
    let top = if pal.is_dark() { Color::rgba(30, 30, 34, 172) } else { Color::rgba(250, 250, 252, 168) };
    let bottom = if pal.is_dark() { Color::rgba(24, 24, 28, 192) } else { Color::rgba(238, 240, 244, 188) };
    img.fill_round_rect_grad(0.0, 0.0, w as f32, h as f32 + 4.0, 0.0, top, bottom);
    img.fill_rect(0, h - 1, w, 1, pal.separator);
    let text = pal.text;
    let cy = (h as f32) * 0.5;
    for (idx, it) in items.iter().enumerate() {
        if bar.hover == Some(idx) {
            img.fill_round_rect(it.x0 as f32 + 2.0, 2.0 * s, (it.x1 - it.x0) as f32 - 4.0, h as f32 - 4.0 * s, 5.0 * s, pal.hover);
        }
        let cx = (it.x0 + it.x1) as f32 * 0.5;
        match it.kind {
            ItemKind::Apple => {
                let r = 6.5 * s;
                let ax = it.x0 as f32 + (19.0 * s);
                img.fill_circle(ax, cy + 0.5 * s, r, text);
                img.fill_round_rect(ax - 1.0 * s, cy - r - 3.4 * s, 2.4 * s, 3.6 * s, 1.2 * s, text);
                let back = if pal.is_dark() { Color::rgba(30, 30, 34, 255) } else { Color::rgba(248, 248, 250, 255) };
                img.fill_circle(ax + r * 0.85, cy + 0.2 * s, r * 0.42, back);
            }
            ItemKind::AppMenu => {
                let name = if bar.app_name.is_empty() { "Floating Dock" } else { bar.app_name.as_str() };
                let maxw = (it.x1 - it.x0) - (20.0 * s) as i32;
                let (_, th) = paint::measure(name, px, true);
                paint::draw_ellipsis(&mut img, name, it.x0 + (10.0 * s) as i32, ((h as f32 - th as f32) * 0.5).round() as i32, px, true, text, maxw);
            }
            ItemKind::Input => {
                let (_, th) = paint::measure(&bar.lang, px, false);
                paint::draw_center(&mut img, &bar.lang, it.x0 + (it.x1 - it.x0) / 2, ((h as f32 - th as f32) * 0.5).round() as i32, px, false, text);
            }
            ItemKind::Wifi => glyphs::wifi(&mut img, cx, cy, 15.0 * s, text),
            ItemKind::Volume => glyphs::volume(&mut img, cx, cy, 15.0 * s, text),
            ItemKind::Battery => {
                let (_has, level, charging) = battery_state();
                glyphs::battery(&mut img, cx, cy, 24.0 * s, 15.0 * s, level, text, charging);
            }
            ItemKind::Clock => {
                let text_s = format_clock(&local_time());
                let (_, th) = paint::measure(&text_s, px, false);
                paint::draw_center(&mut img, &text_s, it.x0 + (it.x1 - it.x0) / 2, ((h as f32 - th as f32) * 0.5).round() as i32, px, false, text);
            }
            ItemKind::Control => glyphs::control_center(&mut img, cx, cy, 15.0 * s, text),
        }
    }
    bar.layered.img = img;
    bar.layered.set_pos(0, 0);
    bar.layered.present();
}

fn item_at(bar: &Bar, x: i32) -> Option<usize> {
    bar.apps.iter().position(|m| x >= m.x0 && x < m.x1)
}

fn popup_menu(hwnd: HWND, items: &[(&str, usize, bool)], x: i32, y: i32, align_right: bool) -> i32 {
    unsafe {
        let menu = CreatePopupMenu();
        if menu == 0 {
            return 0;
        }
        for (text, id, separator) in items {
            if *separator {
                AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            } else {
                let w = to_wide(text);
                AppendMenuW(menu, MF_STRING, *id, w.as_ptr());
            }
        }
        let flags = TPM_RETURNCMD | TPM_RIGHTBUTTON | if align_right { TPM_RIGHTALIGN } else { TPM_LEFTALIGN };
        let cmd = TrackPopupMenuEx(menu, flags, x, y, hwnd, std::ptr::null());
        DestroyMenu(menu);
        cmd
    }
}

fn confirm_then(title: &str, question: &str, action: impl FnOnce()) {
    let q = to_wide(question);
    let t = to_wide(title);
    let r = unsafe { MessageBoxW(0, q.as_ptr(), t.as_ptr(), MB_YESNO | MB_ICONWARNING) };
    if r == IDYES {
        action();
    }
}

fn apple_menu(hwnd: HWND, x: i32, y: i32) {
    let cmd = popup_menu(
        hwnd,
        &[
            ("About This PC", 1, false),
            ("", 0, true),
            ("System Settings...", 2, false),
            ("Floating Dock Settings...", 3, false),
            ("Open Settings folder", 4, false),
            ("", 0, true),
            ("Show Desktop", 5, false),
            ("Lock Screen", 6, false),
            ("", 0, true),
            ("Sleep", 7, false),
            ("Restart...", 8, false),
            ("Shut Down...", 9, false),
            ("", 0, true),
            ("Force Quit Applications...", 10, false),
            ("", 0, true),
            ("Sign Out...", 11, false),
        ],
        x,
        y,
        false,
    );
    match cmd {
        1 => shellops::about_this_pc(),
        2 => {
            shellops::open_settings_page("home");
        }
        3 => unsafe {
            PostMessageW(super::app::root_hwnd(), WM_FD_SETTINGS, 0, 0);
        },
        4 => {
            let path = crate::config::config_path();
            let dir = match path.rfind('\\') {
                Some(i) => path[..i].to_string(),
                None => path,
            };
            shellops::open(&dir);
        }
        5 => shellops::press_win_d(),
        6 => {
            shellops::lock_workstation();
        }
        7 => confirm_then("Sleep", "Put this PC to sleep?", || {
            shellops::sleep_pc();
        }),
        8 => confirm_then("Restart", "Restart this PC now?", || {
            shellops::enable_shutdown_privilege();
            shellops::restart_pc();
        }),
        9 => confirm_then("Shut Down", "Shut down this PC now?", || {
            shellops::enable_shutdown_privilege();
            shellops::shutdown_pc();
        }),
        10 => shellops::press_alt_tab(),
        11 => confirm_then("Sign Out", "Sign out of Windows now? Save your work first.", || {
            shellops::enable_shutdown_privilege();
            shellops::sign_out();
        }),
        _ => {}
    }
}

fn app_menu(hwnd: HWND, app_name: &str, x: i32, y: i32) {
    let about = format!("About {app_name}");
    let cmd = popup_menu(
        hwnd,
        &[
            (&about, 1, false),
            ("", 0, true),
            ("Open file location", 2, false),
            ("", 0, true),
            ("Floating Dock Settings...", 3, false),
            ("Spotlight", 4, false),
            ("Launchpad", 5, false),
            ("", 0, true),
            ("Close window", 6, false),
            ("Minimize window", 7, false),
        ],
        x,
        y,
        false,
    );
    match cmd {
        1 => shellops::about_this_pc(),
        2 => {
            let (_, p) = foreground_app();
            if !p.is_empty() {
                shellops::reveal(&p);
            }
        }
        3 => unsafe {
            PostMessageW(super::app::root_hwnd(), WM_FD_SETTINGS, 0, 0);
        },
        4 => unsafe {
            PostMessageW(super::app::root_hwnd(), WM_FD_SPOTLIGHT, 0, 0);
        },
        5 => unsafe {
            PostMessageW(super::app::root_hwnd(), WM_FD_LAUNCHPAD, 0, 0);
        },
        6 => send_key(0x1B),
        7 => {
            let fg = unsafe { GetForegroundWindow() };
            if fg != 0 {
                unsafe {
                    ShowWindow(fg, SW_MINIMIZE);
                }
            }
        }
        _ => {}
    }
}

fn control_center_menu(hwnd: HWND, x: i32, y: i32) {
    let cmd = popup_menu(
        hwnd,
        &[
            ("Floating Dock Settings...", 1, false),
            ("Windows Settings", 2, false),
            ("Windows Sound settings", 3, false),
            ("Windows Display settings", 4, false),
            ("Windows Network settings", 5, false),
            ("Windows Bluetooth settings", 6, false),
            ("", 0, true),
            ("Lock Screen", 7, false),
            ("Show Desktop", 8, false),
        ],
        x,
        y,
        true,
    );
    match cmd {
        1 => unsafe {
            PostMessageW(super::app::root_hwnd(), WM_FD_SETTINGS, 0, 0);
        },
        2 => {
            shellops::open_settings_page("home");
        }
        3 => {
            shellops::open_settings_page("sound");
        }
        4 => {
            shellops::open_settings_page("display");
        }
        5 => {
            shellops::open_settings_page("network");
        }
        6 => {
            shellops::open_settings_page("bluetooth");
        }
        7 => {
            shellops::lock_workstation();
        }
        8 => shellops::press_win_d(),
        _ => {}
    }
}

fn clock_menu(hwnd: HWND, x: i32, y: i32) {
    let cmd = popup_menu(
        hwnd,
        &[("Open Date & Time settings...", 1, false), ("Open Calendar", 2, false)],
        x,
        y,
        true,
    );
    match cmd {
        1 => {
            shellops::open_settings_page("dateandtime");
        }
        2 => {
            shellops::open("outlookcal:");
        }
        _ => {}
    }
}

fn wifi_menu(hwnd: HWND, x: i32, y: i32) {
    let cmd = popup_menu(
        hwnd,
        &[("Wi-Fi settings...", 1, false), ("Network & Internet settings", 2, false), ("", 0, true), ("Open Control Panel network applet", 3, false)],
        x,
        y,
        true,
    );
    match cmd {
        1 => {
            shellops::open_settings_page("network-wifi");
        }
        2 => {
            shellops::open_settings_page("network");
        }
        3 => {
            shellops::open("ncpa.cpl");
        }
        _ => {}
    }
}

fn volume_menu(hwnd: HWND, x: i32, y: i32) {
    let cmd = popup_menu(
        hwnd,
        &[("Volume mixer", 1, false), ("Sound settings...", 2, false), ("", 0, true), ("Mute / unmute microphone", 3, false)],
        x,
        y,
        true,
    );
    match cmd {
        1 => {
            shellops::open("sndvol.exe");
        }
        2 => {
            shellops::open_settings_page("sound");
        }
        3 => {
            shellops::open("mmsys.cpl");
        }
        _ => {}
    }
}

fn battery_menu(hwnd: HWND, x: i32, y: i32) {
    let (has, level, charging) = battery_state();
    let text = if !has {
        "No battery detected (desktop PC)".to_string()
    } else {
        format!(
            "Battery: {}%{}",
            (level * 100.0).round() as i32,
            if charging { " — charging" } else { " — on battery" }
        )
    };
    let cmd = popup_menu(hwnd, &[(&text, 99, false), ("", 0, true), ("Battery settings...", 1, false)], x, y, true);
    if cmd == 1 {
        shellops::open_settings_page("batterysaver");
    }
}

fn input_menu(hwnd: HWND, x: i32, y: i32) {
    let cmd = popup_menu(
        hwnd,
        &[("Language & keyboard settings...", 1, false), ("Show touch keyboard", 2, false)],
        x,
        y,
        true,
    );
    match cmd {
        1 => {
            shellops::open_settings_page("regionlanguage");
        }
        2 => {
            shellops::open("C:\\Windows\\System32\\osk.exe");
        }
        _ => {}
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: UINT, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            if w == TIMER {
                refresh_texts();
            }
            0
        }
        WM_MOUSEMOVE => {
            // Without TrackMouseEvent Windows never sends WM_MOUSELEAVE, which
            // would leave the hover highlight stuck after the pointer leaves.
            let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as DWORD, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
            let x = (l & 0xFFFF) as i16 as i32;
            BAR.with(|bar| {
                let mut guard = bar.borrow_mut();
                if let Some(bar) = guard.as_mut() {
                    let idx = item_at(bar, x);
                    if idx != bar.hover {
                        bar.hover = idx;
                        render_once(bar);
                    }
                }
            });
            0
        }
        WM_MOUSELEAVE => {
            BAR.with(|bar| {
                let mut guard = bar.borrow_mut();
                if let Some(bar) = guard.as_mut() {
                    if bar.hover.is_some() {
                        bar.hover = None;
                        render_once(bar);
                    }
                }
            });
            0
        }
        WM_LBUTTONUP => {
            let x = (l & 0xFFFF) as i16 as i32;
            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            let info = BAR.with(|bar| {
                let guard = bar.borrow();
                let bar = guard.as_ref()?;
                let idx = item_at(bar, x)?;
                Some((bar.apps[idx].kind, bar.layered.hwnd, bar.app_name.clone()))
            });
            if let Some((kind, hwnd_bar, app_name)) = info {
                match kind {
                    ItemKind::Apple => apple_menu(hwnd_bar, pt.x, pt.y),
                    ItemKind::AppMenu => app_menu(hwnd_bar, if app_name.is_empty() { "Floating Dock" } else { &app_name }, pt.x, pt.y),
                    ItemKind::Control => control_center_menu(hwnd_bar, pt.x, pt.y),
                    ItemKind::Clock => clock_menu(hwnd_bar, pt.x, pt.y),
                    ItemKind::Wifi => wifi_menu(hwnd_bar, pt.x, pt.y),
                    ItemKind::Volume => volume_menu(hwnd_bar, pt.x, pt.y),
                    ItemKind::Battery => battery_menu(hwnd_bar, pt.x, pt.y),
                    ItemKind::Input => input_menu(hwnd_bar, pt.x, pt.y),
                }
            }
            0
        }
        WM_RBUTTONUP => {
            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            let hwnd_bar = BAR.with(|bar| bar.borrow().as_ref().map(|b| b.layered.hwnd).unwrap_or(0));
            if hwnd_bar != 0 {
                control_center_menu(hwnd_bar, pt.x, pt.y);
            }
            0
        }
        WM_MOUSEWHEEL => 0,
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}
