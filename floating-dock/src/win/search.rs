//! Spotlight — a macOS-style search window (Win+S).
//!
//! Type to search Start-menu apps, folders, files by name, the built-in
//! calculator, Windows settings and the web. ↑/↓ select, Enter opens, Esc closes.

use std::cell::RefCell;

use crate::gfx::{Color, Image};

use super::ffi::*;
use super::glyphs;
use super::icon::IconCache;
use super::paint;
use super::render::{self, Layered};
use super::shellops;
use super::theme::{current_palette, Palette};
use super::util::*;

pub const CLASS: &str = "FloatingDockSpotlight";
const WM_COMMIT: UINT = WM_APP + 40;

#[derive(Clone)]
struct Result {
    title: String,
    subtitle: String,
    icon_path: String,
    action: Action,
}

#[derive(Clone)]
enum Action {
    OpenPath(String),
    OpenUrl(String),
    SettingsPage(String),
    Calc(String),
}

struct Spotlight {
    layered: Layered,
    pal: Palette,
    scale: f32,
    width: i32,
    height: i32,
    query: String,
    results: Vec<Result>,
    selected: usize,
    icons: IconCache,
    apps: Vec<shellops::StartApp>,
    apps_loaded: bool,
    visible: bool,
}

thread_local! {
    static SPOT: RefCell<Option<Box<Spotlight>>> = const { RefCell::new(None) };
}

const MAX_RESULTS: usize = 8;

fn width_for(scale: f32) -> i32 {
    let screen = render::primary_monitor_rect();
    ((680.0 * scale) as i32).min((screen.width() as f32 * 0.86) as i32).max(360)
}

fn row_h(scale: f32) -> i32 {
    (48.0 * scale).round() as i32
}

fn field_h(scale: f32) -> i32 {
    (54.0 * scale).round() as i32
}

fn height_for(scale: f32, rows: usize) -> i32 {
    field_h(scale) + 12 + rows as i32 * row_h(scale) + 14
}

pub fn init() {
    let cfg = crate::config::load();
    let pal = current_palette(&cfg);
    let scale = render::primary_scale();
    let w = width_for(scale);
    let h = height_for(scale, 0);
    let Some(layered) = render::create_focus_layered(CLASS, "Spotlight", w, h, wndproc) else {
        return;
    };
    let spot = Spotlight {
        layered,
        pal,
        scale,
        width: w,
        height: h,
        query: String::new(),
        results: Vec::new(),
        selected: 0,
        icons: IconCache::new(),
        apps: Vec::new(),
        apps_loaded: false,
        visible: false,
    };
    SPOT.with(|s| *s.borrow_mut() = Some(Box::new(spot)));
}

pub fn toggle() {
    let visible = SPOT.with(|s| s.borrow().as_ref().map(|s| s.visible).unwrap_or(false));
    if visible {
        hide();
    } else {
        show();
    }
}

pub fn show() {
    SPOT.with(|s| {
        let mut guard = s.borrow_mut();
        let Some(s) = guard.as_mut() else { return };
        if !s.visible {
            // Reload Start Menu apps on first open.
            if !s.apps_loaded {
                s.apps = shellops::start_menu_apps();
                s.apps_loaded = true;
            }
            s.query.clear();
            s.selected = 0;
            s.results = default_results(s);
            s.visible = true;
            let w = width_for(s.scale);
            let h = height_for(s.scale, s.results.len());
            s.width = w;
            s.height = h;
            s.layered.resize(w, h);
            let area = render::primary_monitor_rect();
            let x = area.left + (area.width() - w) / 2;
            let y = area.top + (area.height() as f32 * 0.24) as i32;
            s.layered.set_pos(x, y);
            render(s);
            s.layered.show_focus();
            s.layered.bring_to_top();
            force_foreground(s.layered.hwnd);
        }
    });
}

pub fn hide() {
    SPOT.with(|s| {
        let mut guard = s.borrow_mut();
        if let Some(s) = guard.as_mut() {
            s.visible = false;
            s.layered.hide();
        }
    });
}

fn default_results(s: &Spotlight) -> Vec<Result> {
    let mut out = Vec::new();
    for app in s.apps.iter().take(MAX_RESULTS) {
        out.push(Result { title: app.name.clone(), subtitle: format!("Application · {}", app.category), icon_path: app.path.clone(), action: Action::OpenPath(app.path.clone()) });
    }
    if out.is_empty() {
        out.push(Result { title: "Settings".into(), subtitle: "Application".into(), icon_path: "settings".into(), action: Action::SettingsPage("home".into()) });
    }
    out
}

fn rebuild_results(s: &mut Spotlight) {
    let q = s.query.trim().to_string();
    if q.is_empty() {
        s.results = default_results(s);
        s.selected = 0;
        return;
    }
    let lower = q.to_lowercase();
    let mut scored: Vec<(i32, Result)> = Vec::new();

    // 1. Calculator: pure arithmetic expression.
    if let Some(value) = eval_expression(&q) {
        scored.push((1000, Result { title: format!("{} = {}", q, format_number(value)), subtitle: "Calculator".into(), icon_path: "__calc__".into(), action: Action::Calc(format_number(value)) }));
    }

    // 2. Start-menu apps (prefix matches rank higher).
    for app in &s.apps {
        let name = app.name.to_lowercase();
        if let Some(pos) = name.find(&lower) {
            let score = if pos == 0 { 500 } else { 300 - pos as i32 };
            scored.push((score, Result { title: app.name.clone(), subtitle: format!("Application · {}", app.category), icon_path: app.path.clone(), action: Action::OpenPath(app.path.clone()) }));
        }
        if scored.len() > 60 {
            break;
        }
    }

    // 3. Windows settings pages.
    for (name, page, keywords) in SETTINGS_PAGES {
        let hay = format!("{} {}", name.to_lowercase(), keywords);
        if hay.contains(&lower) {
            scored.push((350, Result { title: name.to_string(), subtitle: "System Settings".into(), icon_path: "settings".into(), action: Action::SettingsPage(page.to_string()) }));
        }
    }

    // 4. Files in common folders.
    for (label, dir) in shellops::user_folders() {
        for (name, _is_dir) in shellops::list_folder(&dir).into_iter().take(200) {
            let lname = name.to_lowercase();
            if lname.contains(&lower) {
                let full = join(&dir, &name);
                let score = if lname.starts_with(&lower) { 280 } else { 180 };
                scored.push((score, Result { title: name.clone(), subtitle: format!("{} — {}", label, dir), icon_path: full.clone(), action: Action::OpenPath(full) }));
            }
        }
    }

    // 5. Drives.
    for drive in shellops::drives() {
        if drive.to_lowercase().contains(&lower) || "drive disk storage".contains(&lower) {
            scored.push((120, Result { title: format!("Drive {}", drive), subtitle: "This PC".into(), icon_path: drive.clone(), action: Action::OpenPath(drive.clone()) }));
        }
    }

    // 6. Web search fallback.
    scored.push((10, Result { title: format!("Search the web for \u{201c}{}\u{201d}", q), subtitle: "Open in your default browser".into(), icon_path: "__web__".into(), action: Action::OpenUrl(format!("https://www.bing.com/search?q={}", url_encode(&q))) }));

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.title.to_lowercase().cmp(&b.1.title.to_lowercase())));
    // de-duplicate by title
    let mut out: Vec<Result> = Vec::new();
    for (_, r) in scored {
        if !out.iter().any(|o| o.title.eq_ignore_ascii_case(&r.title) && o.subtitle == r.subtitle) {
            out.push(r);
        }
        if out.len() >= MAX_RESULTS {
            break;
        }
    }
    s.results = out;
    s.selected = 0;
}

const SETTINGS_PAGES: &[(&str, &str, &str)] = &[
    ("Display settings", "display", "screen monitor resolution brightness"),
    ("Sound settings", "sound", "audio volume speakers microphone"),
    ("Notifications & actions", "notifications", "alerts toast"),
    ("Power & sleep", "powersleep", "battery energy"),
    ("Battery settings", "batterysaver", "power"),
    ("Storage", "storagesense", "disk space drive"),
    ("Tablet mode", "tabletmode", "touch"),
    ("Multitasking", "multitasking", "snap windows"),
    ("Default apps", "appsfeatures", "default browser"),
    ("Apps & features", "appsfeatures", "uninstall programs"),
    ("About your PC", "about", "system information specs"),
    ("Windows Update", "windowsupdate", "update patch"),
    ("Wi-Fi settings", "network-wifi", "wireless internet"),
    ("Network & Internet", "network", "ethernet vpn proxy"),
    ("Bluetooth & devices", "bluetooth", "pair"),
    ("Mouse settings", "mousetouchpad", "cursor pointer"),
    ("Typing", "typing", "keyboard"),
    ("Language & region", "regionlanguage", "language keyboard"),
    ("Date & time", "dateandtime", "clock timezone"),
    ("Privacy", "privacy", "permissions camera location"),
    ("Personalisation", "personalization", "theme wallpaper colours colors"),
    ("Taskbar settings", "taskbar", "taskbar"),
    ("Windows Security", "windowsdefender", "antivirus firewall"),
    ("Recovery", "recovery", "reset"),
    ("Activation", "activation", "license product key"),
];

fn render(s: &mut Spotlight) {
    let scale = s.scale;
    let pal = s.pal;
    let w = s.width;
    let h = s.height;
    let mut img = std::mem::replace(&mut s.layered.img, Image::new(1, 1));
    if img.w != w || img.h != h {
        img = Image::new(w, h);
    }
    img.px.fill(0);
    render::draw_panel(&mut img, 0.0, 0.0, w as f32, h as f32, 14.0 * scale, &pal, 16.0 * scale);

    // Search field.
    let fh = field_h(scale);
    let px = (17.0 * scale).round() as i32;
    let icon_size = (20.0 * scale) as f32;
    glyphs::search(&mut img, 30.0 * scale, fh as f32 * 0.5, icon_size, pal.text_dim);
    if s.query.is_empty() {
        let (_, th) = paint::measure("Spotlight Search", px, false);
        paint::draw(&mut img, "Spotlight Search", (54.0 * scale) as i32, ((fh as f32 - th as f32) * 0.5).round() as i32, px, false, pal.text_faint);
    } else {
        let (_, th) = paint::measure(&s.query, px, false);
        let maxw = w - (100.0 * scale) as i32;
        paint::draw_ellipsis(&mut img, &s.query, (54.0 * scale) as i32, ((fh as f32 - th as f32) * 0.5).round() as i32, px, false, pal.text, maxw);
        // caret
        let qw = paint::text_width(&s.query, px, false).min(maxw);
        let cx = (54.0 * scale) as i32 + qw + 2;
        img.fill_rect(cx, ((fh as f32 - th as f32) * 0.5 + 2.0) as i32, (2.0 * scale).max(1.0) as i32, th - 4, pal.accent);
    }
    img.fill_rect(0, fh - 1, w, 1, pal.separator);

    // Results.
    let rh = row_h(scale);
    let title_px = (15.0 * scale).round() as i32;
    let sub_px = (12.0 * scale).round() as i32;
    let results = s.results.clone();
    for (i, r) in results.iter().enumerate() {
        let y0 = fh + 6 + i as i32 * rh;
        let selected = i == s.selected;
        if selected {
            img.fill_round_rect(8.0 * scale, y0 as f32 + 2.0, w as f32 - 16.0 * scale, rh as f32 - 4.0, 8.0 * scale, pal.accent);
        }
        let text_col = if selected { Color::rgb(255, 255, 255) } else { pal.text };
        let sub_col = if selected { Color::rgba(255, 255, 255, 200) } else { pal.text_dim };
        // Icon
        let isz = (30.0 * scale) as i32;
        let ix = (18.0 * scale) as i32;
        let iy = y0 + (rh - isz) / 2;
        let icon = result_icon(s, r, isz);
        img.draw_image(&icon, ix, iy, 1.0);
        let tx = ix + isz + (12.0 * scale) as i32;
        let maxw = w - tx - (16.0 * scale) as i32;
        let (_, th) = paint::measure(&r.title, title_px, true);
        let (_, sh) = paint::measure(&r.subtitle, sub_px, false);
        let total = th + sh + 2;
        let ty = y0 + (rh - total) / 2;
        paint::draw_ellipsis(&mut img, &r.title, tx, ty, title_px, true, text_col, maxw);
        paint::draw_ellipsis(&mut img, &r.subtitle, tx, ty + th + 2, sub_px, false, sub_col, maxw);
    }
    // Footer hint.
    let hint = "↑↓ to select · Enter to open · Esc to close";
    let hpx = (11.0 * scale).round() as i32;
    let (_, hh) = paint::measure(hint, hpx, false);
    paint::draw_center(&mut img, hint, w / 2, h - hh - (6.0 * scale) as i32, hpx, false, pal.text_faint);
    s.layered.img = img;
    s.layered.present();
}

fn result_icon(s: &mut Spotlight, r: &Result, size: i32) -> Image {
    match r.icon_path.as_str() {
        "settings" => glyphs::settings_icon(size),
        "__web__" => glyphs::app_tile(size, Color::rgb(90, 170, 255), Color::rgb(30, 110, 230), 0),
        "__calc__" => glyphs::app_tile(size, Color::rgb(120, 120, 128), Color::rgb(70, 70, 78), 4),
        path => {
            if path_exists(path) || path.ends_with(".lnk") || path.ends_with(".url") {
                s.icons.icon_for(path, size)
            } else {
                glyphs::app_tile(size, Color::rgb(140, 150, 170), Color::rgb(90, 100, 120), 1)
            }
        }
    }
}

fn execute(_s: &mut Spotlight, r: &Result) {
    // Copy calculator results to clipboard first.
    if let Action::Calc(text) = &r.action {
        set_clipboard_text(text);
    }
    match &r.action {
        Action::OpenPath(p) => {
            hide();
            shellops::open(p);
        }
        Action::OpenUrl(u) => {
            hide();
            shellops::open_url(u);
        }
        Action::SettingsPage(page) => {
            hide();
            shellops::open_settings_page(page);
        }
        Action::Calc(_) => {
            // Stay open so multiple expressions can be evaluated.
        }
    }
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn set_clipboard_text(text: &str) {
    unsafe {
        if OpenClipboard(0) == 0 {
            return;
        }
        EmptyClipboard();
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = wide.len() * 2;
        let mem = GlobalAlloc(0x0002 /* GMEM_MOVEABLE */, bytes);
        if !mem.is_null() {
            let ptr = GlobalLock(mem) as *mut u16;
            if !ptr.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
                GlobalUnlock(mem);
                SetClipboardData(13 /* CF_UNICODETEXT */, mem as isize);
            }
        }
        CloseClipboard();
    }
}

/// Tiny recursive-descent calculator. Supports + - * / % ^ parentheses,
/// decimals and unary minus. Returns `None` on any parse error.
pub fn eval_expression(input: &str) -> Option<f64> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Require at least one digit and only allow arithmetic characters.
    if !trimmed.chars().any(|c| c.is_ascii_digit()) || !trimmed.chars().all(|c| c.is_ascii_digit() || "+-*/%^()., ".contains(c)) {
        return None;
    }
    let cleaned: String = trimmed.chars().filter(|c| !c.is_whitespace()).map(|c| if c == ',' { '.' } else { c }).collect();
    let mut parser = Parser { bytes: cleaned.as_bytes(), pos: 0 };
    let v = parser.expr()?;
    if parser.pos != parser.bytes.len() {
        return None;
    }
    if v.is_finite() {
        Some(v)
    } else {
        None
    }
}

fn format_number(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 && v.abs() < 1e15 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{:.10}", v);
        let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
        s
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }
    fn expr(&mut self) -> Option<f64> {
        let mut v = self.term()?;
        while let Some(c) = self.peek() {
            match c {
                b'+' => {
                    self.pos += 1;
                    v += self.term()?;
                }
                b'-' => {
                    self.pos += 1;
                    v -= self.term()?;
                }
                _ => break,
            }
        }
        Some(v)
    }
    fn term(&mut self) -> Option<f64> {
        let mut v = self.power()?;
        while let Some(c) = self.peek() {
            match c {
                b'*' => {
                    self.pos += 1;
                    v *= self.power()?;
                }
                b'/' => {
                    self.pos += 1;
                    let d = self.power()?;
                    if d == 0.0 {
                        return None;
                    }
                    v /= d;
                }
                b'%' => {
                    self.pos += 1;
                    let d = self.power()?;
                    if d == 0.0 {
                        return None;
                    }
                    v %= d;
                }
                _ => break,
            }
        }
        Some(v)
    }
    fn power(&mut self) -> Option<f64> {
        let base = self.unary()?;
        if self.peek() == Some(b'^') {
            self.pos += 1;
            let exp = self.power()?;
            Some(base.powf(exp))
        } else {
            Some(base)
        }
    }
    fn unary(&mut self) -> Option<f64> {
        match self.peek() {
            Some(b'-') => {
                self.pos += 1;
                Some(-self.unary()?)
            }
            Some(b'+') => {
                self.pos += 1;
                self.unary()
            }
            _ => self.primary(),
        }
    }
    fn primary(&mut self) -> Option<f64> {
        match self.peek()? {
            b'(' => {
                self.pos += 1;
                let v = self.expr()?;
                if self.peek() != Some(b')') {
                    return None;
                }
                self.pos += 1;
                Some(v)
            }
            b'0'..=b'9' | b'.' => {
                let start = self.pos;
                while let Some(c) = self.peek() {
                    if c.is_ascii_digit() || c == b'.' {
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
                let s = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
                s.parse::<f64>().ok()
            }
            _ => None,
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: UINT, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_CHAR => {
            let ch = w as u32;
            if ch >= 32 {
                if let Some(c) = char::from_u32(ch) {
                    SPOT.with(|s| {
                        let mut guard = s.borrow_mut();
                        if let Some(s) = guard.as_mut() {
                            if s.query.chars().count() < 120 {
                                s.query.push(c);
                                rebuild_results(s);
                                let nh = height_for(s.scale, s.results.len());
                                if nh != s.height {
                                    s.height = nh;
                                    s.layered.resize(s.width, nh);
                                }
                                render(s);
                            }
                        }
                    });
                }
            }
            0
        }
        WM_KEYDOWN => {
            let vk = w as u32;
            match vk {
                0x1B => {
                    // Esc
                    hide();
                }
                0x0D => {
                    // Enter
                    let chosen = SPOT.with(|s| {
                        let mut guard = s.borrow_mut();
                        let s = guard.as_mut()?;
                        let r = s.results.get(s.selected).cloned();
                        if let Some(r) = &r {
                            execute(s, r);
                        }
                        r
                    });
                    let _ = chosen;
                }
                0x26 => {
                    // Up
                    SPOT.with(|s| {
                        let mut guard = s.borrow_mut();
                        if let Some(s) = guard.as_mut() {
                            if s.selected > 0 {
                                s.selected -= 1;
                                render(s);
                            }
                        }
                    });
                }
                0x28 => {
                    // Down
                    SPOT.with(|s| {
                        let mut guard = s.borrow_mut();
                        if let Some(s) = guard.as_mut() {
                            if s.selected + 1 < s.results.len() {
                                s.selected += 1;
                                render(s);
                            }
                        }
                    });
                }
                0x08 => {
                    // Backspace
                    SPOT.with(|s| {
                        let mut guard = s.borrow_mut();
                        if let Some(s) = guard.as_mut() {
                            s.query.pop();
                            rebuild_results(s);
                            let nh = height_for(s.scale, s.results.len());
                            if nh != s.height {
                                s.height = nh;
                                s.layered.resize(s.width, nh);
                            }
                            render(s);
                        }
                    });
                }
                _ => {}
            }
            0
        }
        WM_LBUTTONUP => {
            let y = ((l >> 16) & 0xFFFF) as i16 as i32;
            SPOT.with(|s| {
                let mut guard = s.borrow_mut();
                let Some(s) = guard.as_mut() else { return };
                let fh = field_h(s.scale);
                if y > fh + 4 {
                    let rh = row_h(s.scale);
                    let idx = ((y - fh - 6) / rh) as usize;
                    if idx < s.results.len() {
                        s.selected = idx;
                        let r = s.results[idx].clone();
                        execute(s, &r);
                    }
                }
            });
            0
        }
        WM_ACTIVATE => {
            if (w & 0xFFFF) as u32 == WA_INACTIVE {
                hide();
            }
            0
        }
        WM_CLOSE => {
            hide();
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}
