//! Floating Dock Settings — the macOS-style settings window.
//!
//! A native software-rendered window with a sidebar of pages and live-applied
//! controls: switches, a slider, keyboard shortcuts, pins and more.

use std::cell::RefCell;

use crate::config::{self, hotkey_label, Config, ThemeSetting};
use crate::gfx::{Color, Image};

use super::ffi::*;
use super::glyphs;
use super::paint;
use super::render::{self, Layered};
use super::shellops;
use super::theme::{current_palette, Palette};
use super::util::*;

pub const CLASS: &str = "FloatingDockSettings";

const TIMER: usize = 21;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Dock,
    MenuBar,
    Appearance,
    Spotlight,
    Shortcuts,
    Pins,
    System,
}

const PAGES: &[(Page, &str, &str)] = &[
    (Page::Dock, "Dock", "dock"),
    (Page::MenuBar, "Menu Bar", "menubar"),
    (Page::Appearance, "Appearance", "appearance"),
    (Page::Spotlight, "Spotlight & Launchpad", "spotlight"),
    (Page::Shortcuts, "Shortcuts", "shortcuts"),
    (Page::Pins, "Dock Apps", "pins"),
    (Page::System, "System", "system"),
];

struct SettingsWindow {
    layered: Layered,
    cfg: Config,
    pal: Palette,
    scale: f32,
    width: i32,
    height: i32,
    page: Page,
    sidebar_hover: Option<usize>,
    hover: Option<usize>,
    visible: bool,
    status: String,
    status_until: u64,
    pins_scroll: usize,
    // live drag state for the size slider
    drag_slider: bool,
    // window drag offset while the title bar is held
    drag_win: Option<(i32, i32, i32, i32)>,
}

thread_local! {
    static SETTINGS: RefCell<Option<Box<SettingsWindow>>> = const { RefCell::new(None) };
}

#[derive(Clone)]
struct Hit {
    id: usize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    kind: HitKind,
}

#[derive(Clone, PartialEq)]
enum HitKind {
    RemovePin(usize),
    Nav(Page),
    Toggle(&'static str),
    Slider,
    Theme(ThemeSetting),
    Button(&'static str),
}

fn win_width() -> i32 {
    860
}
fn win_height() -> i32 {
    560
}

pub fn init() {
    let cfg = crate::config::load();
    let pal = current_palette(&cfg);
    let scale = render::primary_scale();
    let w = (win_width() as f32 * scale) as i32;
    let h = (win_height() as f32 * scale) as i32;
    let Some(layered) = render::create_focus_layered(CLASS, "Floating Dock Settings", w, h, wndproc) else {
        return;
    };
    let settings = SettingsWindow {
        layered,
        cfg,
        pal,
        scale,
        width: w,
        height: h,
        page: Page::Dock,
        sidebar_hover: None,
        hover: None,
        visible: false,
        status: String::new(),
        status_until: 0,
        pins_scroll: 0,
        drag_slider: false,
        drag_win: None,
    };
    SETTINGS.with(|s| *s.borrow_mut() = Some(Box::new(settings)));
}

pub fn open() {
    let info = SETTINGS.with(|s| {
        let mut guard = s.borrow_mut();
        let Some(s) = guard.as_mut() else { return None };
        s.cfg = config::load();
        s.pal = current_palette(&s.cfg);
        s.scale = render::primary_scale();
        s.width = (win_width() as f32 * s.scale) as i32;
        s.height = (win_height() as f32 * s.scale) as i32;
        s.layered.resize(s.width, s.height);
        let area = render::primary_monitor_rect();
        let x = area.left + (area.width() - s.width) / 2;
        let y = area.top + (area.height() - s.height) / 2;
        s.layered.set_pos(x, y);
        s.visible = true;
        render(s);
        s.layered.show_focus();
        s.layered.bring_to_top();
        Some(s.layered.hwnd)
    });
    if let Some(hwnd) = info {
        unsafe {
            SetTimer(hwnd, TIMER, 250, None);
        }
        force_foreground(hwnd);
    }
    // Make the taskbar button show as an app window by using a normal title.
    let _ = CLASS;
}

fn close() {
    SETTINGS.with(|s| {
        let mut guard = s.borrow_mut();
        if let Some(s) = guard.as_mut() {
            s.visible = false;
            s.layered.hide();
        }
    });
}

fn sidebar_w(scale: f32) -> i32 {
    (196.0 * scale) as i32
}

fn set_dirty(s: &mut SettingsWindow) {
    let _ = config::save(&s.cfg);
    // Tell the running dock to reload right away.
    unsafe {
        let root = super::app::root_hwnd();
        if root != 0 {
            PostMessageW(root, WM_FD_RELOAD, 0, 0);
        }
    }
    s.status = "Saved".into();
    s.status_until = now_ms() + 1600;
}

fn render(s: &mut SettingsWindow) {
    let scale = s.scale;
    let pal = s.pal;
    let w = s.width;
    let h = s.height;
    let mut img = std::mem::replace(&mut s.layered.img, Image::new(1, 1));
    if img.w != w || img.h != h {
        img = Image::new(w, h);
    }
    img.clear(pal.window_bg.clone());
    // Window chrome: subtle gradient on top.
    let top = if pal.is_dark() { Color::rgb(38, 38, 42) } else { Color::rgb(250, 250, 252) };
    img.fill_round_rect_grad(0.0, 0.0, w as f32, h as f32, 10.0 * scale, top, pal.window_bg);

    let sw = sidebar_w(scale);
    // Sidebar background.
    let side_bg = if pal.is_dark() { Color::rgba(0, 0, 0, 40) } else { Color::rgba(0, 0, 0, 10) };
    img.fill_round_rect(0.0, 0.0, sw as f32, h as f32, 10.0 * scale, side_bg);
    img.fill_rect(sw - 1, 0, 1, h, pal.separator);
    let mut hits: Vec<Hit> = Vec::new();

    // Traffic lights: close (x) and minimise (-).
    let tl_y = 20.0 * scale;
    let r = 6.0 * scale;
    let close_hover = s.hover == Some(9001);
    let min_hover = s.hover == Some(9002);
    glyphs::traffic_light(&mut img, 20.0 * scale, tl_y, r, if close_hover { Color::rgb(255, 120, 110) } else { Color::rgb(255, 95, 86) }, Color::rgba(120, 20, 15, 230), if close_hover { "x" } else { "" });
    glyphs::traffic_light(&mut img, 40.0 * scale, tl_y, r, if min_hover { Color::rgb(255, 205, 80) } else { Color::rgb(255, 189, 46) }, Color::rgba(120, 80, 0, 230), if min_hover { "-" } else { "" });
    hits.push(Hit { id: 9001, x: (10.0 * scale) as i32, y: (10.0 * scale) as i32, w: (20.0 * scale) as i32, h: (20.0 * scale) as i32, kind: HitKind::Button("close") });
    hits.push(Hit { id: 9002, x: (30.0 * scale) as i32, y: (10.0 * scale) as i32, w: (20.0 * scale) as i32, h: (20.0 * scale) as i32, kind: HitKind::Button("minimize") });

    // Window title centred in the title bar.
    let title_px = (13.0 * scale).round() as i32;
    paint::draw_center(&mut img, "Floating Dock Settings", w / 2, (tl_y - title_px as f32 * 0.5) as i32 - 2, title_px, true, pal.text_dim);
    img.fill_rect(0, (44.0 * scale) as i32, w, 1, pal.separator);

    // Sidebar items.
    let item_h = (34.0 * scale) as i32;
    let item_px = (13.5 * scale).round() as i32;
    let list_y = (58.0 * scale) as i32;
    for (i, (page, label, _key)) in PAGES.iter().enumerate() {
        let y = list_y + i as i32 * (item_h + (2.0 * scale) as i32);
        let selected = *page == s.page;
        let hovered = s.sidebar_hover == Some(i);
        if selected {
            let x0 = (10.0 * scale) as i32;
            img.fill_round_rect(x0 as f32, y as f32, sw as f32 - x0 as f32 - (10.0 * scale), item_h as f32, 7.0 * scale, pal.selected);
        } else if hovered {
            let x0 = (10.0 * scale) as i32;
            img.fill_round_rect(x0 as f32, y as f32, sw as f32 - x0 as f32 - (10.0 * scale), item_h as f32, 7.0 * scale, pal.hover);
        }
        let (_, th) = paint::measure(label, item_px, selected);
        paint::draw(&mut img, label, (24.0 * scale) as i32, y + (item_h - th) / 2, item_px, selected, if selected { pal.accent } else { pal.text });
        hits.push(Hit { id: i, x: 0, y, w: sw, h: item_h, kind: HitKind::Nav(*page) });
    }

    // Content area.
    let cx = sw + (34.0 * scale) as i32;
    let cw = w - cx - (34.0 * scale) as i32;
    let mut cy = (58.0 * scale) as i32;
    let title_px = (22.0 * scale).round() as i32;
    let _section_px = (13.0 * scale).round() as i32;
    let body_px = (13.5 * scale).round() as i32;
    let small_px = (12.0 * scale).round() as i32;
    let row_h = (44.0 * scale) as i32;

    let page_title = PAGES.iter().find(|(p, _, _)| *p == s.page).map(|(_, l, _)| *l).unwrap_or("Settings");
    paint::draw(&mut img, page_title, cx, cy, title_px, true, pal.text);
    cy += title_px + (10.0 * scale) as i32;

    let mut row_index = 0usize;
    let next_row = |cy: &mut i32, index: &mut usize, height: i32| -> (i32, bool) {
        let y = *cy;
        let hovered = s.hover == Some(*index) || s.drag_slider;
        *cy += height;
        *index += 1;
        (y, hovered)
    };

    match s.page {
        Page::Dock => {
            // Size slider
            let (y, _h) = next_row(&mut cy, &mut row_index, (64.0 * scale) as i32);
            row_label(&mut img, "Icon size", format!("{} px", s.cfg.dock_icon_size), cx, y, cw, body_px, small_px, &pal);
            let track_x0 = (cx + (190.0 * scale) as i32) as f32;
            let track_w = (240.0 * scale) as f32;
            let track_y = (y + (40.0 * scale) as i32) as f32;
            let t = ((s.cfg.dock_icon_size as f32 - 32.0) / 96.0).clamp(0.0, 1.0);
            img.fill_round_rect(track_x0, track_y - 2.0 * scale, track_w, 4.0 * scale, 2.0 * scale, pal.control_border);
            img.fill_round_rect(track_x0, track_y - 2.0 * scale, track_w * t, 4.0 * scale, 2.0 * scale, pal.accent);
            let knob_x = track_x0 + track_w * t;
            img.shadow_round_rect(knob_x - 9.0 * scale, track_y - 9.0 * scale, 18.0 * scale, 18.0 * scale, 9.0 * scale, 3.0 * scale, pal.shadow);
            img.fill_circle(knob_x, track_y, 9.0 * scale, Color::rgb(255, 255, 255));
            img.stroke_circle(knob_x, track_y, 9.0 * scale, 1.0, pal.control_border);
            hits.push(Hit { id: 0, x: track_x0 as i32 - 12, y: (track_y - 14.0 * scale) as i32, w: track_w as i32 + 24, h: (28.0 * scale) as i32, kind: HitKind::Slider });

            let (y, _) = next_row(&mut cy, &mut row_index, row_h);
            toggle_row(&mut img, "Magnify icons on hover", "Icons grow smoothly as the pointer passes over them", s.cfg.dock_magnification, cx, y, cw, body_px, small_px, row_h, &pal, s.hover == Some(row_index - 1));
            hits.push(Hit { id: row_index - 1, x: cx, y, w: cw, h: row_h, kind: HitKind::Toggle("dock_magnification") });

            let (y, _) = next_row(&mut cy, &mut row_index, (64.0 * scale) as i32);
            row_label(&mut img, "Maximum magnification", format!("{:.1}×", s.cfg.dock_max_scale), cx, y, cw, body_px, small_px, &pal);
            let track_y = (y + (40.0 * scale) as i32) as f32;
            let t = ((s.cfg.dock_max_scale - 1.0) / 1.5).clamp(0.0, 1.0);
            img.fill_round_rect(track_x0, track_y - 2.0 * scale, track_w, 4.0 * scale, 2.0 * scale, pal.control_border);
            img.fill_round_rect(track_x0, track_y - 2.0 * scale, track_w * t, 4.0 * scale, 2.0 * scale, pal.accent);
            let knob_x = track_x0 + track_w * t;
            img.fill_circle(knob_x, track_y, 8.0 * scale, Color::rgb(255, 255, 255));
            img.stroke_circle(knob_x, track_y, 8.0 * scale, 1.0, pal.control_border);
            hits.push(Hit { id: row_index - 1, x: track_x0 as i32 - 12, y: (track_y - 14.0 * scale) as i32, w: track_w as i32 + 24, h: (28.0 * scale) as i32, kind: HitKind::Slider });

            let (y, _) = next_row(&mut cy, &mut row_index, row_h);
            toggle_row(&mut img, "Hide Dock automatically", "Show it when the pointer reaches the bottom edge", s.cfg.dock_autohide, cx, y, cw, body_px, small_px, row_h, &pal, s.hover == Some(row_index - 1));
            hits.push(Hit { id: row_index - 1, x: cx, y, w: cw, h: row_h, kind: HitKind::Toggle("dock_autohide") });

            let (y, _) = next_row(&mut cy, &mut row_index, row_h);
            toggle_row(&mut img, "Bounce on launch", "Bounce the icon while an app starts", s.cfg.bounce, cx, y, cw, body_px, small_px, row_h, &pal, s.hover == Some(row_index - 1));
            hits.push(Hit { id: row_index - 1, x: cx, y, w: cw, h: row_h, kind: HitKind::Toggle("bounce") });
        }
        Page::MenuBar => {
            let (y, _) = next_row(&mut cy, &mut row_index, row_h);
            toggle_row(&mut img, "Show menu bar", "The macOS-style bar at the top of the screen", s.cfg.show_menubar, cx, y, cw, body_px, small_px, row_h, &pal, s.hover == Some(row_index - 1));
            hits.push(Hit { id: row_index - 1, x: cx, y, w: cw, h: row_h, kind: HitKind::Toggle("show_menubar") });
            let (y, _) = next_row(&mut cy, &mut row_index, row_h);
            toggle_row(&mut img, "Show clock", "Date and time on the right of the menu bar", s.cfg.show_clock, cx, y, cw, body_px, small_px, row_h, &pal, s.hover == Some(row_index - 1));
            hits.push(Hit { id: row_index - 1, x: cx, y, w: cw, h: row_h, kind: HitKind::Toggle("show_clock") });
            let (y, _) = next_row(&mut cy, &mut row_index, row_h);
            toggle_row(&mut img, "Show battery", "Battery level and charging state", s.cfg.show_battery, cx, y, cw, body_px, small_px, row_h, &pal, s.hover == Some(row_index - 1));
            hits.push(Hit { id: row_index - 1, x: cx, y, w: cw, h: row_h, kind: HitKind::Toggle("show_battery") });
        }
        Page::Appearance => {
            let (y, _) = next_row(&mut cy, &mut row_index, (78.0 * scale) as i32);
            row_label(&mut img, "Appearance", "Choose Light, Dark or follow Windows".to_string(), cx, y, cw, body_px, small_px, &pal);
            let seg_w = (150.0 * scale) as i32;
            let seg_h = (32.0 * scale) as i32;
            let sx = cx;
            let sy = y + (36.0 * scale) as i32;
            let opts = [(ThemeSetting::Light, "Light"), (ThemeSetting::Dark, "Dark"), (ThemeSetting::Auto, "Auto")];
            for (i, (theme, label)) in opts.iter().enumerate() {
                let x = sx + i as i32 * seg_w;
                let active = s.cfg.theme == *theme;
                let bg = if active { pal.accent } else { pal.control_bg };
                img.fill_round_rect_grad(x as f32, sy as f32, seg_w as f32 - 4.0, seg_h as f32, 7.0 * scale, bg, bg);
                img.stroke_round_rect(x as f32 + 0.5, sy as f32 + 0.5, seg_w as f32 - 5.0, seg_h as f32 - 1.0, 7.0 * scale, 1.0, pal.control_border);
                let (_, th) = paint::measure(label, small_px, active);
                paint::draw_center(&mut img, label, x + (seg_w - 4) / 2, sy + (seg_h - th) / 2, small_px, active, if active { Color::rgb(255, 255, 255) } else { pal.text });
                hits.push(Hit { id: 100 + i, x, y: sy, w: seg_w - 4, h: seg_h, kind: HitKind::Theme(*theme) });
            }
        }
        Page::Spotlight => {
            let (y, _) = next_row(&mut cy, &mut row_index, (86.0 * scale) as i32);
            row_label(&mut img, "Spotlight shortcut", format!("{} — press to search apps, files, settings, the web and do maths", hotkey_label(&s.cfg.search_hotkey)), cx, y, cw, body_px, small_px, &pal);
            let bx = cx;
            let by = y + (44.0 * scale) as i32;
            let bw = (110.0 * scale) as i32;
            let bh = (28.0 * scale) as i32;
            let active_s = s.cfg.search_hotkey.eq_ignore_ascii_case("win+s");
            let bg_s = if active_s { pal.accent } else { pal.control_bg };
            img.fill_round_rect(bx as f32, by as f32, bw as f32, bh as f32, 7.0 * scale, bg_s);
            img.stroke_round_rect(bx as f32 + 0.5, by as f32 + 0.5, bw as f32 - 1.0, bh as f32 - 1.0, 7.0 * scale, 1.0, pal.control_border);
            let (_, th) = paint::measure("Win+S", small_px, false);
            paint::draw_center(&mut img, "Win+S", bx + bw / 2, by + (bh - th) / 2, small_px, false, if active_s { Color::rgb(255, 255, 255) } else { pal.text });
            let bw_alt = (150.0 * scale) as i32;
            let bx2 = bx + bw + (10.0 * scale) as i32;
            img.fill_round_rect(bx2 as f32, by as f32, bw_alt as f32, bh as f32, 7.0 * scale, pal.control_bg);
            img.stroke_round_rect(bx2 as f32 + 0.5, by as f32 + 0.5, bw_alt as f32 - 1.0, bh as f32 - 1.0, 7.0 * scale, 1.0, pal.control_border);
            paint::draw_center(&mut img, "Ctrl+Alt+Space", bx2 + bw_alt / 2, by + (bh - th) / 2, small_px, false, pal.text);
            hits.push(Hit { id: 200, x: bx, y: by, w: bw, h: bh, kind: HitKind::Button("search_win_s") });
            hits.push(Hit { id: 201, x: bx2, y: by, w: bw_alt, h: bh, kind: HitKind::Button("search_ctrl_alt_space") });

            let (y, _) = next_row(&mut cy, &mut row_index, (86.0 * scale) as i32);
            row_label(&mut img, "Launchpad shortcut", format!("{} — full-screen app grid", hotkey_label(&s.cfg.launchpad_hotkey)), cx, y, cw, body_px, small_px, &pal);
            let by = y + (44.0 * scale) as i32;
            let bw2 = (96.0 * scale) as i32;
            img.fill_round_rect(bx as f32, by as f32, bw2 as f32, bh as f32, 7.0 * scale, pal.control_bg);
            img.stroke_round_rect(bx as f32 + 0.5, by as f32 + 0.5, bw2 as f32 - 1.0, bh as f32 - 1.0, 7.0 * scale, 1.0, pal.control_border);
            let (_, th) = paint::measure("F4", small_px, false);
            paint::draw_center(&mut img, "F4", bx + bw2 / 2, by + (bh - th) / 2, small_px, false, pal.text);
            let bx3 = bx + bw2 + (10.0 * scale) as i32;
            img.fill_round_rect(bx3 as f32, by as f32, bw2 as f32, bh as f32, 7.0 * scale, pal.control_bg);
            img.stroke_round_rect(bx3 as f32 + 0.5, by as f32 + 0.5, bw2 as f32 - 1.0, bh as f32 - 1.0, 7.0 * scale, 1.0, pal.control_border);
            paint::draw_center(&mut img, "None", bx3 + bw2 / 2, by + (bh - th) / 2, small_px, false, pal.text);
            hits.push(Hit { id: 202, x: bx, y: by, w: bw2, h: bh, kind: HitKind::Button("launchpad_f4") });
            hits.push(Hit { id: 203, x: bx3, y: by, w: bw2, h: bh, kind: HitKind::Button("launchpad_none") });
        }
        Page::Shortcuts => {
            let rows: &[(&str, &str)] = &[
                ("Win+S", "Open Spotlight (search apps, files, settings, the web, calculator)"),
                ("F4", "Open Launchpad (full-screen app grid)"),
                ("Win+D", "Show desktop (from the Apple menu)"),
                ("Win+L", "Lock screen (from the Apple menu)"),
                ("Alt+Tab", "Force Quit / switch apps (from the Apple menu)"),
                ("Right-click the Dock", "Open settings, toggle magnification, hide the Dock"),
                ("Click a Dock icon", "Launch the app (or its shortcut)"),
            ];
            for (key, desc) in rows {
                let (y, _) = next_row(&mut cy, &mut row_index, row_h);
                let kw = (84.0 * scale) as i32;
                img.fill_round_rect(cx as f32, y as f32 + 8.0 * scale, kw as f32, row_h as f32 - 16.0 * scale, 6.0 * scale, pal.control_bg);
                img.stroke_round_rect(cx as f32 + 0.5, y as f32 + 8.0 * scale + 0.5, kw as f32 - 1.0, row_h as f32 - 16.0 * scale - 1.0, 6.0 * scale, 1.0, pal.control_border);
                let (_, th) = paint::measure(key, small_px, false);
                paint::draw_center(&mut img, key, cx + kw / 2, y + (row_h - th) / 2, small_px, false, pal.text);
                let (_, th2) = paint::measure(desc, body_px, false);
                paint::draw_ellipsis(&mut img, desc, cx + kw + (14.0 * scale) as i32, y + (row_h - th2) / 2, body_px, false, pal.text_dim, cw - kw - (14.0 * scale) as i32);
            }
        }
        Page::Pins => {
            let (y, _) = next_row(&mut cy, &mut row_index, row_h);
            paint::draw(&mut img, "Dock apps", cx, y + 6, body_px, true, pal.text);
            paint::draw_ellipsis(
                &mut img,
                "Drag files onto the Dock, or use Add app... to pin a program. Remove with the button on the right.",
                cx,
                y + (24.0 * scale) as i32,
                small_px,
                false,
                pal.text_dim,
                cw,
            );
            let by = y + (44.0 * scale) as i32;
            let bw = (130.0 * scale) as i32;
            let bh = (28.0 * scale) as i32;
            img.fill_round_rect(cx as f32, by as f32, bw as f32, bh as f32, 7.0 * scale, pal.accent);
            let (_, th) = paint::measure("Add app...", small_px, true);
            paint::draw_center(&mut img, "Add app...", cx + bw / 2, by + (bh - th) / 2, small_px, true, Color::rgb(255, 255, 255));
            hits.push(Hit { id: 300, x: cx, y: by, w: bw, h: bh, kind: HitKind::Button("add_pin") });
            let bx2 = cx + bw + (10.0 * scale) as i32;
            let bw2 = (180.0 * scale) as i32;
            img.fill_round_rect(bx2 as f32, by as f32, bw2 as f32, bh as f32, 7.0 * scale, pal.control_bg);
            img.stroke_round_rect(bx2 as f32 + 0.5, by as f32 + 0.5, bw2 as f32 - 1.0, bh as f32 - 1.0, 7.0 * scale, 1.0, pal.control_border);
            let (_, th) = paint::measure("Open config folder", small_px, false);
            paint::draw_center(&mut img, "Open config folder", bx2 + bw2 / 2, by + (bh - th) / 2, small_px, false, pal.text);
            hits.push(Hit { id: 301, x: bx2, y: by, w: bw2, h: bh, kind: HitKind::Button("open_config") });

            // Current pins list with a remove button per entry.
            let pins_list: Vec<String> = s.cfg.pins.clone().unwrap_or_else(|| crate::win::window::default_pin_strings());
            let list_y = by + bh + (14.0 * scale) as i32;
            let row_hh = (30.0 * scale) as i32;
            let mut ly = list_y;
            let bottom_limit = h - (56.0 * scale) as i32;
            for (i, entry) in pins_list.iter().enumerate() {
                if i < s.pins_scroll {
                    continue;
                }
                if ly + row_hh > bottom_limit {
                    break;
                }
                let label = pin_display_label(entry);
                paint::draw_ellipsis(&mut img, &label, cx + (6.0 * scale) as i32, ly + (row_hh - small_px) / 2, small_px, false, pal.text, cw - (90.0 * scale) as i32);
                let rw = (64.0 * scale) as i32;
                let rx = cx + cw - rw;
                let btn_id = 1000 + i;
                let rb = if s.hover == Some(btn_id) { Color::rgba(255, 69, 58, 230) } else { pal.control_bg };
                let rt = if s.hover == Some(btn_id) { Color::rgb(255, 255, 255) } else { pal.text };
                img.fill_round_rect(rx as f32, ly as f32 + 3.0 * scale, rw as f32, row_hh as f32 - 6.0 * scale, 6.0 * scale, rb);
                img.stroke_round_rect(rx as f32 + 0.5, ly as f32 + 3.0 * scale + 0.5, rw as f32 - 1.0, row_hh as f32 - 6.0 * scale - 1.0, 6.0 * scale, 1.0, pal.control_border);
                paint::draw_center(&mut img, "Remove", rx + rw / 2, ly + (row_hh - small_px) / 2, small_px, false, rt);
                hits.push(Hit { id: btn_id, x: rx, y: ly, w: rw, h: row_hh, kind: HitKind::RemovePin(i) });
                ly += row_hh;
            }
            if pins_list.is_empty() {
                paint::draw_ellipsis(&mut img, "No pinned apps — the Dock shows Launchpad, Spotlight, Settings and Recycle Bin.", cx, list_y, small_px, false, pal.text_dim, cw);
            }
            // Mouse wheel scrolls the list.
        }
        Page::System => {
            let (y, _) = next_row(&mut cy, &mut row_index, row_h);
            toggle_row(&mut img, "Start Floating Dock with Windows", "Adds Floating Dock to your sign-in (HKCU\\...\\Run)", s.cfg.autostart, cx, y, cw, body_px, small_px, row_h, &pal, s.hover == Some(row_index - 1));
            hits.push(Hit { id: row_index - 1, x: cx, y, w: cw, h: row_h, kind: HitKind::Toggle("autostart") });
            let (y, _) = next_row(&mut cy, &mut row_index, row_h);
            paint::draw(&mut img, &format!("Version 1.0  ·  Windows build {}", windows_build()), cx, y + (row_h - body_px) / 2, body_px, false, pal.text_dim);
            let (y, _) = next_row(&mut cy, &mut row_index, row_h);
            paint::draw(&mut img, "Pure Rust, zero dependencies — no telemetry, no network, no background services.", cx, y + (row_h - body_px) / 2, small_px, false, pal.text_dim);
            let (y, _) = next_row(&mut cy, &mut row_index, row_h);
            let bw = (150.0 * scale) as i32;
            let bh = (30.0 * scale) as i32;
            img.fill_round_rect(cx as f32, y as f32 + 4.0, bw as f32, bh as f32, 7.0 * scale, pal.control_bg);
            img.stroke_round_rect(cx as f32 + 0.5, y as f32 + 4.5, bw as f32 - 1.0, bh as f32 - 1.0, 7.0 * scale, 1.0, pal.control_border);
            let (_, th) = paint::measure("About This PC", small_px, false);
            paint::draw_center(&mut img, "About This PC", cx + bw / 2, y + 4 + (bh - th) / 2, small_px, false, pal.text);
            hits.push(Hit { id: 400, x: cx, y: y + 4, w: bw, h: bh, kind: HitKind::Button("about") });
        }
    }

    // Status toast (bottom-right of the content area).
    if !s.status.is_empty() && now_ms() < s.status_until {
        let (tw, th) = paint::measure(&s.status, small_px, false);
        let bw = tw + (24.0 * scale) as i32;
        let bh = th + (12.0 * scale) as i32;
        let bx = w - bw - (20.0 * scale) as i32;
        let by = h - bh - (18.0 * scale) as i32;
        img.shadow_round_rect(bx as f32, by as f32, bw as f32, bh as f32, 8.0 * scale, 5.0 * scale, pal.shadow);
        img.fill_round_rect(bx as f32, by as f32, bw as f32, bh as f32, 8.0 * scale, pal.accent);
        paint::draw(&mut img, &s.status, bx + (12.0 * scale) as i32, by + (bh - th) / 2, small_px, true, Color::rgb(255, 255, 255));
    }

    s.layered.img = img;
    s.layered.present();
    // Store hit boxes in thread-local scratch for event handling.
    HITS.with(|h| *h.borrow_mut() = hits);
}

thread_local! {
    static HITS: RefCell<Vec<Hit>> = const { RefCell::new(Vec::new()) };
}

fn row_label(img: &mut Image, title: &str, detail: String, cx: i32, y: i32, cw: i32, body_px: i32, small_px: i32, pal: &Palette) {
    paint::draw(img, title, cx, y, body_px, true, pal.text);
    let detail_x = cx + paint::text_width(title, body_px, true) + 14;
    paint::draw_ellipsis(img, &detail, detail_x, y + 1, small_px, false, pal.text_dim, (cx + cw - detail_x).max(40));
}

fn toggle_row(img: &mut Image, title: &str, detail: &str, on: bool, cx: i32, y: i32, cw: i32, body_px: i32, small_px: i32, row_h: i32, pal: &Palette, _hovered: bool) {
    let (_, th) = paint::measure(title, body_px, true);
    let (_, dh) = paint::measure(detail, small_px, false);
    let total = th + 2 + dh;
    let ty = y + (row_h - total) / 2;
    paint::draw_ellipsis(img, title, cx, ty, body_px, true, pal.text, cw - 70);
    paint::draw_ellipsis(img, detail, cx, ty + th + 2, small_px, false, pal.text_dim, cw - 70);
    // Switch on the right.
    let sw_w = 44.0;
    let sw_h = 24.0;
    let sx = (cx + cw) as f32 - 60.0;
    let sy = y as f32 + (row_h as f32 - sw_h) * 0.5;
    let track = if on { pal.accent } else { pal.control_border };
    img.fill_round_rect(sx, sy, sw_w, sw_h, sw_h * 0.5, track);
    let knob_x = if on { sx + sw_w - sw_h * 0.5 } else { sx + sw_h * 0.5 };
    img.shadow_round_rect(knob_x - sw_h * 0.42, sy + sw_h * 0.08, sw_h * 0.84, sw_h * 0.84, sw_h * 0.42, 1.5, pal.shadow);
    img.fill_circle(knob_x, sy + sw_h * 0.5, sw_h * 0.42, Color::rgb(255, 255, 255));
}

/// Native Open-file dialog for picking an app to pin (comdlg32). The
/// always-on-top Settings window is hidden while the dialog is up so the
/// dialog is not covered by it.
fn pick_app_dialog(owner: HWND) -> Option<String> {
    unsafe {
        ShowWindow(owner, SW_HIDE);
        let mut buf = vec![0u16; 1024];
        let filter: Vec<u16> = "Programs (*.exe;*.lnk;*.bat;*.cmd;*.msc)\0*.exe;*.lnk;*.bat;*.cmd;*.msc\0All files (*.*)\0*.*\0\0".encode_utf16().collect();
        let title: Vec<u16> = "Pin an app to the Dock".encode_utf16().chain(std::iter::once(0)).collect();
        let mut ofn = OPENFILENAMEW::default();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = owner;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.nFilterIndex = 1;
        ofn.lpstrFile = buf.as_mut_ptr();
        ofn.nMaxFile = buf.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        ofn.Flags = 0x0000_0800 | 0x0000_1000 | 0x0000_0008; // FILEMUSTEXIST | PATHMUSTEXIST | NOCHANGEDIR
        let ok = GetOpenFileNameW(&mut ofn) != 0;
        ShowWindow(owner, SW_SHOW);
        if !ok {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
        if len == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..len]))
    }
}

/// Human label for a pins= entry.
fn pin_display_label(entry: &str) -> String {
    let lower = entry.to_ascii_lowercase();
    match lower.as_str() {
        "recycle" => "Recycle Bin".to_string(),
        "launchpad" => "Launchpad".to_string(),
        "spotlight" => "Spotlight".to_string(),
        "settings" => "Settings".to_string(),
        _ => {
            if let Some(page) = lower.strip_prefix("settings:") {
                return format!("Settings — {}", page);
            }
            if let Some(cmd) = entry.strip_prefix("cmd:") {
                return format!("Command: {cmd}");
            }
            crate::win::util::display_name(entry)
        }
    }
}

fn hit_at(x: i32, y: i32) -> Option<Hit> {
    HITS.with(|h| h.borrow().iter().find(|hit| x >= hit.x && x < hit.x + hit.w && y >= hit.y && y < hit.y + hit.h).cloned())
}

fn apply_toggle(s: &mut SettingsWindow, key: &str) {
    match key {
        "dock_magnification" => s.cfg.dock_magnification = !s.cfg.dock_magnification,
        "dock_autohide" => s.cfg.dock_autohide = !s.cfg.dock_autohide,
        "bounce" => s.cfg.bounce = !s.cfg.bounce,
        "show_menubar" => s.cfg.show_menubar = !s.cfg.show_menubar,
        "show_clock" => s.cfg.show_clock = !s.cfg.show_clock,
        "show_battery" => s.cfg.show_battery = !s.cfg.show_battery,
        "autostart" => s.cfg.autostart = !s.cfg.autostart,
        _ => {}
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: UINT, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            if w == TIMER {
                // Keep the status toast tidy while the window is open.
                SETTINGS.with(|s| {
                    let mut guard = s.borrow_mut();
                    if let Some(s) = guard.as_mut() {
                        if s.visible && !s.status.is_empty() && now_ms() >= s.status_until {
                            s.status.clear();
                            HITS.with(|h| *h.borrow_mut() = Vec::new());
                        }
                    }
                });
            }
            0
        }
        WM_MOUSEMOVE => {
            let x = (l & 0xFFFF) as i16 as i32;
            let y = ((l >> 16) & 0xFFFF) as i16 as i32;
            SETTINGS.with(|s| {
                let mut guard = s.borrow_mut();
                let Some(s) = guard.as_mut() else { return };
                let sw = sidebar_w(s.scale);
                let mut need = false;
                // Sidebar hover
                let new_side = if x < sw {
                    let list_y = (58.0 * s.scale) as i32;
                    let item_h = (34.0 * s.scale) as i32 + (2.0 * s.scale) as i32;
                    if y >= list_y {
                        let idx = ((y - list_y) / item_h.max(1)) as usize;
                        if idx < PAGES.len() { Some(idx) } else { None }
                    } else {
                        None
                    }
                } else {
                    None
                };
                if new_side != s.sidebar_hover {
                    s.sidebar_hover = new_side;
                    need = true;
                }
                if let Some((sx0, sy0, wx0, wy0)) = s.drag_win {
                    let mut pt = POINT::default();
                    unsafe { GetCursorPos(&mut pt) };
                    let nx = wx0 + (pt.x - sx0);
                    let ny = wy0 + (pt.y - sy0);
                    if nx != s.layered.x || ny != s.layered.y {
                        s.layered.set_pos(nx, ny);
                        s.layered.present();
                    }
                    return;
                }
                // Hover feedback on the traffic lights.
                let r2 = (7.0 * s.scale).powi(2);
                let tl_y = 20.0 * s.scale;
                let mut new_button_hover: Option<usize> = None;
                if (x as f32 - 20.0 * s.scale).powi(2) + (y as f32 - tl_y).powi(2) <= r2 {
                    new_button_hover = Some(9001);
                } else if (x as f32 - 40.0 * s.scale).powi(2) + (y as f32 - tl_y).powi(2) <= r2 {
                    new_button_hover = Some(9002);
                }
                let prev_hover = s.hover;
                if let Some(idv) = new_button_hover {
                    if prev_hover != Some(idv) {
                        s.hover = Some(idv);
                        render(s);
                    }
                    return;
                } else if matches!(prev_hover, Some(9001) | Some(9002)) {
                    s.hover = None;
                    render(s);
                }
                if s.drag_slider {
                    let track_x0 = (sw + (34.0 * s.scale) as i32 + (190.0 * s.scale) as i32) as f32;
                    let track_w = (240.0 * s.scale) as f32;
                    let t = ((x as f32 - track_x0) / track_w).clamp(0.0, 1.0);
                    let new_size = (32.0 + t * 96.0).round() as u32;
                    if new_size != s.cfg.dock_icon_size {
                        s.cfg.dock_icon_size = new_size.clamp(32, 128);
                        let _ = config::save(&s.cfg);
                        unsafe {
                            let root = super::app::root_hwnd();
                            if root != 0 {
                                PostMessageW(root, WM_FD_RELOAD, 0, 0);
                            }
                        }
                        need = true;
                    }
                }
                let h = hit_at(x, y);
                let new_hover = h.as_ref().map(|h| h.id);
                if new_hover != s.hover {
                    s.hover = new_hover;
                    need = true;
                }
                if need {
                    render(s);
                }
            });
            0
        }
        WM_LBUTTONDOWN => {
            let x = (l & 0xFFFF) as i16 as i32;
            let y = ((l >> 16) & 0xFFFF) as i16 as i32;
            SETTINGS.with(|s| {
                let mut guard = s.borrow_mut();
                let Some(s) = guard.as_mut() else { return };
                if let Some(h) = hit_at(x, y) {
                    if let HitKind::Slider = h.kind {
                        s.drag_slider = true;
                    }
                    return;
                }
                // Title bar drag (top 44 logical px).
                if y < (44.0 * s.scale) as i32 {
                    let mut pt = POINT::default();
                    unsafe { GetCursorPos(&mut pt) };
                    s.drag_win = Some((pt.x, pt.y, s.layered.x, s.layered.y));
                }
            });
            0
        }
        WM_LBUTTONUP => {
            let x = (l & 0xFFFF) as i16 as i32;
            let y = ((l >> 16) & 0xFFFF) as i16 as i32;
            SETTINGS.with(|s| {
                let mut guard = s.borrow_mut();
                let Some(s) = guard.as_mut() else { return };
                let was_drag = s.drag_slider;
                s.drag_slider = false;
                s.drag_win = None;
                if was_drag {
                    return;
                }
                if let Some(h) = hit_at(x, y) {
                    match h.kind.clone() {
                        HitKind::RemovePin(i) => {
                            let mut list = s.cfg.pins.clone().unwrap_or_else(|| crate::win::window::default_pin_strings());
                            if i < list.len() {
                                list.remove(i);
                                s.cfg.pins = Some(list);
                                set_dirty(s);
                                render(s);
                            }
                        }
                        HitKind::Nav(page) => {
                            s.page = page;
                            s.pins_scroll = 0;
                            render(s);
                        }
                        HitKind::Toggle(key) => {
                            apply_toggle(s, key);
                            set_dirty(s);
                            render(s);
                        }
                        HitKind::Theme(theme) => {
                            s.cfg.theme = theme;
                            s.pal = current_palette(&s.cfg);
                            set_dirty(s);
                            render(s);
                        }
                        HitKind::Button(kind) => match kind {
                            "search_win_s" => {
                                s.cfg.search_hotkey = "win+s".into();
                                set_dirty(s);
                                render(s);
                            }
                            "search_ctrl_alt_space" => {
                                s.cfg.search_hotkey = "ctrl+alt+space".into();
                                set_dirty(s);
                                render(s);
                            }
                            "launchpad_f4" => {
                                s.cfg.launchpad_hotkey = "f4".into();
                                set_dirty(s);
                                render(s);
                            }
                            "launchpad_none" => {
                                s.cfg.launchpad_hotkey = "none".into();
                                set_dirty(s);
                                render(s);
                            }
                            "add_pin" => {
                                if let Some(path) = pick_app_dialog(s.layered.hwnd) {
                                    let mut list = s.cfg.pins.clone().unwrap_or_else(|| crate::win::window::default_pin_strings());
                                    if !list.iter().any(|p| p.eq_ignore_ascii_case(&path)) {
                                        // Insert before the Recycle Bin so it stays last.
                                        let pos = list.iter().position(|p| p.eq_ignore_ascii_case("recycle")).unwrap_or(list.len());
                                        list.insert(pos, path.clone());
                                        s.cfg.pins = Some(list);
                                        set_dirty(s);
                                    }
                                    s.status = format!("Pinned {}", crate::win::util::display_name(&path));
                                    s.status_until = now_ms() + 3000;
                                    render(s);
                                }
                            }
                            "open_config" => {
                                let path = crate::config::config_path();
                                let dir = match path.rfind('\\') {
                                    Some(i) => path[..i].to_string(),
                                    None => path,
                                };
                                shellops::open(&dir);
                            }
                            "about" => shellops::about_this_pc(),
                            "close" => {
                                close();
                                return;
                            }
                            "minimize" => {
                                unsafe {
                                    ShowWindow(s.layered.hwnd, SW_MINIMIZE);
                                }
                            }
                            _ => {}
                        },
                        HitKind::Slider => {}
                    }
                }
            });
            0
        }
        WM_MOUSEWHEEL => {
            // Scroll the Dock apps list.
            let delta = ((w >> 16) & 0xFFFF) as i16 as i32;
            SETTINGS.with(|s| {
                let mut guard = s.borrow_mut();
                if let Some(s) = guard.as_mut() {
                    if s.page == Page::Pins {
                        let total = s.cfg.pins.as_ref().map(|p| p.len()).unwrap_or(4);
                        let step = if delta < 0 { 1usize } else { 0usize };
                        let before = s.pins_scroll;
                        if delta < 0 {
                            s.pins_scroll = (s.pins_scroll + step).min(total.saturating_sub(1));
                        } else {
                            s.pins_scroll = s.pins_scroll.saturating_sub(1);
                        }
                        if s.pins_scroll != before {
                            render(s);
                        }
                    }
                }
            });
            0
        }
        WM_KILLFOCUS => {
            // Keep the window open when it loses focus (it is a normal settings UI).
            0
        }
        WM_CLOSE => {
            close();
            0
        }
        WM_ACTIVATE => {
            if (w & 0xFFFF) as u32 == WA_INACTIVE {
                SETTINGS.with(|s| {
                    let mut guard = s.borrow_mut();
                    if let Some(s) = guard.as_mut() {
                        s.drag_slider = false;
                    }
                });
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

thread_local! {
    static PAGE_INDEX: RefCell<usize> = const { RefCell::new(0) };
}
