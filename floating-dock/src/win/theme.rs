//! Colours and metrics for the whole app (macOS-inspired palette).

use crate::config::{Config, ThemeSetting};
use crate::gfx::Color;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Light,
    Dark,
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub mode: Mode,
    pub accent: Color,
    /// Translucent panel background (top / bottom of the gradient).
    pub panel_top: Color,
    pub panel_bottom: Color,
    pub panel_border: Color,
    /// Hovered / selected row background.
    pub hover: Color,
    pub selected: Color,
    pub text: Color,
    pub text_dim: Color,
    pub text_faint: Color,
    pub separator: Color,
    /// Opaque window background (Settings, Spotlight, Launchpad).
    pub window_bg: Color,
    pub window_alt: Color,
    pub control_bg: Color,
    pub control_border: Color,
    pub shadow: Color,
    pub danger: Color,
    pub success: Color,
    pub warning: Color,
}

const ACCENT_LIGHT: Color = Color::rgb(0, 122, 255);
const ACCENT_DARK: Color = Color::rgb(10, 132, 255);

pub fn palette(mode: Mode) -> Palette {
    match mode {
        Mode::Light => Palette {
            mode,
            accent: ACCENT_LIGHT,
            panel_top: Color::rgba(250, 250, 252, 190),
            panel_bottom: Color::rgba(238, 240, 244, 200),
            panel_border: Color::rgba(0, 0, 0, 36),
            hover: Color::rgba(0, 0, 0, 22),
            selected: Color::rgba(0, 122, 255, 46),
            text: Color::rgb(28, 28, 30),
            text_dim: Color::rgba(28, 28, 30, 150),
            text_faint: Color::rgba(28, 28, 30, 90),
            separator: Color::rgba(0, 0, 0, 28),
            window_bg: Color::rgb(246, 246, 248),
            window_alt: Color::rgb(255, 255, 255),
            control_bg: Color::rgb(255, 255, 255),
            control_border: Color::rgba(0, 0, 0, 40),
            shadow: Color::rgba(0, 0, 0, 110),
            danger: Color::rgb(255, 59, 48),
            success: Color::rgb(52, 199, 89),
            warning: Color::rgb(255, 159, 10),
        },
        Mode::Dark => Palette {
            mode,
            accent: ACCENT_DARK,
            panel_top: Color::rgba(44, 44, 48, 196),
            panel_bottom: Color::rgba(30, 30, 34, 206),
            panel_border: Color::rgba(255, 255, 255, 38),
            hover: Color::rgba(255, 255, 255, 28),
            selected: Color::rgba(10, 132, 255, 80),
            text: Color::rgb(245, 245, 247),
            text_dim: Color::rgba(245, 245, 247, 150),
            text_faint: Color::rgba(245, 245, 247, 90),
            separator: Color::rgba(255, 255, 255, 30),
            window_bg: Color::rgb(30, 30, 32),
            window_alt: Color::rgb(44, 44, 47),
            control_bg: Color::rgb(58, 58, 62),
            control_border: Color::rgba(255, 255, 255, 46),
            shadow: Color::rgba(0, 0, 0, 150),
            danger: Color::rgb(255, 69, 58),
            success: Color::rgb(48, 209, 88),
            warning: Color::rgb(255, 179, 64),
        },
    }
}

/// Decide light/dark from the setting and Windows' "AppsUseLightTheme".
pub fn effective_mode(setting: ThemeSetting) -> Mode {
    match setting {
        ThemeSetting::Light => Mode::Light,
        ThemeSetting::Dark => Mode::Dark,
        ThemeSetting::Auto => {
            // AppsUseLightTheme: 1 = light, 0 = dark. Missing means light.
            let value = super::util::reg_get_u32(
                super::ffi::HKEY_CURRENT_USER,
                "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
                "AppsUseLightTheme",
            );
            match value {
                Some(0) => Mode::Dark,
                _ => Mode::Light,
            }
        }
    }
}

impl Palette {
    pub fn is_dark(&self) -> bool {
        self.mode == Mode::Dark
    }
}

pub fn current_palette(cfg: &Config) -> Palette {
    palette(effective_mode(cfg.theme))
}
