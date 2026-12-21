//! The Dock window: magnification, click/launch/minimize, context menu.

use std::time::Duration;

use crate::config::Config;
use crate::gfx::Image;
use crate::layout;
use super::paint;
use super::render::{self, Layered};
use super::theme::{Palette, current_palette};

use super::ffi::*;
use super::icon::{ IconCache};
use super::shellops;
use super::util::*;

pub const CLASS: &str = "FloatingDockDock";

const TIMER_ANIM: usize = 1;
const TIMER_POLL: usize = 2;
const TIMER_MENU: usize = 3;

/// A pinned shell item (app, file, folder, URL, system action...).
#[derive(Clone, Debug)]
pub struct Pin {
    pub path: String,
    pub label: String,
    /// Special system entries: "recycle", "launchpad", "spotlight", "settings", "folder:<path>".
    pub kind: PinKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PinKind {
    App,
    Recycle,
    Launchpad,
    Spotlight,
    Settings,
    SettingsPage(String),
    Url,
    ShellCommand(String),
    Trash,
}

pub struct DockState {
    pub hwnd: HWND,
    pub layered: Layered,
    pub cfg: Config,
    pub pal: Palette,
    pub pins: Vec<Pin>,
    pub icons: IconCache,
    pub scale: f32,
    pub cursor: Option<f32>,
    pub target: Vec<f32>,
    pub current: Vec<f32>,
    pub centers: Vec<f32>,
    pub sizes: Vec<i32>,
    pub hover: Option<usize>,
    pub running: Vec<bool>,
    pub last_running_poll: u64,
    pub animating: bool,
    pub dock_px_h: i32,
    pub dock_w: i32,
    pub slide: f32, // 0 = hidden below screen, 1 = shown
    pub last_activity: u64,
    /// Drag state: (pin index, last window x, dragged far enough to reorder)
    pub drag: Option<(usize, i32, bool)>,
    /// Where a dragged icon would be inserted (None = no drop target).
    pub drop_index: Option<usize>,
    /// Icon currently bouncing after a launch: (index, start ms).
    pub bounce: Option<(usize, u64)>,
}

/// Default pins as config strings (used by the Settings pins editor).
pub fn default_pin_strings() -> Vec<String> {
    let mut v: Vec<String> = pinned_defaults().iter().map(|p| p.path.clone()).collect();
    v.push("recycle".to_string());
    v
}

fn pinned_defaults() -> Vec<Pin> {
    let mut v = Vec::new();
    v.push(Pin { path: "launchpad".into(), label: "Launchpad".into(), kind: PinKind::Launchpad });
    v.push(Pin { path: "spotlight".into(), label: "Spotlight".into(), kind: PinKind::Spotlight });
    v.push(Pin { path: "settings".into(), label: "Settings".into(), kind: PinKind::Settings });
    v
}

pub fn load_pins(cfg: &Config) -> Vec<Pin> {
    let mut pins = match &cfg.pins {
        Some(list) if !list.is_empty() => list
            .iter()
            .filter_map(|entry| pin_from_entry(entry))
            .collect(),
        _ => pinned_defaults(),
    };
    if pins.is_empty() {
        pins = pinned_defaults();
    }
    // Always end with the recycle bin.
    if !pins.iter().any(|p| p.kind == PinKind::Recycle) {
        pins.push(Pin { path: "recycle".into(), label: "Recycle Bin".into(), kind: PinKind::Recycle });
    }
    pins
}

fn pin_from_entry(entry: &str) -> Option<Pin> {
    let e = entry.trim();
    if e.is_empty() {
        return None;
    }
    match e.to_ascii_lowercase().as_str() {
        "launchpad" => return Some(Pin { path: e.into(), label: "Launchpad".into(), kind: PinKind::Launchpad }),
        "spotlight" => return Some(Pin { path: e.into(), label: "Spotlight".into(), kind: PinKind::Spotlight }),
        "settings" => return Some(Pin { path: e.into(), label: "Settings".into(), kind: PinKind::Settings }),
        "recycle" | "recycle bin" => return Some(Pin { path: e.into(), label: "Recycle Bin".into(), kind: PinKind::Recycle }),
        _ => {}
    }
    if let Some(page) = e.strip_prefix("settings:") {
        return Some(Pin { path: e.into(), label: page_label(page), kind: PinKind::SettingsPage(page.to_string()) });
    }
    if e.starts_with("http://") || e.starts_with("https://") {
        let label = e.trim_start_matches("https://").trim_start_matches("http://").split('/').next().unwrap_or(e).to_string();
        return Some(Pin { path: e.into(), label: label, kind: PinKind::Url });
    }
    if let Some(cmd) = e.strip_prefix("cmd:") {
        let label = cmd.split_whitespace().next().unwrap_or(cmd).to_string();
        return Some(Pin { path: e.into(), label, kind: PinKind::ShellCommand(cmd.to_string()) });
    }
    let expanded = expand_env(e);
    if path_exists(&expanded) {
        let label = display_name(&expanded);
        return Some(Pin { path: expanded, label, kind: PinKind::App });
    }
    // Bare command like "explorer.exe" or "notepad".
    Some(Pin { path: e.into(), label: display_name(e), kind: PinKind::ShellCommand(e.into()) })
}

/// Lower-cased executable names (e.g. `chrome.exe`) of every running process.
fn running_process_names() -> Vec<String> {
    let mut out = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(0x0000_0002, 0);
        if snap == 0 || snap == -1 {
            return out;
        }
        let mut pe = PROCESSENTRY32W::default();
        pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut pe) != 0 {
            loop {
                let exe = from_wide(&pe.szExeFile).to_ascii_lowercase();
                if !exe.is_empty() {
                    out.push(exe);
                }
                if Process32NextW(snap, &mut pe) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    out
}

/// Does a pinned entry correspond to one of the running processes?
fn pin_process_matches(path: &str, procs: &[String]) -> bool {
    let mut target = path.to_string();
    if target.to_ascii_lowercase().ends_with(".lnk") {
        if let Some(resolved) = shellops::resolve_shortcut(&target) {
            target = resolved;
        }
    }
    let name = target.replace('/', "\\").rsplit('\\').next().unwrap_or("").to_ascii_lowercase();
    if name.is_empty() {
        return false;
    }
    if procs.iter().any(|p| *p == name) {
        return true;
    }
    // UWP / launcher stubs: also consider the stem (e.g. "code" -> "code.exe").
    let stem = name.trim_end_matches(".exe");
    if stem.len() >= 3 && procs.iter().any(|p| p.trim_end_matches(".exe") == stem) {
        return true;
    }
    false
}

/// Find the PID of a running process whose executable is `path` (or, failing
/// that, any process with the same image name). Used for click-to-minimise.
fn process_id_for_path(path: &str) -> Option<u32> {
    let lower = path.replace('/', "\\").to_ascii_lowercase();
    let resolved = if lower.ends_with(".lnk") {
        shellops::resolve_shortcut(path).unwrap_or(path.to_string()).to_ascii_lowercase()
    } else {
        lower.clone()
    };
    let want_name = resolved.rsplit('\\').next().unwrap_or(&resolved).to_string();
    // Only trust a name match against the conventional process name for the
    // executable (foo.exe); otherwise we might minimise an unrelated process.
    let mut candidates: Vec<(u32, String)> = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(0x0000_0002, 0);
        if snap == 0 || snap == -1 {
            return None;
        }
        let mut pe = PROCESSENTRY32W::default();
        pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut pe) != 0 {
            loop {
                let exe = from_wide(&pe.szExeFile).to_ascii_lowercase();
                if !exe.is_empty() {
                    candidates.push((pe.th32ProcessID, exe));
                }
                if Process32NextW(snap, &mut pe) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    if want_name.is_empty() {
        return None;
    }
    if let Some((pid, _)) = candidates.iter().find(|(_, exe)| *exe == want_name) {
        return Some(*pid);
    }
    // Fallback: match by process image stem for shortcuts whose target name
    // differs from the launcher executable is not attempted (too risky).
    None
}

fn page_label(page: &str) -> String {
    let mut c = page.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => page.to_string(),
    }
}

impl DockState {
    pub fn new(cfg: Config) -> Option<DockState> {
        let pal = current_palette(&cfg);
        let layered = Layered::new(CLASS, 1200, 120, false, wndproc)?;
        let hwnd = layered.hwnd;
        let pins = load_pins(&cfg);
        let mut st = DockState {
            hwnd,
            layered,
            cfg,
            pal,
            pins,
            icons: IconCache::new(),
            scale: 1.0,
            cursor: None,
            target: Vec::new(),
            current: Vec::new(),
            centers: Vec::new(),
            sizes: Vec::new(),
            hover: None,
            running: Vec::new(),
            last_running_poll: 0,
            animating: false,
            dock_px_h: 120,
            dock_w: 1200,
            slide: 1.0,
            last_activity: 0,
            drag: None,
            drop_index: None,
            bounce: None,
        };
        st.apply_config_layout();
        Some(st)
    }

    fn apply_config_layout(&mut self) {
        self.scale = render::primary_scale();
        let icon = (self.cfg.dock_icon_size as f32 * self.scale).clamp(24.0, 256.0);
        let gap = 8.0 * self.scale;
        let n = self.pins.len();
        let area = render::primary_monitor_rect();
        let screen_w = area.width() as f32;
        let base = layout::base_total(n, icon, gap);
        let base_w = (base + (56.0 * self.scale)).min(screen_w * 0.98);
        self.dock_w = base_w.round() as i32;
        self.dock_px_h = (icon * self.cfg.dock_max_scale.max(1.0) + 78.0 * self.scale).round() as i32;
        self.layered.resize(self.dock_w, self.dock_px_h);
        self.centers = layout::base_centers(n, icon, gap, self.dock_w as f32);
        self.target = vec![1.0; n];
        self.current = vec![1.0; n];
        self.sizes = (0..n).map(|_| icon.round() as i32).collect();
        self.running = vec![false; n];
        // Clear icon cache on size change.
        self.icons.clear();
    }

    /// Recompute geometry after a DPI / resolution / theme change.
    pub fn relayout(&mut self) {
        self.apply_config_layout();
        self.render();
    }

    pub fn reload_config(&mut self, cfg: Config) {
        let pins_changed = cfg.pins != self.cfg.pins;
        let size_changed = cfg.dock_icon_size != self.cfg.dock_icon_size || cfg.dock_max_scale != self.cfg.dock_max_scale;
        self.cfg = cfg;
        self.pal = current_palette(&self.cfg);
        if pins_changed {
            self.pins = load_pins(&self.cfg);
            self.apply_config_layout();
        } else if size_changed {
            self.apply_config_layout();
        }
        self.request_redraw();
    }

    pub fn dock_rect(&self) -> RECT {
        // Rest on the work area (above the Windows taskbar) so the Dock never
        // hides it.
        let area = render::primary_work_area();
        let hidden_extra = (self.dock_px_h as f32 * (1.0 - self.slide).clamp(0.0, 1.0)).round() as i32;
        let y = area.bottom - self.dock_px_h + hidden_extra;
        let x = area.left + (area.width() - self.dock_w) / 2;
        RECT { left: x, top: y, right: x + self.dock_w, bottom: y + self.dock_px_h }
    }

    pub fn request_redraw(&mut self) {
        self.animating = true;
    }

    /// Toggle dock visibility for auto-hide.
    pub fn on_mouse_leave_if_autohide(&mut self) {
        if self.cfg.dock_autohide {
            self.cursor = None;
            self.target = vec![1.0; self.pins.len()];
            self.animating = true;
        }
    }

    pub fn tick(&mut self) -> bool {
        // Called from the TIMER_ANIM timer; returns true if a repaint occurred.
        let mut changed = false;
        let now = now_ms();
        // Poll cursor when dock is visible.
        let mut pt = POINT::default();
        unsafe { GetCursorPos(&mut pt) };
        let rect = self.dock_rect();
        let screen = super::render::primary_work_area();
        // While auto-hidden the window sits just below the screen edge, so the
        // pointer can never be inside it; use a hot zone along the edge instead.
        let hot_h = (4.0 * self.scale).round() as i32;
        let in_hot_zone = pt.y >= screen.bottom - hot_h && pt.x >= rect.left && pt.x <= rect.right;
        let inside = rect.contains(pt.x, pt.y) && self.slide > 0.5;
        let cursor_x = if inside { Some((pt.x - rect.left) as f32) } else { None };
        if cursor_x != self.cursor {
            self.cursor = cursor_x;
            self.animating = true;
        }
        // Launch bounce animation (≈0.7 s of decaying hops).
        if let Some((_, start)) = self.bounce {
            if now.saturating_sub(start) > 700 {
                self.bounce = None;
                changed = true;
            } else {
                self.animating = true;
            }
        }
        // Auto-hide behaviour.
        if self.cfg.dock_autohide {
            if inside || in_hot_zone {
                self.last_activity = now;
            }
            let recent = now.saturating_sub(self.last_activity) < 700;
            let should_show = in_hot_zone || (inside && recent) || (self.slide > 0.01 && recent);
            let target_slide = if should_show { 1.0 } else { 0.0 };
            if (self.slide - target_slide).abs() > 0.01 {
                self.slide += (target_slide - self.slide) * 0.28;
                self.animating = true;
                changed = true;
            } else if self.slide != target_slide {
                self.slide = target_slide;
                changed = true;
            }
        } else if self.slide != 1.0 {
            self.slide = 1.0;
            changed = true;
        }
        // Refresh which pinned apps are running at most every 400 ms. We
        // inspect the full process snapshot so every running app gets its
        // indicator dot (macOS shows a dot per running app, not just the
        // foreground one).
        if now.saturating_sub(self.last_running_poll) >= 400 || self.running.len() != self.pins.len() {
            self.last_running_poll = now;
            let procs = running_process_names();
            let mut flags = Vec::with_capacity(self.pins.len());
            for pin in &self.pins {
                let run = pin.kind == PinKind::App && pin_process_matches(&pin.path, &procs);
                flags.push(run);
            }
            if flags != self.running {
                self.running = flags;
                changed = true;
            }
        }

        let icon = self.cfg.dock_icon_size as f32 * self.scale;
        let gap = 8.0 * self.scale;
        let max_scale = layout::fit_max_scale(self.pins.len(), icon, gap, self.cfg.dock_max_scale, render::primary_monitor_rect().width() as f32);
        let want: Vec<f32> = if self.cfg.dock_magnification && !self.pins.is_empty() {
            layout::target_scales(&self.centers, self.cursor, icon, max_scale, 3.0)
        } else {
            vec![1.0; self.pins.len()]
        };
        // Smoothly approach target scales.
        let mut moving = false;
        for i in 0..self.current.len() {
            let d = want[i] - self.current[i];
            if d.abs() > 0.002 {
                self.current[i] += d * 0.34;
                moving = true;
            } else {
                self.current[i] = want[i];
            }
        }
        let positions = layout::place(&self.centers, &self.current, self.cursor, icon, gap, self.dock_w as f32, 26.0 * self.scale);
        let new_hover = self.cursor.and_then(|c| {
            let mut best: Option<(usize, f32)> = None;
            for (i, &p) in positions.iter().enumerate() {
                let half = icon * self.current[i] * 0.5 + gap * 0.5;
                let d = (c - p).abs();
                if d <= half {
                    match best {
                        Some((_, bd)) if bd <= d => {}
                        _ => best = Some((i, d)),
                    }
                }
            }
            best.map(|(i, _)| i)
        });
        // While a drag is in progress keep the dragged icon hovered (lifted)
        // and freeze magnification so the icon tracks the pointer steadily.
        let new_hover = match self.drag {
            Some((idx, _, true)) if idx < self.pins.len() => {
                if self.cursor.is_some() {
                    self.cursor = None;
                    moving = true;
                }
                Some(idx)
            }
            _ => new_hover,
        };
        if new_hover != self.hover {
            self.hover = new_hover;
            moving = true;
        }
        if moving || self.animating || changed {
            self.render();
            self.animating = moving;
            changed = true;
        }
        // Throttle the timer: 60 Hz only while something is animating, 20 Hz idle.
        unsafe {
            SetTimer(self.hwnd, TIMER_ANIM, if changed || moving { 16 } else { 50 }, None);
        }
        changed
    }

    /// Compose one frame into the layered image.
    pub fn render(&mut self) {
        let w = self.dock_w;
        let h = self.dock_px_h;
        let scale = self.scale;
        let icon = (self.cfg.dock_icon_size as f32 * scale).clamp(24.0, 256.0);
        let gap = 8.0 * scale;
        let n = self.pins.len();
        let pal = self.pal;
        let positions = layout::place(&self.centers, &self.current, self.cursor, icon, gap, w as f32, 26.0 * scale);
        let margin = ((w as f32 - layout::base_total(n, icon, gap)) * 0.5).max(12.0 * scale);
        let dock_x = margin;
        let dock_w = (w as f32 - margin * 2.0).max(icon);
        let base_y = h as f32 - 10.0 * scale;
        let dock_h = icon + 14.0 * scale;
        let dock_y = base_y - dock_h;

        let mut img = std::mem::replace(&mut self.layered.img, Image::new(1, 1));
        img.px.fill(0);
        render::draw_panel(&mut img, dock_x, dock_y, dock_w, dock_h, (icon * 0.28).min(22.0 * scale), &pal, 7.0 * scale);

        // Draw icons back-to-front by x position (neighbours can overlap).
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|&a, &b| positions[a].partial_cmp(&positions[b]).unwrap_or(std::cmp::Ordering::Equal));
        for i in order {
            let pin = self.pins[i].clone();
            let size = (icon * self.current[i]).round() as i32;
            let cx = positions[i];
            let mut bounce_dy = 0.0f32;
            if let Some((bi, start)) = self.bounce {
                if bi == i {
                    let t = (now_ms().saturating_sub(start) as f32) / 700.0;
                    if t < 1.0 {
                        let hops = 2.5;
                        let decay = 1.0 - t;
                        bounce_dy = -(t * hops * std::f32::consts::PI * 2.0).sin().abs() * 16.0 * scale * decay;
                    }
                }
            }
            let cy = base_y - 7.0 * scale - size as f32 * 0.5 + bounce_dy;
            // highlight plate behind hovered icon
            if self.hover == Some(i) {
                let plate = 10.0 * scale;
                img.fill_round_rect(cx - size as f32 * 0.5 - plate * 0.5, cy - size as f32 * 0.5 - plate * 0.5, size as f32 + plate, size as f32 + plate, size as f32 * 0.3, pal.hover);
            }
            let icon_img = self.pin_icon(&pin, icon.round() as i32);
            let drawn = if (size - icon_img.w).abs() <= 1 { icon_img } else { icon_img.scaled(size, size) };
            img.draw_image(&drawn, cx.round() as i32 - size / 2, cy.round() as i32 - size / 2, 1.0);
            // running dot (under apps, macOS style)
            if self.is_running(i) {
                img.fill_circle(cx, base_y - 4.0 * scale, 1.8 * scale, pal.text.with_alpha(190));
            }
        }
        // Insertion indicator while dragging a pin to a new position.
        if let (Some((_drag_idx, _, true)), Some(slot)) = (self.drag, self.drop_index) {
            if !positions.is_empty() {
                let ix = if slot == 0 {
                    positions[0] - icon * self.current[0] * 0.5 - gap * 0.75
                } else if slot >= positions.len() {
                    positions[positions.len() - 1] + icon * self.current[positions.len() - 1] * 0.5 + gap * 0.75
                } else {
                    (positions[slot - 1] + positions[slot]) * 0.5
                };
                img.fill_round_rect(ix - 1.5 * scale, dock_y + 6.0 * scale, 3.0 * scale, dock_h - 12.0 * scale, 1.5 * scale, pal.accent);
            }
        }
        // Tooltip label for hovered icon.
        if let Some(i) = self.hover {
            if let Some(pin) = self.pins.get(i) {
                let label = &pin.label;
                let (tw, th) = paint::measure(label, (12.5 * scale).round() as i32, false);
                let bw = (tw as f32 + 16.0 * scale).min(w as f32 - 16.0);
                let bh = th as f32 + 8.0 * scale;
                let bx = (positions[i] - bw * 0.5).clamp(4.0, w as f32 - bw - 4.0);
                let by = dock_y - bh - 6.0 * scale;
                if by >= 0.0 {
                    img.shadow_round_rect(bx, by, bw, bh, 8.0 * scale, 4.0 * scale, pal.shadow);
                    img.fill_round_rect_grad(bx, by, bw, bh, 8.0 * scale, pal.panel_top, pal.panel_bottom);
                    img.stroke_round_rect(bx + 0.5, by + 0.5, bw - 1.0, bh - 1.0, 8.0 * scale, 1.0, pal.panel_border);
                    let ty = by + (bh - th as f32) * 0.5;
                    paint::draw_center(&mut img, label, (bx + bw * 0.5) as i32, ty.round() as i32, (12.5 * scale).round() as i32, false, pal.text);
                }
            }
        }
        self.layered.img = img;
        let rect = self.dock_rect();
        self.layered.set_pos(rect.left, rect.top);
        self.layered.present();
        if !self.layered.is_visible() {
            self.layered.show();
        }
    }

    fn pin_icon(&mut self, pin: &Pin, size: i32) -> Image {
        match &pin.kind {
            PinKind::Recycle => self.icons.stock_icon(if self.recycle_full() { SIID_RECYCLERFULL } else { SIID_RECYCLER }, size),
            PinKind::Launchpad => super::glyphs::launchpad_icon(size),
            PinKind::Spotlight => super::glyphs::spotlight_icon(size),
            PinKind::Settings => {
                let key = format!("__settings_icon__#{}", size);
                if let Some(img) = self.icons.clone_image(&key) {
                    img
                } else {
                    let img = super::glyphs::settings_icon(size);
                    self.icons.put(&key, img.clone());
                    img
                }
            }
            PinKind::SettingsPage(page) => {
                let key = format!("__settings_page_{}__#{}", page, size);
                if let Some(img) = self.icons.clone_image(&key) {
                    img
                } else {
                    let img = super::glyphs::settings_icon(size);
                    self.icons.put(&key, img.clone());
                    img
                }
            }
            PinKind::App | PinKind::Url | PinKind::ShellCommand(_) | PinKind::Trash => {
                let path = self.resolve_icon_path(pin);
                self.icons.icon_for(&path, size)
            }
        }
    }

    fn resolve_icon_path(&self, pin: &Pin) -> String {
        match &pin.kind {
            PinKind::Url => "C:\\Windows\\System32\\url.dll".to_string(),
            PinKind::ShellCommand(cmd) => {
                let exe = cmd.split_whitespace().next().unwrap_or(cmd);
                if path_exists(exe) {
                    exe.to_string()
                } else if path_exists(&format!("C:\\Windows\\System32\\{}", exe)) {
                    format!("C:\\Windows\\System32\\{}", exe)
                } else if !exe.contains('.') && path_exists(&format!("C:\\Windows\\System32\\{}.exe", exe)) {
                    format!("C:\\Windows\\System32\\{}.exe", exe)
                } else {
                    exe.to_string()
                }
            }
            _ => pin.path.clone(),
        }
    }

    fn recycle_full(&self) -> bool {
        shellops::recycle_bin_info().0 > 0
    }

    fn is_running(&self, index: usize) -> bool {
        self.running.get(index).copied().unwrap_or(false)
    }

    /// Index of the pin under window x (with the current magnified layout).
    pub fn pin_at(&self, lx: i32) -> Option<usize> {
        let scale = self.scale;
        let icon = self.cfg.dock_icon_size as f32 * scale;
        let gap = 8.0 * scale;
        let positions = layout::place(&self.centers, &self.current, self.cursor, icon, gap, self.dock_w as f32, 26.0 * scale);
        let cx = lx as f32;
        let mut best: Option<(usize, f32)> = None;
        for (i, &p) in positions.iter().enumerate() {
            let half = icon * self.current[i] * 0.5 + gap * 0.5;
            let d = (cx - p).abs();
            if d <= half {
                match best {
                    Some((_, bd)) if bd <= d => {}
                    _ => best = Some((i, d)),
                }
            }
        }
        best.map(|(i, _)| i)
    }

    /// Where a dragged pin should be inserted for window x.
    fn drop_slot_for(&self, lx: i32) -> usize {
        let scale = self.scale;
        let icon = self.cfg.dock_icon_size as f32 * scale;
        let gap = 8.0 * scale;
        let positions = layout::place(&self.centers, &self.current, self.cursor, icon, gap, self.dock_w as f32, 26.0 * scale);
        let mut slot = 0usize;
        let cx = lx as f32;
        for (i, &p) in positions.iter().enumerate() {
            if cx > p {
                slot = i + 1;
            }
        }
        slot.min(self.pins.len())
    }

    pub fn on_left_down(&mut self, lx: i32) {
        if let Some(i) = self.pin_at(lx) {
            let mut rect = RECT::default();
            unsafe {
                GetWindowRect(self.hwnd, &mut rect);
            }
            self.drag = Some((i, rect.left + lx, false));
        }
    }

    pub fn on_left_up(&mut self, lx: i32, lparam: LPARAM) {
        if let Some((idx, _press_x, dragged)) = self.drag.take() {
            let old_drop = self.drop_index.take();
            if dragged {
                // Finish a reorder, or accept a file dropped on an icon.
                if let Some(drop) = old_drop {
                    if let Some(pin) = self.pins.get(idx).cloned() {
                        self.pins.remove(idx);
                        let insert_at = if drop > idx { (drop - 1).min(self.pins.len()) } else { drop.min(self.pins.len()) };
                        self.pins.insert(insert_at, pin);
                        self.cfg.pins = Some(self.pins_to_strings());
                        let _ = crate::config::save(&self.cfg);
                        self.apply_config_layout();
                        self.animating = true;
                    }
                }
                self.render();
                return;
            }
            let _ = (lx, lparam);
            if let Some(pin) = self.pins.get(idx).cloned() {
                if self.cfg.bounce && matches!(pin.kind, PinKind::App | PinKind::Url | PinKind::ShellCommand(_)) {
                    self.bounce = Some((idx, now_ms()));
                    self.animating = true;
                }
                self.activate_pin(&pin);
            }
            return;
        }
        // Plain click outside an icon (e.g. on the panel margin): ignore.
    }

    /// Pin files/folders dragged from Explorer onto the dock.
    fn accept_dropped_files(&mut self, hdrop: HANDLE) {
        unsafe {
            let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, std::ptr::null_mut(), 0);
            let mut added = false;
            for i in 0..count.min(8) {
                let len = DragQueryFileW(hdrop, i, std::ptr::null_mut(), 0);
                if len == 0 {
                    continue;
                }
                let mut buf = vec![0u16; len as usize + 1];
                let n = DragQueryFileW(hdrop, i, buf.as_mut_ptr(), len + 1);
                let path = from_wide(&buf[..n as usize]);
                if path.is_empty() || self.pins.iter().any(|p| p.path.eq_ignore_ascii_case(&path)) {
                    continue;
                }
                let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
                let is_exe = ext == "exe" || ext == "lnk" || ext == "bat" || ext == "cmd" || ext == "msc";
                // Executables/shortcuts launch; anything else is pinned as a document
                // and opened in its default application.
                let kind = if is_exe { PinKind::App } else { PinKind::App };
                self.pins.insert(self.pins.len().saturating_sub(1), Pin { label: display_name(&path), path, kind });
                added = true;
            }
            DragFinish(hdrop);
            if added {
                self.cfg.pins = Some(self.pins_to_strings());
                let _ = crate::config::save(&self.cfg);
                self.apply_config_layout();
                self.animating = true;
                self.render();
            }
        }
    }

    pub fn on_mouse_move(&mut self, lx: i32) {
        // While dragging, keep the dragged icon hovered (lifted) and don't
        // magnify neighbours erratically.
        if let Some((idx, press_x, dragged)) = self.drag {
            let mut rect = RECT::default();
            unsafe {
                GetWindowRect(self.hwnd, &mut rect);
            }
            let screen_x = rect.left + lx;
            let moved = (screen_x - press_x).abs() > (12.0 * self.scale) as i32;
            let dragged = dragged || moved;
            self.drag = Some((idx, press_x, dragged));
            if dragged {
                let slot = self.drop_slot_for(lx);
                if self.drop_index != Some(slot) {
                    self.drop_index = Some(slot);
                }
                self.hover = Some(idx);
                self.cursor = None;
                self.animating = true;
                return;
            }
        }
        self.cursor = Some(lx as f32);
        self.animating = true;
    }

    fn activate_pin(&mut self, pin: &Pin) {
        match &pin.kind {
            PinKind::Launchpad => unsafe {
                PostMessageW(super::app::root_hwnd(), WM_FD_LAUNCHPAD, 0, 0);
            },
            PinKind::Spotlight => unsafe {
                PostMessageW(super::app::root_hwnd(), WM_FD_SPOTLIGHT, 0, 0);
            },
            PinKind::Settings => unsafe {
                PostMessageW(super::app::root_hwnd(), WM_FD_SETTINGS, 0, 0);
            },
            PinKind::SettingsPage(page) => {
                shellops::open_settings_page(page);
            }
            PinKind::Recycle => {
                shellops::open("shell:RecycleBinFolder");
            }
            PinKind::Url => {
                shellops::open_url(&pin.path);
            }
            PinKind::ShellCommand(cmd) => {
                shellops::launch_command(cmd, "");
            }
            PinKind::App | PinKind::Trash => {
                // If the app is already in the foreground, minimize it (Windows
                // taskbar behaviour); otherwise launch/bring it to the front.
                const SW_MINIMIZE: i32 = 6;
                let fg = unsafe { GetForegroundWindow() };
                let mut pid = 0u32;
                unsafe {
                    GetWindowThreadProcessId(fg, &mut pid);
                }
                let target = process_id_for_path(&pin.path);
                let same = fg != 0 && pid != 0 && target.is_some_and(|t| t == pid);
                if same {
                    unsafe {
                        ShowWindow(fg, SW_MINIMIZE);
                    }
                    return;
                }
                shellops::open(&pin.path);
            }
        }
    }

    /// Right-click menu: pin/unpin, open location, settings, quit.
    pub fn show_context_menu(&mut self, screen_x: i32, screen_y: i32) {
        let hit = self.hover;
        unsafe {
            let menu = CreatePopupMenu();
            if menu == 0 {
                return;
            }
            let mut id = 1u32;
            if let Some(i) = hit {
                let pin = self.pins[i].clone();
                if pin.kind == PinKind::App {
                    append(menu, id, &format!("Open {}", pin.label));
                    id += 1;
                    append(menu, id, "Open file location");
                    id += 1;
                    append(menu, id, "Unpin from Dock");
                } else {
                    append(menu, id, &pin.label);
                }
                append_sep(menu);
            }
            append(menu, 100, "Open Settings...");
            append(menu, 101, if self.cfg.dock_autohide { "Keep Dock always visible" } else { "Hide Dock automatically" });
            append(menu, 102, if self.cfg.dock_magnification { "Turn magnification off" } else { "Turn magnification on" });
            append(menu, 103, if self.cfg.show_menubar { "Hide menu bar" } else { "Show menu bar" });
            append_sep(menu);
            append(menu, 104, "Open Launchpad");
            append(menu, 105, "Open Spotlight");
            append_sep(menu);
            append(menu, 106, "Reload settings file");
            append(menu, 107, "About This PC");
            append_sep(menu);
            append(menu, 109, "Quit Floating Dock");
            let cmd = TrackPopupMenuEx(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, screen_x, screen_y, self.hwnd, std::ptr::null());
            DestroyMenu(menu);
            let mut cfg_changed = false;
            match cmd {
                1..=99 => {
                    if let Some(i) = hit {
                        let pin = self.pins[i].clone();
                        match cmd {
                            1 => {
                                shellops::open(&pin.path);
                            }
                            2 => {
                                shellops::reveal(&pin.path);
                            }
                            3 => {
                                self.pins.remove(i);
                                self.cfg.pins = Some(self.pins_to_strings());
                                cfg_changed = true;
                            }
                            _ => {}
                        }
                    }
                }
                100 => {
                    PostMessageW(super::app::root_hwnd(), WM_FD_SETTINGS, 0, 0);
                }
                101 => {
                    self.cfg.dock_autohide = !self.cfg.dock_autohide;
                    cfg_changed = true;
                }
                102 => {
                    self.cfg.dock_magnification = !self.cfg.dock_magnification;
                    cfg_changed = true;
                }
                103 => {
                    self.cfg.show_menubar = !self.cfg.show_menubar;
                    cfg_changed = true;
                }
                104 => {
                    PostMessageW(super::app::root_hwnd(), WM_FD_LAUNCHPAD, 0, 0);
                }
                105 => {
                    PostMessageW(super::app::root_hwnd(), WM_FD_SPOTLIGHT, 0, 0);
                }
                106 => {
                    PostMessageW(super::app::root_hwnd(), WM_FD_RELOAD, 0, 0);
                }
                107 => shellops::about_this_pc(),
                109 => {
                    PostMessageW(super::app::root_hwnd(), WM_CLOSE, 0, 0);
                }
                _ => {}
            }
            if cfg_changed {
                let _ = crate::config::save(&self.cfg);
                PostMessageW(super::app::root_hwnd(), WM_FD_RELOAD, 0, 0);
            }
        }
    }

    fn pins_to_strings(&self) -> Vec<String> {
        self.pins
            .iter()
            .map(|p| match &p.kind {
                PinKind::App => p.path.clone(),
                PinKind::Recycle => "recycle".to_string(),
                PinKind::Launchpad => "launchpad".to_string(),
                PinKind::Spotlight => "spotlight".to_string(),
                PinKind::Settings => "settings".to_string(),
                PinKind::SettingsPage(page) => format!("settings:{}", page),
                PinKind::Url => p.path.clone(),
                PinKind::ShellCommand(cmd) => format!("cmd:{}", cmd),
                PinKind::Trash => "recycle".to_string(),
            })
            .collect()
    }

    pub fn attach_timers(&self) {
        unsafe {
            SetTimer(self.hwnd, TIMER_ANIM, 16, None);
            SetTimer(self.hwnd, TIMER_POLL, 400, None);
        }
        let _ = (TIMER_MENU, Duration::from_millis(0));
    }
}

fn append(menu: HMENU, id: u32, text: &str) {
    let w = to_wide(text);
    unsafe {
        AppendMenuW(menu, MF_STRING, id as usize, w.as_ptr());
    }
}

fn append_sep(menu: HMENU) {
    unsafe {
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
    }
}

/// Ask Windows to send WM_MOUSELEAVE once the pointer leaves the dock.
unsafe fn TrackMouseForLeave(hwnd: HWND) {
    let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as DWORD, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
    TrackMouseEvent(&mut tme);
}

pub unsafe extern "system" fn wndproc(hwnd: HWND, msg: UINT, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_CREATE {
        DragAcceptFiles(hwnd, 1);
        // A drop on the dock delivers WM_DROPFILES to the window procedure
        // (lParam of WM_LBUTTONUP is never an HDROP), so files dragged from
        // Explorer are handled here.
        return 0;
    }
    match msg {
        WM_TIMER => {
            if w == TIMER_ANIM {
                super::app::with_dock(|d| {
                    d.tick();
                });
            }
            0
        }
        WM_DROPFILES => {
            super::app::with_dock(|d| d.accept_dropped_files(w as HANDLE));
            0
        }
        WM_MOUSEACTIVATE => {
            // 3 = MA_NOACTIVATE: clicking the dock never steals focus.
            3
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_MOUSELEAVE | WM_LBUTTONDBLCLK => {
            let x = (l & 0xFFFF) as i16 as i32;
            match msg {
                WM_MOUSEMOVE => {
                    TrackMouseForLeave(hwnd);
                    super::app::with_dock(|d| d.on_mouse_move(x));
                }
                WM_LBUTTONDOWN => {
                    // Capture so a drag keeps reporting even past the window edge.
                    SetCapture(hwnd);
                    super::app::with_dock(|d| d.on_left_down(x));
                }
                WM_LBUTTONUP => {
                    ReleaseCapture();
                    super::app::with_dock(|d| d.on_left_up(x, l));
                }
                WM_LBUTTONDBLCLK => {
                    // Double-click: treat as one click (launch).
                    super::app::with_dock(|d| d.on_left_up(x, 0));
                }
                WM_RBUTTONDOWN => {
                    let mut pt = POINT::default();
                    GetCursorPos(&mut pt);
                    super::app::with_dock(|d| d.show_context_menu(pt.x, pt.y));
                }
                WM_MOUSELEAVE => {
                    super::app::with_dock(|d| d.on_mouse_leave_if_autohide());
                }
                _ => {}
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}
