//! Icon extraction and caching.
//!
//! Icons are pulled from the shell (as HICONs for any file, shortcut, folder
//! or stock symbol), rasterised through GDI onto a 32-bit premultiplied BGRA
//! DIB, and handed to the software renderer as `gfx::Image`s. Results are
//! cached by (path, size) so the dock costs almost nothing per frame.

use std::collections::HashMap;

use crate::gfx::{Color, Image};

use super::ffi::*;
use super::util::*;

const ICON_FLAGS: UINT = SHGFI_ICON | SHGFI_LARGEICON;

/// A prepared icon at a specific pixel size (already flat BGRA, premultiplied).
#[derive(Clone)]
pub struct CachedIcon {
    pub image: Image,
}

pub struct IconCache {
    map: HashMap<String, CachedIcon>,
    max: usize,
}

impl IconCache {
    pub fn new() -> IconCache {
        IconCache { map: HashMap::new(), max: 512 }
    }

    pub fn clear(&mut self) {
        self.map.clear();
    }

    /// Look up a cached image by key.
    pub fn clone_image(&self, key: &str) -> Option<Image> {
        self.map.get(key).map(|c| c.image.clone())
    }

    /// Insert a pre-rendered image (used for themed dock glyphs).
    pub fn put(&mut self, key: &str, image: Image) {
        if self.map.len() >= self.max {
            self.map.clear();
        }
        self.map.insert(key.to_string(), CachedIcon { image });
    }

    /// Extract + rasterise the icon for `path` at `size` physical pixels.
    pub fn icon_for(&mut self, path: &str, size: i32) -> Image {
        let size = size.max(8).min(512);
        let key = format!("{}#{}", path, size);
        if let Some(img) = self.map.get(&key) {
            return img.image.clone();
        }
        let image = extract_icon(path, size).unwrap_or_else(|| fallback_icon(size));
        if self.map.len() >= self.max {
            self.map.clear();
        }
        self.map.insert(key, CachedIcon { image: image.clone() });
        image
    }

    /// Extract a stock icon (recycle bin, drives, ...).
    pub fn stock_icon(&mut self, id: i32, size: i32) -> Image {
        let key = format!("stock#{}#{}", id, size);
        if let Some(img) = self.map.get(&key) {
            return img.image.clone();
        }
        let image = stock_icon_image(id, size).unwrap_or_else(|| fallback_icon(size));
        if self.map.len() >= self.max {
            self.map.clear();
        }
        self.map.insert(key, CachedIcon { image: image.clone() });
        image
    }
}

/// Extract the icon of any file/folder using SHGetFileInfoW, then rasterise.
pub fn extract_icon(path: &str, size: i32) -> Option<Image> {
    let w = to_wide(path);
    let mut info = SHFILEINFOW::default();
    // Real icons for files that exist (exe/lnk/folders); the extension-based
    // fallback only when the path is virtual.
    let flags = if path_exists(path) { ICON_FLAGS } else { ICON_FLAGS | SHGFI_USEFILEATTRIBUTES };
    let ok = unsafe { SHGetFileInfoW(w.as_ptr(), 0, &mut info, std::mem::size_of::<SHFILEINFOW>() as UINT, flags) };
    if ok == 0 || info.hIcon == 0 {
        return None;
    }
    let img = hicon_to_image(info.hIcon, size);
    unsafe { DestroyIcon(info.hIcon) };
    img
}

/// Stock shell icons (e.g. `SIID_RECYCLER`).
pub fn stock_icon_image(id: i32, size: i32) -> Option<Image> {
    let mut info = SHSTOCKICONINFO::default();
    let rc = unsafe { SHGetStockIconInfo(id, SHGFI_ICON | SHGFI_LARGEICON, &mut info) };
    if rc != 0 || info.hIcon == 0 {
        return None;
    }
    let img = hicon_to_image(info.hIcon, size);
    unsafe { DestroyIcon(info.hIcon) };
    img
}

/// Rasterise an HICON into a premultiplied BGRA image of `size`×`size`.
pub fn hicon_to_image(hicon: HICON, size: i32) -> Option<Image> {
    if hicon == 0 || size <= 0 {
        return None;
    }
    unsafe {
        let screen_dc = GetDC(0);
        if screen_dc == 0 {
            return None;
        }
        let dc = CreateCompatibleDC(screen_dc);
        if dc == 0 {
            ReleaseDC(0, screen_dc);
            return None;
        }
        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as DWORD;
        bmi.bmiHeader.biWidth = size;
        bmi.bmiHeader.biHeight = -size; // top-down
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, 0, 0);
        if bmp == 0 || bits.is_null() {
            DeleteDC(dc);
            ReleaseDC(0, screen_dc);
            return None;
        }
        let old = SelectObject(dc, bmp);
        // Clear to transparent then draw the icon.
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize);
        for p in pixels.iter_mut() {
            *p = 0;
        }
        let ok = DrawIconEx(dc, 0, 0, hicon, size, size, 0, 0, 0x0003 /* DI_NORMAL */);
        SelectObject(dc, old);
        let mut img = None;
        if ok != 0 {
            let mut out = Image::new(size, size);
            out.px.copy_from_slice(pixels);
            // Some legacy icons carry no alpha channel; GDI then leaves the
            // alpha byte at 0 while writing RGB. Treat any non-black pixel as
            // opaque in that case.
            let any_alpha = out.px.iter().any(|p| (*p >> 24) != 0);
            if !any_alpha {
                for p in out.px.iter_mut() {
                    if (*p & 0x00FF_FFFF) != 0 {
                        *p |= 0xFF00_0000;
                    }
                }
            }
            // GDI hands us straight-alpha BGRA from DrawIconEx on a 32bpp DIB;
            // premultiply so our blending is correct.
            for p in out.px.iter_mut() {
                let a = *p >> 24 & 0xFF;
                if a == 0 {
                    *p = 0;
                } else if a != 255 {
                    let r = (*p >> 16 & 0xFF) * a / 255;
                    let g = (*p >> 8 & 0xFF) * a / 255;
                    let b = (*p & 0xFF) * a / 255;
                    *p = (a << 24) | (r << 16) | (g << 8) | b;
                }
            }
            img = Some(out);
        }
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(0, screen_dc);
        img
    }
}

/// A neutral app icon used when extraction fails (a rounded blue tile).
pub fn fallback_icon(size: i32) -> Image {
    let mut img = Image::new(size, size);
    let s = size as f32;
    img.fill_round_rect_grad(0.0, 0.0, s, s, s * 0.22, Color::rgb(90, 160, 255), Color::rgb(40, 100, 230));
    img.fill_circle(s * 0.5, s * 0.46, s * 0.2, Color::rgba(255, 255, 255, 235));
    img.fill_round_rect(s * 0.28, s * 0.66, s * 0.44, s * 0.1, s * 0.05, Color::rgba(255, 255, 255, 200));
    img
}

/// Make a light "selection glow" plate behind a magnified icon.
pub fn icon_glow(size: i32) -> Image {
    let mut img = Image::new(size, size);
    let s = size as f32;
    img.glow_round_rect(0.0, 0.0, s, s, s * 0.24, s * 0.18, Color::rgba(255, 255, 255, 70));
    img
}

/// Build an image from a raw premultiplied pixel buffer (for tests/previews).
pub fn image_from_premul(w: i32, h: i32, px: Vec<u32>) -> Image {
    Image { w, h, px }
}

/// Extract a bitmap from an already-loaded HICON (used by tray icons).
pub fn icon_from_path(path: &str, size: i32) -> Image {
    let w = to_wide(path);
    let mut hicon: HICON = 0;
    let count = unsafe { PrivateExtractIconsW(w.as_ptr(), 0, size, size, &mut hicon, std::ptr::null_mut(), 1, 0) };
    if count > 0 && hicon != 0 {
        let img = hicon_to_image(hicon, size);
        unsafe { DestroyIcon(hicon) };
        if let Some(img) = img {
            return img;
        }
    }
    fallback_icon(size)
}
