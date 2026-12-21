//! Text rendering into the software rasteriser.
//!
//! GDI draws glyphs (with ClearType/grayscale anti-aliasing) onto a tiny
//! temporary 32-bit DIB and the result is composited into a `gfx::Image` with
//! proper source-over alpha. Layout stays pixel-exact because measurements use
//! the same font objects GDI uses for drawing.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::gfx::{Color, Image};

use super::ffi::*;
use super::util::to_wide_raw;


#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct FontKey {
    pub px: i32,
    pub bold: bool,
}

impl FontKey {
    pub fn of(px: i32, weight: i32) -> FontKey {
        FontKey { px: px.max(8), bold: weight >= 600 }
    }
}

pub const FAMILY: &str = "Segoe UI";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

struct Gdi {
    screen_dc: HDC,
}

impl Drop for Gdi {
    fn drop(&mut self) {
        if self.screen_dc != 0 {
            unsafe { ReleaseDC(0, self.screen_dc) };
        }
    }
}

thread_local! {
    static GDI: RefCell<Option<Gdi>> = const { RefCell::new(None) };
    static FONTS: RefCell<HashMap<FontKey, HFONT>> = RefCell::new(HashMap::new());
}

fn screen_dc() -> HDC {
    GDI.with(|g| {
        let mut g = g.borrow_mut();
        if g.is_none() {
            unsafe {
                *g = Some(Gdi { screen_dc: GetDC(0) });
            }
        }
        g.as_ref().map(|x| x.screen_dc).unwrap_or(0)
    })
}

fn font_for(key: FontKey) -> HFONT {
    FONTS.with(|f| {
        let mut map = f.borrow_mut();
        if let Some(&h) = map.get(&key) {
            return h;
        }
        let face = to_wide_raw(FAMILY);
        let h = unsafe {
            CreateFontW(
                -key.px, // height (negative = character height)
                0,
                0,
                0,
                if key.bold { FW_SEMIBOLD } else { 400 },
                0,
                0,
                0,
                DEFAULT_CHARSET,
                0,
                0,
                CLEARTYPE_QUALITY,
                0,
                face.as_ptr(),
            )
        };
        map.insert(key, h);
        h
    })
}

/// Measure a string's width and height in pixels.
pub fn measure(text: &str, px: i32, bold: bool) -> (i32, i32) {
    if text.is_empty() {
        return (0, px + 4);
    }
    let dc = screen_dc();
    if dc == 0 {
        return ((text.chars().count() as i32 * px * 6) / 10, px + 4);
    }
    let font = font_for(FontKey { px: px.max(8), bold });
    let w = to_wide_raw(text);
    unsafe {
        let old = SelectObject(dc, font);
        let mut size = SIZE::default();
        GetTextExtentPoint32W(dc, w.as_ptr(), w.len() as i32, &mut size);
        SelectObject(dc, old);
        let height = if size.cy > 0 { size.cy } else { px + 4 };
        (size.cx.max(0), height)
    }
}

/// Width only (common case).
pub fn text_width(text: &str, px: i32, bold: bool) -> i32 {
    measure(text, px, bold).0
}

/// Draw `text` at pixel position (x, y_baseline_top) into `img`.
/// `px` is the font's character height in physical pixels.
/// Returns the drawn width.
pub fn draw(img: &mut Image, text: &str, x: i32, y: i32, px: i32, bold: bool, color: Color) -> i32 {
    if text.is_empty() || color.a() == 0 || px < 4 {
        return 0;
    }
    let (tw, th) = measure(text, px, bold);
    if tw <= 0 {
        return 0;
    }
    let pad = 2;
    let dw = tw + pad * 2;
    let dh = th + pad * 2;
    let dc = screen_dc();
    if dc == 0 {
        return 0;
    }
    unsafe {
        let mem = CreateCompatibleDC(dc);
        if mem == 0 {
            return 0;
        }
        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as DWORD;
        bmi.bmiHeader.biWidth = dw;
        bmi.bmiHeader.biHeight = -dh;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(mem, &bmi, DIB_RGB_COLORS, &mut bits, 0, 0);
        if bmp == 0 || bits.is_null() {
            DeleteDC(mem);
            return 0;
        }
        let old_bmp = SelectObject(mem, bmp);
        // Transparent background + white text; luminance becomes alpha.
        let font = font_for(FontKey { px: px.max(8), bold });
        let old_font = SelectObject(mem, font);
        let area = (dw * dh) as usize;
        let px_slice = std::slice::from_raw_parts_mut(bits as *mut u32, area);
        px_slice.fill(0);
        SetBkMode(mem, TRANSPARENT);
        SetTextColor(mem, 0x00FF_FFFF);
        let wide = to_wide_raw(text);
        let mut rect = RECT { left: pad, top: pad, right: pad + tw + 2, bottom: dh };
        DrawTextW(mem, wide.as_ptr(), wide.len() as i32, &mut rect, DT_LEFT | DT_TOP | DT_SINGLELINE | DT_NOPREFIX);
        // GDI leaves the DIB with (white * coverage) in BGR and alpha 0 (for
        // ClearType/AA text). Treat red as coverage.
        GdiFlush();
        let mut tmp = Image::new(dw, dh);
        let cr = color.r() as u32;
        let cg = color.g() as u32;
        let cb = color.b() as u32;
        let ca = color.a() as u32;
        for i in 0..area {
            let p = px_slice[i];
            let cov = ((p >> 16) & 0xFF) as u32;
            if cov == 0 {
                continue;
            }
            let a = (cov * ca / 255).min(255);
            let r = cr * a / 255;
            let g = cg * a / 255;
            let b = cb * a / 255;
            tmp.px[i] = (a << 24) | (r << 16) | (g << 8) | b;
        }
        SelectObject(mem, old_font);
        SelectObject(mem, old_bmp);
        DeleteObject(bmp);
        DeleteDC(mem);
        img.draw_image(&tmp, x - pad, y - pad, 1.0);
    }
    tw
}

/// Draw text clipped to `max_width` with an ellipsis. Returns the width used.
pub fn draw_ellipsis(img: &mut Image, text: &str, x: i32, y: i32, px: i32, bold: bool, color: Color, max_width: i32) -> i32 {
    if max_width <= 0 {
        return 0;
    }
    let (tw, _) = measure(text, px, bold);
    if tw <= max_width {
        return draw(img, text, x, y, px, bold, color);
    }
    let ell = "…";
    let ell_w = text_width(ell, px, bold);
    let mut out = String::new();
    let mut acc = 0;
    for ch in text.chars() {
        let mut probe = out.clone();
        probe.push(ch);
        let w = text_width(&probe, px, bold);
        if w + ell_w > max_width {
            break;
        }
        acc = w;
        out = probe;
    }
    let _ = acc;
    out.push('…');
    let drawn = draw(img, &out, x, y, px, bold, color);
    drawn
}

/// Draw text centred vertically in a row of height `row_h` starting at `row_y`.
pub fn draw_in_row(img: &mut Image, text: &str, x: i32, row_y: i32, row_h: i32, px: i32, bold: bool, color: Color, align: Align, max_w: i32) -> i32 {
    let (_, th) = measure(text, px, bold);
    let ty = row_y + (row_h - th) / 2;
    let x = match align {
        Align::Left => x,
        Align::Center => x - 0,
        Align::Right => x,
    };
    if max_w <= 0 {
        draw(img, text, x, ty, px, bold, color)
    } else {
        draw_ellipsis(img, text, x, ty, px, bold, color, max_w)
    }
}

/// Draw text aligned right ending at `right_x`.
pub fn draw_right(img: &mut Image, text: &str, right_x: i32, y: i32, px: i32, bold: bool, color: Color) -> i32 {
    let w = text_width(text, px, bold);
    draw(img, text, right_x - w, y, px, bold, color);
    w
}

/// Draw text centred horizontally around `cx`.
pub fn draw_center(img: &mut Image, text: &str, cx: i32, y: i32, px: i32, bold: bool, color: Color) -> i32 {
    let w = text_width(text, px, bold);
    draw(img, text, cx - w / 2, y, px, bold, color);
    w
}

/// Draw wrapped text inside a width (returns the height consumed).
pub fn draw_wrapped(img: &mut Image, text: &str, x: i32, y: i32, max_w: i32, px: i32, bold: bool, color: Color, line_gap: i32) -> i32 {
    let mut cy = y;
    for raw_line in text.split('\n') {
        let mut current = String::new();
        for word in raw_line.split_whitespace() {
            let probe = if current.is_empty() { word.to_string() } else { format!("{current} {word}") };
            if !current.is_empty() && text_width(&probe, px, bold) > max_w {
                draw(img, &current, x, cy, px, bold, color);
                cy += px + line_gap;
                current = word.to_string();
            } else {
                current = probe;
            }
        }
        if !current.is_empty() {
            draw(img, &current, x, cy, px, bold, color);
            cy += px + line_gap;
        }
    }
    cy - y
}

#[cfg(test)]
mod tests {
    // Text rendering needs GDI, so tests here only cover pure logic.
    #[test]
    fn font_keys() {
        let a = FontKey::of(14, 400);
        let b = FontKey::of(14, 700);
        assert_ne!(a, b);
        assert!(b.bold);
        assert_eq!(FontKey::of(4, 400).px, 8); // clamped to a readable minimum
    }
}
