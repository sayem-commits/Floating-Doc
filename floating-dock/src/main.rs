//! Floating Dock — a macOS-style desktop for Windows 10/11 in pure Rust.
//!
//! Zero dependencies by design: the Win32 bindings are hand written (see
//! `src/win/ffi.rs`), the renderer is a small software rasteriser (`src/gfx.rs`)
//! and the geometry/maths is unit tested without Windows.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Win32 bindings are declared as a complete, self-documenting surface; not
// every prototype/constant is used by every feature.
#![allow(dead_code)]
#![allow(non_snake_case)]
#![allow(clippy::all)]

mod config;
mod gfx;
mod layout;

#[cfg(windows)]
mod win {
    pub mod app;
    pub mod ffi;
    pub mod glyphs;
    pub mod icon;
    pub mod launchpad;
    pub mod menubar;
    pub mod paint;
    pub mod render;
    pub mod search;
    pub mod settings_ui;
    pub mod shellops;
    pub mod theme;
    pub mod tray;
    pub mod util;
    pub mod window;
}

fn main() {
    #[cfg(windows)]
    {
        crate::win::app::run();
    }
    #[cfg(not(windows))]
    {
        eprintln!(
            "Floating Dock runs on Windows 10/11. Run `cargo test` on this platform to test the shared logic."
        );
    }
}
