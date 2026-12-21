//! Persistent settings for Floating Dock.
//!
//! Stored as a human-editable `config.ini` in `%APPDATA%\FloatingDock`.
//! Everything in this module is platform independent so it can be unit tested
//! on any host (see the tests at the bottom of the file).

use std::fmt::Write as _;

pub const APP_DIR_NAME: &str = "FloatingDock";
pub const CONFIG_FILE_NAME: &str = "config.ini";

/// Accent colour used for highlights, selections and toggles.
pub const ACCENT: u32 = 0xFF0A84FF; // macOS system blue (dark appearance)

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeSetting {
    Auto,
    Light,
    Dark,
}

impl ThemeSetting {
    pub fn as_str(self) -> &'static str {
        match self {
            ThemeSetting::Auto => "auto",
            ThemeSetting::Light => "light",
            ThemeSetting::Dark => "dark",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// Magnify icons as the pointer passes over the dock.
    pub dock_magnification: bool,
    /// Base icon size in logical pixels (96 DPI).
    pub dock_icon_size: u32,
    /// Largest magnification factor when hovering an icon.
    pub dock_max_scale: f32,
    /// Hide the dock until the pointer reaches the bottom edge.
    pub dock_autohide: bool,
    /// Show the macOS-style menu bar at the top of the screen.
    pub show_menubar: bool,
    /// Show the clock on the right of the menu bar.
    pub show_clock: bool,
    /// Light / dark / follow Windows.
    pub theme: ThemeSetting,
    /// Global hotkey for Spotlight (empty or "none" disables it).
    pub search_hotkey: String,
    /// Global hotkey for Launchpad (empty or "none" disables it).
    pub launchpad_hotkey: String,
    /// Launch Floating Dock when signing in to Windows.
    pub autostart: bool,
    /// Pinned dock entries. `None` means "use the defaults".
    pub pins: Option<Vec<String>>,
    /// Bounce the icon while an app launches.
    pub bounce: bool,
    /// Remember the last dock menu toggles we changed (kept for symmetry).
    pub show_battery: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            dock_magnification: true,
            dock_icon_size: 56,
            dock_max_scale: 1.7,
            dock_autohide: false,
            show_menubar: true,
            show_clock: true,
            theme: ThemeSetting::Auto,
            search_hotkey: "win+s".to_string(),
            launchpad_hotkey: "f4".to_string(),
            autostart: false,
            pins: None,
            bounce: true,
            show_battery: true,
        }
    }
}

fn parse_bool(v: &str, default: bool) -> bool {
    match v.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => true,
        "false" | "0" | "no" | "off" => false,
        _ => default,
    }
}

impl Config {
    /// Parse a `key=value` INI file. Unknown keys and malformed lines are ignored.
    pub fn parse(text: &str) -> Config {
        let mut cfg = Config::default();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') || line.starts_with('[') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim().to_ascii_lowercase();
            let value = value.trim();
            match key.as_str() {
                "dock_magnification" => cfg.dock_magnification = parse_bool(value, cfg.dock_magnification),
                "dock_size" | "dock_icon_size" => {
                    if let Ok(n) = value.parse::<u32>() {
                        cfg.dock_icon_size = n.clamp(32, 128);
                    }
                }
                "dock_max_scale" | "dock_magnify" => {
                    if let Ok(f) = value.parse::<f32>() {
                        cfg.dock_max_scale = f.clamp(1.0, 2.5);
                    }
                }
                "dock_autohide" => cfg.dock_autohide = parse_bool(value, cfg.dock_autohide),
                "show_menubar" => cfg.show_menubar = parse_bool(value, cfg.show_menubar),
                "show_clock" => cfg.show_clock = parse_bool(value, cfg.show_clock),
                "show_battery" => cfg.show_battery = parse_bool(value, cfg.show_battery),
                "bounce" => cfg.bounce = parse_bool(value, cfg.bounce),
                "autostart" => cfg.autostart = parse_bool(value, cfg.autostart),
                "theme" => {
                    cfg.theme = match value.to_ascii_lowercase().as_str() {
                        "light" => ThemeSetting::Light,
                        "dark" => ThemeSetting::Dark,
                        _ => ThemeSetting::Auto,
                    }
                }
                "search_hotkey" => cfg.search_hotkey = value.to_string(),
                "launchpad_hotkey" => cfg.launchpad_hotkey = value.to_string(),
                "pins" => {
                    cfg.pins = Some(parse_list(value));
                }
                _ => {}
            }
        }
        cfg
    }

    /// Serialise back to the INI format (always writes every key).
    pub fn to_ini(&self) -> String {
        let mut out = String::new();
        out.push_str("# Floating Dock settings\r\n");
        out.push_str("# Edit and choose \"Reload settings\" from the dock menu (or restart the app).\r\n\r\n");
        let _ = writeln!(out, "dock_magnification={}", self.dock_magnification);
        let _ = writeln!(out, "dock_size={}", self.dock_icon_size);
        let _ = writeln!(out, "dock_max_scale={:.2}", self.dock_max_scale);
        let _ = writeln!(out, "dock_autohide={}", self.dock_autohide);
        let _ = writeln!(out, "bounce={}", self.bounce);
        let _ = writeln!(out, "show_menubar={}", self.show_menubar);
        let _ = writeln!(out, "show_clock={}", self.show_clock);
        let _ = writeln!(out, "show_battery={}", self.show_battery);
        let _ = writeln!(out, "theme={}", self.theme.as_str());
        let _ = writeln!(out, "search_hotkey={}", self.search_hotkey);
        let _ = writeln!(out, "launchpad_hotkey={}", self.launchpad_hotkey);
        let _ = writeln!(out, "autostart={}", self.autostart);
        let pins = self.pins.clone().unwrap_or_default();
        let _ = writeln!(out, "pins={}", pins.join("|"));
        out
    }
}

fn parse_list(value: &str) -> Vec<String> {
    value
        .split('|')
        .map(|s| s.trim().trim_matches('"').trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect()
}

/// Parse a hotkey such as `win+s`, `ctrl+alt+space` or `f4`.
/// Returns `(modifiers, virtual_key)` using the Win32 values, or `None` when
/// the string names no key or an unknown key.
pub fn parse_hotkey(spec: &str) -> Option<(u32, u32)> {
    const MOD_ALT: u32 = 0x0001;
    const MOD_CONTROL: u32 = 0x0002;
    const MOD_SHIFT: u32 = 0x0004;
    const MOD_WIN: u32 = 0x0008;
    const MOD_NOREPEAT: u32 = 0x4000;

    let mut mods = MOD_NOREPEAT;
    let mut vk: Option<u32> = None;
    for part in spec.split('+') {
        let part = part.trim().to_ascii_lowercase();
        if part.is_empty() || part == "none" {
            continue;
        }
        match part.as_str() {
            "win" | "super" | "meta" | "cmd" | "command" => mods |= MOD_WIN,
            "ctrl" | "control" => mods |= MOD_CONTROL,
            "alt" | "option" => mods |= MOD_ALT,
            "shift" => mods |= MOD_SHIFT,
            _ => {
                vk = Some(key_to_vk(&part)?);
            }
        }
    }
    vk.map(|vk| (mods, vk))
}

fn key_to_vk(key: &str) -> Option<u32> {
    let bytes = key.as_bytes();
    if bytes.len() == 1 {
        let c = bytes[0].to_ascii_uppercase();
        if c.is_ascii_alphanumeric() {
            return Some(c as u32);
        }
    }
    let vk = match key {
        "space" => 0x20,
        "tab" => 0x09,
        "enter" | "return" => 0x0D,
        "esc" | "escape" => 0x1B,
        "backspace" => 0x08,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "f1" => 0x70,
        "f2" => 0x71,
        "f3" => 0x72,
        "f4" => 0x73,
        "f5" => 0x74,
        "f6" => 0x75,
        "f7" => 0x76,
        "f8" => 0x77,
        "f9" => 0x78,
        "f10" => 0x79,
        "f11" => 0x7A,
        "f12" => 0x7B,
        "`" | "grave" => 0xC0,
        "-" | "minus" => 0xBD,
        "=" | "equals" => 0xBB,
        "[" | "bracketleft" => 0xDB,
        "]" | "bracketright" => 0xDD,
        "\\" | "backslash" => 0xDC,
        ";" | "semicolon" => 0xBA,
        "'" | "quote" => 0xDE,
        "," | "comma" => 0xBC,
        "." | "period" => 0xBE,
        "/" | "slash" => 0xBF,
        _ => return None,
    };
    Some(vk)
}

/// Compact display of a hotkey for menus, e.g. `win+s` -> `Win+S`.
pub fn hotkey_label(spec: &str) -> String {
    spec.split('+')
        .filter(|p| !p.trim().is_empty())
        .map(|p| {
            let p = p.trim();
            let lower = p.to_ascii_lowercase();
            match lower.as_str() {
                "win" | "super" | "meta" | "cmd" | "command" => "Win".to_string(),
                "ctrl" | "control" => "Ctrl".to_string(),
                "alt" | "option" => "Alt".to_string(),
                "shift" => "Shift".to_string(),
                _ => {
                    if p.chars().count() == 1 {
                        p.to_ascii_uppercase()
                    } else {
                        let mut c = p.chars();
                        match c.next() {
                            Some(first) => first.to_uppercase().collect::<String>() + c.as_str(),
                            None => String::new(),
                        }
                    }
                }
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// Load `config.ini` from `%APPDATA%\\FloatingDock` (or defaults when missing).
pub fn load() -> Config {
    #[cfg(windows)]
    {
        let dir = crate::win::util::app_data_dir();
        let path = format!("{}\\{}", dir, CONFIG_FILE_NAME);
        match std::fs::read_to_string(&path) {
            Ok(text) => Config::parse(&text),
            Err(_) => {
                let cfg = Config::default();
                let _ = save(&cfg);
                cfg
            }
        }
    }
    #[cfg(not(windows))]
    {
        Config::default()
    }
}

/// Persist settings to `%APPDATA%\\FloatingDock\\config.ini`.
pub fn save(cfg: &Config) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        let dir = crate::win::util::app_data_dir();
        let path = format!("{}\\{}", dir, CONFIG_FILE_NAME);
        std::fs::write(path, cfg.to_ini())
    }
    #[cfg(not(windows))]
    {
        let _ = cfg;
        Ok(())
    }
}

/// Full path of the settings file (for "Edit settings file").
pub fn config_path() -> String {
    #[cfg(windows)]
    {
        format!("{}\\{}", crate::win::util::app_data_dir(), CONFIG_FILE_NAME)
    }
    #[cfg(not(windows))]
    {
        CONFIG_FILE_NAME.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_sane() {
        let cfg = Config::default();
        assert!(cfg.dock_magnification);
        assert!((48..=72).contains(&cfg.dock_icon_size));
        assert!(cfg.dock_max_scale > 1.0);
        assert!(cfg.pins.is_none());
    }

    #[test]
    fn round_trips_through_ini() {
        let mut cfg = Config::default();
        cfg.dock_icon_size = 64;
        cfg.dock_max_scale = 1.9;
        cfg.dock_autohide = true;
        cfg.theme = ThemeSetting::Dark;
        cfg.show_menubar = false;
        cfg.search_hotkey = "ctrl+alt+space".into();
        cfg.pins = Some(vec!["C:\\a.lnk".into(), "explorer.exe".into()]);
        let text = cfg.to_ini();
        let back = Config::parse(&text);
        assert_eq!(cfg, back);
    }

    #[test]
    fn parses_messy_input_and_ignores_noise() {
        let cfg = Config::parse(
            r#"
            # comment
            [Dock]
            dock_size = 9999
            dock_max_scale=not-a-number
            dock_autohide=YES
            theme=Light
            pins=  "a.lnk" | | b.lnk |
            nonsense line
            unknown=1
            "#,
        );
        assert_eq!(cfg.dock_icon_size, 128); // clamped
        assert_eq!(cfg.dock_max_scale, 1.7); // default kept
        assert!(cfg.dock_autohide);
        assert_eq!(cfg.theme, ThemeSetting::Light);
        assert_eq!(cfg.pins.unwrap(), vec!["a.lnk".to_string(), "b.lnk".to_string()]);
    }

    #[test]
    fn empty_pins_key_means_no_pins() {
        let cfg = Config::parse("pins=\n");
        assert_eq!(cfg.pins, Some(vec![]));
    }

    #[test]
    fn hotkeys() {
        assert_eq!(parse_hotkey("win+s"), Some((0x4000 | 0x0008, 0x53)));
        assert_eq!(parse_hotkey("F4"), Some((0x4000, 0x73)));
        assert_eq!(parse_hotkey("ctrl+alt+space"), Some((0x4000 | 0x0002 | 0x0001, 0x20)));
        assert_eq!(parse_hotkey("none"), None);
        assert_eq!(parse_hotkey("win+nonsense"), None);
        assert_eq!(hotkey_label("win+s"), "Win+S");
        assert_eq!(hotkey_label("ctrl+alt+space"), "Ctrl+Alt+Space");
        assert_eq!(hotkey_label("f4"), "F4");
    }
}
