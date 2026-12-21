//! Launchpad — a full-screen app grid (F4) with paging and instant filtering.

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

pub const CLASS: &str = "FloatingDockLaunchpad";

struct Launchpad {
    layered: Layered,
    pal: Palette,
    scale: f32,
    width: i32,
    height: i32,
    apps: Vec<shellops::StartApp>,
    filter: String,
    page: usize,
    icons: IconCache,
    visible: bool,
    loaded: bool,
    cols: usize,
    rows: usize,
}

thread_local! {
    static LP: RefCell<Option<Box<Launchpad>>> = const { RefCell::new(None) };
}

fn cell_size(scale: f32) -> i32 {
    (128.0 * scale).round() as i32
}

fn icon_size(scale: f32) -> i32 {
    (64.0 * scale).round() as i32
}

pub fn init() {
    let cfg = crate::config::load();
    let pal = current_palette(&cfg);
    let scale = render::primary_scale();
    let area = render::primary_monitor_rect();
    let w = area.width();
    let h = area.height();
    let Some(mut layered) = render::create_focus_layered(CLASS, "Launchpad", w, h, wndproc) else {
        return;
    };
    layered.resize(w, h);
    let lp = Launchpad {
        layered,
        pal,
        scale,
        width: w,
        height: h,
        apps: Vec::new(),
        filter: String::new(),
        page: 0,
        icons: IconCache::new(),
        visible: false,
        loaded: false,
        cols: 1,
        rows: 1,
    };
    LP.with(|s| *s.borrow_mut() = Some(Box::new(lp)));
}

pub fn toggle() {
    let visible = LP.with(|s| s.borrow().as_ref().map(|s| s.visible).unwrap_or(false));
    if visible {
        hide();
    } else {
        show();
    }
}

pub fn show() {
    LP.with(|s| {
        let mut guard = s.borrow_mut();
        let Some(s) = guard.as_mut() else { return };
        if s.visible {
            return;
        }
        if !s.loaded {
            s.apps = shellops::start_menu_apps();
            s.loaded = true;
        }
        let area = render::primary_monitor_rect();
        s.width = area.width();
        s.height = area.height();
        s.layered.resize(s.width, s.height);
        s.layered.set_pos(area.left, area.top);
        let cs = cell_size(s.scale);
        let margin_x = (cs as f32 * 0.7) as i32;
        let margin_y = (72.0 * s.scale) as i32;
        s.cols = (((s.width - margin_x) / cs).clamp(1, 12)) as usize;
        s.rows = (((s.height - margin_y * 2) / cs).clamp(1, 8)) as usize;
        s.page = 0;
        s.filter.clear();
        s.visible = true;
        render(s);
        s.layered.show_focus();
        s.layered.bring_to_top();
        force_foreground(s.layered.hwnd);
    });
}

pub fn hide() {
    LP.with(|s| {
        let mut guard = s.borrow_mut();
        if let Some(s) = guard.as_mut() {
            s.visible = false;
            s.layered.hide();
        }
    });
}

fn filtered(s: &Launchpad) -> Vec<shellops::StartApp> {
    if s.filter.is_empty() {
        return s.apps.clone();
    }
    let f = s.filter.to_lowercase();
    s.apps.iter().filter(|a| a.name.to_lowercase().contains(&f)).cloned().collect()
}

fn render(s: &mut Launchpad) {
    let scale = s.scale;
    let _pal = s.pal;
    let w = s.width;
    let h = s.height;
    let mut img = std::mem::replace(&mut s.layered.img, Image::new(1, 1));
    if img.w != w || img.h != h {
        img = Image::new(w, h);
    }
    // Blurred-looking dim backdrop (a dark vertical gradient with vignette).
    let top = Color::rgba(18, 20, 28, 200);
    let bottom = Color::rgba(10, 12, 18, 220);
    img.fill_round_rect_grad(0.0, 0.0, w as f32, h as f32, 0.0, top, bottom);
    // Subtle highlight band at the top.
    img.fill_rect_hgrad(0, 0, w, (60.0 * scale) as i32, Color::rgba(255, 255, 255, 10), Color::rgba(255, 255, 255, 0));

    // Filter bar.
    let field_h = (42.0 * scale) as i32;
    let field_w = (420.0 * scale) as i32;
    let fx = (w - field_w) / 2;
    let fy = (34.0 * scale) as i32;
    img.fill_round_rect(fx as f32, fy as f32, field_w as f32, field_h as f32, field_h as f32 * 0.5, Color::rgba(255, 255, 255, 34));
    img.stroke_round_rect(fx as f32 + 0.5, fy as f32 + 0.5, field_w as f32 - 1.0, field_h as f32 - 1.0, field_h as f32 * 0.5, 1.0, Color::rgba(255, 255, 255, 40));
    glyphs::search(&mut img, fx as f32 + 24.0 * scale, fy as f32 + field_h as f32 * 0.5, 16.0 * scale, Color::rgba(255, 255, 255, 150));
    let fpx = (15.0 * scale).round() as i32;
    if s.filter.is_empty() {
        let (_, th) = paint::measure("Search", fpx, false);
        paint::draw(&mut img, "Search", fx + (46.0 * scale) as i32, fy + (field_h - th) / 2, fpx, false, Color::rgba(255, 255, 255, 110));
    } else {
        let (_, th) = paint::measure(&s.filter, fpx, false);
        paint::draw_ellipsis(&mut img, &s.filter, fx + (46.0 * scale) as i32, fy + (field_h - th) / 2, fpx, false, Color::rgb(255, 255, 255), field_w - (70.0 * scale) as i32);
    }

    let apps = filtered(s);
    let cs = cell_size(scale);
    let isz = icon_size(scale);
    let _margin_x = (cs as f32 * 0.7) as i32;
    let _margin_y = (72.0 * scale) as i32;
    let cols = s.cols.max(1);
    let rows = s.rows.max(1);
    let per_page = cols * rows;
    let pages = (apps.len() + per_page - 1) / per_page;
    if pages > 0 && s.page >= pages {
        s.page = pages - 1;
    }
    let start = s.page * per_page;
    let grid_w = (cols as i32) * cs;
    let origin_x = (w - grid_w) / 2;
    let origin_y = fy + field_h + (40.0 * scale) as i32;
    let label_px = (12.5 * scale).round() as i32;
    let count = apps.len().min(per_page);
    let list: Vec<shellops::StartApp> = apps.iter().skip(start).take(count).cloned().collect();
    for (i, app) in list.iter().enumerate() {
        let col = i % cols;
        let row = i / cols;
        let x0 = origin_x + col as i32 * cs;
        let y0 = origin_y + row as i32 * cs;
        let cx = x0 + cs / 2;
        let icon = s.icons.icon_for(&app.path, isz);
        img.draw_image(&icon, cx - isz / 2, y0 + (cs - isz) / 2 - (10.0 * scale) as i32, 1.0);
        let (_, th) = paint::measure(&app.name, label_px, false);
        let ly = y0 + cs - th - (4.0 * scale) as i32;
        let maxw = cs - (12.0 * scale) as i32;
        let name = &app.name;
        let tw = paint::text_width(name, label_px, false);
        if tw <= maxw {
            paint::draw_center(&mut img, name, cx, ly, label_px, false, Color::rgba(255, 255, 255, 235));
        } else {
            paint::draw_ellipsis(&mut img, name, x0 + (6.0 * scale) as i32, ly, label_px, false, Color::rgba(255, 255, 255, 235), maxw);
        }
    }
    if list.is_empty() {
        let msg = if s.apps.is_empty() { "No Start Menu apps found" } else { "No apps match your search" };
        let mpx = (17.0 * scale).round() as i32;
        let (_, th) = paint::measure(msg, mpx, false);
        paint::draw_center(&mut img, msg, w / 2, h / 2 - th / 2, mpx, false, Color::rgba(255, 255, 255, 160));
    }

    // Page dots.
    if pages > 1 {
        let dot_r = 3.5 * scale;
        let gap = 14.0 * scale;
        let total = (pages as f32 - 1.0) * gap;
        let cy = h as f32 - (30.0 * scale);
        for p in 0..pages {
            let dx = w as f32 * 0.5 - total * 0.5 + p as f32 * gap;
            let c = if p == s.page { Color::rgba(255, 255, 255, 235) } else { Color::rgba(255, 255, 255, 90) };
            img.fill_circle(dx, cy, dot_r, c);
        }
    }
    // Hint at the bottom.
    let hint = "Click an app to open · Esc or F4 to close · ←/→ to change page";
    let hpx = (12.0 * scale).round() as i32;
    let (_, hh) = paint::measure(hint, hpx, false);
    paint::draw_center(&mut img, hint, w / 2, h - hh - (8.0 * scale) as i32, hpx, false, Color::rgba(255, 255, 255, 70));

    s.layered.img = img;
    s.layered.present();
}

fn open_at(s: &mut Launchpad, x: i32, y: i32) {
    let apps = filtered(s);
    let cs = cell_size(s.scale);
    let margin_y = (72.0 * s.scale) as i32;
    let field_h = (42.0 * s.scale) as i32;
    let fy = (34.0 * s.scale) as i32;
    let cols = s.cols.max(1);
    let grid_w = (cols as i32) * cs;
    let origin_x = (s.width - grid_w) / 2;
    let origin_y = fy + field_h + (40.0 * s.scale) as i32;
    let _ = margin_y;
    if x < origin_x || y < origin_y {
        return;
    }
    let col = ((x - origin_x) / cs) as usize;
    let row = ((y - origin_y) / cs) as usize;
    if col >= cols {
        return;
    }
    let per_page = s.cols.max(1) * s.rows.max(1);
    let idx = s.page * per_page + row * cols + col;
    if let Some(app) = apps.get(idx) {
        let path = app.path.clone();
        hide();
        shellops::open(&path);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: UINT, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_CHAR => {
            let ch = w as u32;
            if let Some(c) = char::from_u32(ch) {
                if !c.is_control() {
                    LP.with(|s| {
                        let mut guard = s.borrow_mut();
                        if let Some(s) = guard.as_mut() {
                            if s.filter.chars().count() < 60 {
                                s.filter.push(c);
                                s.page = 0;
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
                    hide();
                }
                0x24 => {
                    // Home: page 0
                    LP.with(|s| {
                        let mut guard = s.borrow_mut();
                        if let Some(s) = guard.as_mut() {
                            s.page = 0;
                            render(s);
                        }
                    });
                }
                0x23 => {
                    // End: last page
                    LP.with(|s| {
                        let mut guard = s.borrow_mut();
                        if let Some(s) = guard.as_mut() {
                            let per = s.cols.max(1) * s.rows.max(1);
                            let pages = (filtered(s).len() + per - 1) / per;
                            s.page = pages.saturating_sub(1);
                            render(s);
                        }
                    });
                }
                0x27 => {
                    // Right arrow
                    LP.with(|s| {
                        let mut guard = s.borrow_mut();
                        if let Some(s) = guard.as_mut() {
                            let per = s.cols.max(1) * s.rows.max(1);
                            let pages = (filtered(s).len() + per - 1) / per;
                            if s.page + 1 < pages {
                                s.page += 1;
                                render(s);
                            }
                        }
                    });
                }
                0x25 => {
                    // Left arrow
                    LP.with(|s| {
                        let mut guard = s.borrow_mut();
                        if let Some(s) = guard.as_mut() {
                            if s.page > 0 {
                                s.page -= 1;
                                render(s);
                            }
                        }
                    });
                }
                0x0D => {
                    // Enter opens the first match.
                    LP.with(|s| {
                        let mut guard = s.borrow_mut();
                        if let Some(s) = guard.as_mut() {
                            if let Some(app) = filtered(s).first().cloned() {
                                hide();
                                shellops::open(&app.path);
                            }
                        }
                    });
                }
                0x08 => {
                    LP.with(|s| {
                        let mut guard = s.borrow_mut();
                        if let Some(s) = guard.as_mut() {
                            s.filter.pop();
                            s.page = 0;
                            render(s);
                        }
                    });
                }
                _ => {}
            }
            0
        }
        WM_LBUTTONUP => {
            let x = (l & 0xFFFF) as i16 as i32;
            let y = ((l >> 16) & 0xFFFF) as i16 as i32;
            LP.with(|s| {
                let mut guard = s.borrow_mut();
                if let Some(s) = guard.as_mut() {
                    open_at(s, x, y);
                }
            });
            0
        }
        WM_RBUTTONUP => {
            hide();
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
