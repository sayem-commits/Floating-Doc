//! Layered-window plumbing: everything visible is painted in software into a
//! top-down 32-bit DIB and pushed to screen with `UpdateLayeredWindow`
//! (per-pixel alpha, no flicker, no GPU context in the always-on process).

use std::cell::RefCell;
use std::sync::atomic::{AtomicIsize, Ordering};

use crate::gfx::{Color, Image};

use super::ffi::*;
use super::theme::Palette;
use super::util::to_wide;

pub type WndProc = unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT;

thread_local! {
    static SCRATCH: RefCell<Option<Image>> = const { RefCell::new(None) };
}

/// A transparent layered popup window. Pixels are pushed with per-pixel alpha.
pub struct Layered {
    pub hwnd: HWND,
    pub img: Image,
    pub x: i32,
    pub y: i32,
    memdc: HDC,
    dib: HBITMAP,
    old_bmp: isize,
    bits: *mut u32,
}

impl Layered {
    pub fn new(class_name: &str, w: i32, h: i32, click_through: bool, wndproc: WndProc) -> Option<Layered> {
        let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };
        let class_w = to_wide(class_name);
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as UINT,
            style: 0,
            lpfnWndProc: Some(wndproc),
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
        }
        let mut ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
        if click_through {
            ex |= WS_EX_TRANSPARENT;
        }
        let hwnd = unsafe {
            CreateWindowExW(
                ex,
                class_w.as_ptr(),
                class_w.as_ptr(),
                WS_POPUP,
                0,
                0,
                w.max(1),
                h.max(1),
                0,
                0,
                hinstance,
                std::ptr::null_mut(),
            )
        };
        if hwnd == 0 {
            return None;
        }
        let mut l = Layered {
            hwnd,
            img: Image::new(w, h),
            x: 0,
            y: 0,
            memdc: 0,
            dib: 0,
            old_bmp: 0,
            bits: std::ptr::null_mut(),
        };
        l.resize(w, h);
        Some(l)
    }

    /// (Re)create the backing DIB for the given size.
    pub fn resize(&mut self, w: i32, h: i32) {
        let w = w.max(1);
        let h = h.max(1);
        if self.img.w == w && self.img.h == h && self.memdc != 0 {
            return;
        }
        unsafe {
            if self.memdc != 0 {
                if self.old_bmp != 0 {
                    SelectObject(self.memdc, self.old_bmp);
                }
                if self.dib != 0 {
                    DeleteObject(self.dib);
                }
                DeleteDC(self.memdc);
            }
            let screen = GetDC(0);
            let memdc = CreateCompatibleDC(screen);
            let mut bmi = BITMAPINFO::default();
            bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as DWORD;
            bmi.bmiHeader.biWidth = w;
            bmi.bmiHeader.biHeight = -h;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let dib = CreateDIBSection(memdc, &bmi, DIB_RGB_COLORS, &mut bits, 0, 0);
            let old = SelectObject(memdc, dib);
            ReleaseDC(0, screen);
            self.memdc = memdc;
            self.dib = dib;
            self.old_bmp = old;
            self.bits = bits as *mut u32;
            self.img = Image::new(w, h);
        }
    }

    /// Move the window (no repaint yet).
    pub fn set_pos(&mut self, x: i32, y: i32) {
        self.x = x;
        self.y = y;
    }

    /// Push the current `img` to the screen.
    pub fn present(&mut self) {
        let (w, h) = (self.img.w, self.img.h);
        if self.memdc == 0 || self.bits.is_null() {
            return;
        }
        let n = (w * h) as usize;
        if self.img.px.len() != n {
            return;
        }
        unsafe {
            std::ptr::copy_nonoverlapping(self.img.px.as_ptr(), self.bits, n);
            GdiFlush();
            let screen = GetDC(0);
            let dst = POINT { x: self.x, y: self.y };
            let size = SIZE { cx: w, cy: h };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA };
            UpdateLayeredWindow(self.hwnd, screen, &dst, &size, self.memdc, &src, 0, &blend, ULW_ALPHA);
            ReleaseDC(0, screen);
        }
    }

    pub fn show(&self) {
        unsafe {
            ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }

    pub fn hide(&self) {
        unsafe {
            ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    pub fn is_visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd) != 0 }
    }

    /// Show a focusable layered window and give it keyboard focus.
    pub fn show_focus(&self) {
        unsafe {
            ShowWindow(self.hwnd, SW_SHOWNORMAL);
            // A WS_EX_NOACTIVATE window can never take keyboard input; focus
            // windows are created without it.
            ShowWindow(self.hwnd, SW_SHOW);
            SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }

    /// Enable or disable mouse transparency at runtime.
    pub fn set_click_through(&self, click_through: bool) {
        unsafe {
            let cur = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) as u32;
            let next = if click_through { cur | WS_EX_TRANSPARENT } else { cur & !WS_EX_TRANSPARENT };
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, next as isize);
        }
    }

    pub fn bring_to_top(&self) {
        unsafe {
            SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}

impl Drop for Layered {
    fn drop(&mut self) {
        unsafe {
            if self.memdc != 0 {
                if self.old_bmp != 0 {
                    SelectObject(self.memdc, self.old_bmp);
                }
                if self.dib != 0 {
                    DeleteObject(self.dib);
                }
                DeleteDC(self.memdc);
            }
            if self.hwnd != 0 {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

/// Scratch buffer for composing a panel, reused between frames.
pub fn with_scratch<T>(w: i32, h: i32, f: impl FnOnce(&mut Image) -> T) -> T {
    SCRATCH.with(|s| {
        let mut s = s.borrow_mut();
        let need_new = match s.as_ref() {
            Some(img) => img.w != w || img.h != h,
            None => true,
        };
        if need_new {
            *s = Some(Image::new(w, h));
        }
        let img = s.as_mut().unwrap();
        img.px.fill(0);
        f(img)
    })
}

/// Get the screen work area (excluding the taskbar) of the primary monitor.
pub fn primary_work_area() -> RECT {
    let mut r = RECT::default();
    unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut RECT as *mut _, 0);
    }
    r
}

/// Bounds of the primary monitor (full screen).
pub fn primary_monitor_rect() -> RECT {
    RECT { left: 0, top: 0, right: unsafe { GetSystemMetrics(SM_CXSCREEN) }, bottom: unsafe { GetSystemMetrics(SM_CYSCREEN) } }
}

/// DPI scale factor for the primary monitor (1.0 = 96 DPI).
pub fn primary_scale() -> f32 {
    let dpi = unsafe { GetDpiForSystem() };
    if dpi == 0 {
        1.0
    } else {
        dpi as f32 / 96.0
    }
}

/// Physical pixels for a logical (96-DPI) size.
pub fn scaled(v: f32, scale: f32) -> i32 {
    (v * scale).round() as i32
}

/// Fill a panel backdrop: glass gradient + hairline border + soft shadow.
pub fn draw_panel(img: &mut Image, x: f32, y: f32, w: f32, h: f32, radius: f32, pal: &Palette, shadow: f32) {
    if shadow > 0.0 {
        img.shadow_round_rect(x, y + shadow * 0.25, w, h, radius, shadow, pal.shadow);
    }
    img.fill_round_rect_grad(x, y, w, h, radius, pal.panel_top, pal.panel_bottom);
    img.stroke_round_rect(x + 0.5, y + 0.5, w - 1.0, h - 1.0, radius, 1.0, pal.panel_border);
    let hl = if pal.is_dark() { Color::rgba(255, 255, 255, 34) } else { Color::rgba(255, 255, 255, 180) };
    img.fill_round_rect(x + radius * 0.6, y + 1.0, (w - radius * 1.2).max(0.0), 1.0, 0.5, hl);
}

static NEXT_ID: AtomicIsize = AtomicIsize::new(1);

pub fn next_id() -> isize {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

/// Create and register a focusable layered popup used for dialogs such as
/// Spotlight, Launchpad and Settings which need keyboard focus.
pub fn create_focus_layered(class_name: &str, title: &str, w: i32, h: i32, wndproc: WndProc) -> Option<Layered> {
    let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };
    let class_w = to_wide(class_name);
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as UINT,
        style: 0,
        lpfnWndProc: Some(wndproc),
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
    }
    let title_w = to_wide(title);
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_APPWINDOW,
            class_w.as_ptr(),
            title_w.as_ptr(),
            WS_POPUP,
            0,
            0,
            w.max(1),
            h.max(1),
            0,
            0,
            hinstance,
            std::ptr::null_mut(),
        )
    };
    if hwnd == 0 {
        return None;
    }
    let mut l = Layered {
        hwnd,
        img: Image::new(w, h),
        x: 0,
        y: 0,
        memdc: 0,
        dib: 0,
        old_bmp: 0,
        bits: std::ptr::null_mut(),
    };
    l.resize(w, h);
    Some(l)
}
