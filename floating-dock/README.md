# Floating Dock

A macOS-style desktop shell for **Windows 10 and Windows 11**, written in
**pure Rust with zero external dependencies**.

Floating Dock replaces the Windows taskbar with a floating, magnifying dock,
adds a macOS-style menu bar at the top of the screen, a Spotlight search
window, a full-screen Launchpad app grid, a proper settings window, a system
tray icon and optional start-with-Windows support.

Everything is self-contained: there is no Tauri, no Electron, no Node.js, no
C runtime dependency beyond the Windows system DLLs, and no crate from
crates.io. The Win32 API is bound by hand, the UI is rasterised in software and
presented through per-pixel-alpha layered windows (`UpdateLayeredWindow`), so
the app is a single ~600 KB `.exe` with no installer and no runtime.

```
floating-dock/
├── Cargo.toml          # standalone workspace, zero dependencies
├── build.bat           # one-click Windows build script
├── src/
│   ├── main.rs         # entry point (shared modules + #[cfg(windows)] win::*)
│   ├── config.rs       # config.ini parser / writer / hotkey parsing (+ tests)
│   ├── gfx.rs          # software rasteriser: premultiplied BGRA images,
│   │                   #   rounded rects, gradients, shadows, blending (+ tests)
│   ├── layout.rs       # dock magnification maths (+ tests)
│   └── win/
│       ├── ffi.rs      # hand-written Win32 bindings (user32, gdi32, shell32,
│       │               #   kernel32, ole32, advapi32, comdlg32, ntdll, psapi)
│       ├── app.rs      # message loop, hotkeys, single instance, config reload
│       ├── window.rs   # Dock window: magnification, click, drag-reorder, menu
│       ├── menubar.rs  # Menu bar: Apple/app/Wi-Fi/volume/battery/clock menus
│       ├── search.rs   # Spotlight: apps, files, settings, web, calculator
│       ├── launchpad.rs# Launchpad: full-screen app grid with paging/filter
│       ├── settings_ui.rs # Settings window: 7 pages, live apply
│       ├── paint.rs    # GDI text rendering into the software image
│       ├── glyphs.rs   # vector-drawn icons (traffic lights, Wi-Fi, battery…)
│       ├── icon.rs     # shell icon extraction (SHGetFileInfo, stock icons, DIB)
│       ├── render.rs   # layered window + DIB plumbing
│       ├── shellops.rs # open, reveal, Start-menu scan, .lnk resolve, power ops
│       ├── theme.rs    # Dark/Light palettes, follows Windows theme
│       ├── tray.rs     # notification-area icon + menu
│       └── util.rs     # DPI, monitors, clipboard, registry, process helpers
```

## Features

### Dock
- Floating translucent dock with macOS-style **cursor magnification**
  (cos² falloff, neighbours pushed aside, 60 Hz animation while moving).
- Click an icon to **launch** the app; if that app is already in the
  foreground, clicking its icon **minimises** it (like the Windows taskbar).
- **Running indicator dots** under apps that are currently running.
- **Drag to reorder** pins (an insertion caret shows the drop position; the
  order is saved to `config.ini`).
- **Drag files, folders or shortcuts from Explorer onto the Dock** to pin them.
- **Right-click** an icon: Open, Open file location, Unpin from Dock.
- **Right-click** the dock background: Open Settings, hide automatically,
  toggle magnification, show/hide the menu bar, Launchpad, Spotlight, reload
  settings, About This PC, Quit.
- **Auto-hide**: with *Hide Dock automatically* the dock slides off-screen and
  reappears when the pointer reaches the bottom edge, then slides away again
  after a short idle period.
- Bounce feedback while an app launches.
- Hover tooltip showing the icon's name.
- Editable pin types: app/shortcut paths, `launchpad`, `spotlight`,
  `settings`, `settings:<page>`, `recycle`, `cmd:<command>`, `https://…` URLs,
  `folder:<path>`.

### Menu bar
- Top-of-screen bar (`26 px` logical) that follows the primary monitor and
  DPI changes.
- **Apple menu**: About This PC, System Settings, Floating Dock Settings,
  Open Settings folder, Show Desktop (Win+D), Lock Screen (Win+L), Sleep,
  Restart…, Shut Down…, Force Quit Applications (Alt+Tab), Sign Out….
- **Application menu** showing the name of the foreground app: About,
  Open file location, Floating Dock Settings, Spotlight, Launchpad, Close
  window, Minimize window.
- **Input source** indicator, **Wi-Fi** menu, **Volume** menu, **Battery**
  chip (only shown on devices with a battery, with charging state), **Clock**
  with menu, **Control Center** menu (Settings pages for Windows settings,
  Lock, Show Desktop).
- Clock includes date and time and re-renders only when its text changes.

### Spotlight  (`Win+S` or `Ctrl+Alt+Space`)
- Centred search field, type to search, `↑`/`↓` to select, `Enter` to open,
  `Esc` to close.
- Searches **Start-menu applications**, **files and folders** by name, Windows
  **settings pages** (`wifi`, `display`, `sound`, …), the **web**
  ("Search the web for …"), and evaluates **arithmetic** (`2+2*10`, `(3+4)/2`)
  with a Copy action.
- Ranked scoring: prefix matches first, then word-start, substring and fuzzy
  subsequence matches.
- Uses real shell icons for start-menu entries.

### Launchpad  (`F4`)
- Full-screen dimmed app grid over the primary monitor.
- Pages of `columns × rows` icons with **page dots**, `←`/`→` page changes,
  `↑`/`↓` to select, `Enter` to launch, and a type-to-filter field.
- Scans both the per-user and all-users Start Menu (`*.lnk` shortcuts are
  resolved to their targets).

### Settings window
- Native-feeling **860×560 logical px** panel with a title bar, traffic-light
  Close/Minimize buttons (with hover states), draggable title bar, live status
  toast and immediate apply.
- Pages:
  - **Dock** — icon size slider (32–128 px), maximum magnification,
    magnification on/off, hide automatically, bounce on launch.
  - **Menu Bar** — show menu bar, show clock, show battery.
  - **Appearance** — Light / Dark / Auto (follows Windows).
  - **Spotlight & Launchpad** — choose the global hotkeys.
  - **Shortcuts** — reference of every shortcut and mouse action.
  - **Dock Apps** — list pins with per-row **Remove** buttons, **Add app…**
    (native file picker), **Open config folder**, wheel scrolling.
  - **System** — start with Windows (HKCU Run key), version/build, About
    This PC.
- Every change is saved to `config.ini` and posted to the running dock
  immediately (hotkeys re-register, theme switches, layout reflows).

### System integration
- **Tray icon** in the notification area: left-click opens Settings,
  right-click shows Open Settings / Spotlight / Launchpad / Open Settings
  folder / Quit. Re-added automatically when Explorer restarts
  (`TaskbarCreated`).
- **Start with Windows** via `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
- **Single instance** (named mutex): launching the `.exe` twice just keeps the
  first instance.
- **Per-monitor DPI aware** (v2 via `SetProcessDpiAwarenessContext`, falling
  back to `SetProcessDPIAware`), so text and icons stay sharp at 125/150/200 %.
- Handles `WM_SETTINGCHANGE` (theme/DPI/work-area changes) and
  `WM_DISPLAYCHANGE` (re-layout of dock and menu bar).
- All visible windows are click-through-safe, always-on-top, no caption, no
  border, and **never steal focus when clicked** except Spotlight, Launchpad
  and Settings which need keyboard input.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Win+S` (or `Ctrl+Alt+Space`) | Open/close Spotlight — configurable in Settings |
| `F4` | Open/close Launchpad — configurable in Settings |
| `Win+D` | Show desktop (Apple menu → Show Desktop) |
| `Win+L` | Lock screen (Apple menu → Lock Screen) |
| `Alt+Tab` | Force Quit Applications (Apple menu) |
| `Esc` | Close Spotlight / Launchpad / menus |
| `↑` `↓` `Enter` | Navigate and open Spotlight results / Launchpad selection |
| `←` `→` | Change Launchpad page |
| Right-click dock | Context menu (settings, toggles, quit) |
| Right-click icon | Open / Open file location / Unpin |

Hotkeys are parsed from strings such as `win+s`, `ctrl+alt+space`, `f4`,
`ctrl+shift+f`, `none`. If a hotkey is already taken by another program,
Floating Dock silently keeps working without it (choose another in Settings).

## Configuration

Settings live in `%APPDATA%\FloatingDock\config.ini` and are created with
defaults on first launch. The file is plain `key=value` text:

```ini
# Floating Dock settings
# Edit and choose "Reload settings" from the dock menu (or restart the app).

dock_magnification=true
dock_size=56                 # icon size in logical px (32–128)
dock_max_scale=1.70          # magnification factor (1.0–2.5)
dock_autohide=false
bounce=true
show_menubar=true
show_clock=true
show_battery=true
theme=auto                   # auto | light | dark
search_hotkey=win+s
launchpad_hotkey=f4
autostart=false
pins=launchpad|spotlight|settings|C:\Windows\System32\notepad.exe|recycle
```

`pins` accepts:

| Entry | Meaning |
| --- | --- |
| `C:\Path\App.exe`, `C:\Path\Shortcut.lnk`, `C:\Path\File.pdf` | Launch the file or app |
| `launchpad` | Opens Launchpad |
| `spotlight` | Opens Spotlight |
| `settings` | Opens Floating Dock Settings |
| `settings:display` | Opens a specific Floating Dock Settings page |
| `recycle` | Opens the Recycle Bin (always kept last) |
| `cmd:notepad.exe` | Runs a command through the shell |
| `https://example.com` | Opens a URL in the default browser |
| `folder:C:\Users\me\Downloads` | Opens a folder |

Change the file and pick **Reload settings file** from the dock's right-click
menu (or restart the app).

## Quick start (download the exe)

A release build cross-compiled for 64-bit Windows (`x86_64-pc-windows-gnu`,
Rust 1.88, rust-lld, zero dependencies) is included at
**`floating-dock/prebuilt/floating-dock.exe`** (~630 KB).

**Direct download:** <https://github.com/sayem-commits/Floating-Doc/raw/main/floating-dock/prebuilt/floating-dock.exe>
(if your browser blocks it, open the file page and click the download arrow:
<https://github.com/sayem-commits/Floating-Doc/blob/main/floating-dock/prebuilt/floating-dock.exe>)

Copy it to any folder on a Windows 10/11 x64 machine and double-click it —
nothing else to install. If SmartScreen shows "Windows protected your PC",
click **More info → Run anyway** (the binary is not code-signed).

> If nothing appears when you run it: check that no other `floating-dock.exe` is
> already running (a second copy shows an "already running" dialog instead of
> starting), and look at the tray area of the taskbar for the Floating Dock
> icon. Every startup failure now shows a message box explaining what failed.

## Building on Windows 10

Requirements: **Rust 1.80+** (stable) and the **MSVC build tools**
(“Desktop development with C++” workload from the Visual Studio Build Tools),
which provide the linker. No other packages are downloaded — the crate has no
dependencies.

```bat
:: from this folder (floating-dock\)
build.bat
```

or manually:

```powershell
cd floating-dock
cargo build --release
:: result: target\release\floating-dock.exe
```

Copy `target\release\floating-dock.exe` anywhere you like and run it. There is
nothing else to install.

### Cross-compiling from Linux

The code also compiles for `x86_64-pc-windows-gnu` with `rust-lld` — no
Windows SDK is needed:

```bash
rustup target add x86_64-pc-windows-gnu
cd floating-dock
cargo build --release --target x86_64-pc-windows-gnu
# result: target/x86_64-pc-windows-gnu/release/floating-dock.exe
```

### Tests

The platform-independent modules (`config.rs`, `gfx.rs`, `layout.rs`) have
unit tests that run on any OS:

```bash
cd floating-dock
cargo test
```

18 tests cover magnification falloff/anchoring, rounded-rectangle coverage,
alpha blending, INI round-tripping and hotkey parsing.

## Running

1. Double-click `floating-dock.exe` (or run it from a terminal).
2. The Dock appears centred at the bottom of the primary monitor, the menu bar
   appears at the top, and a tray icon is added to the notification area.
3. Click the Apple icon or any menu-bar item for menus, right-click the dock
   for options, press `Win+S` for Spotlight and `F4` for Launchpad.
4. To start automatically with Windows, open Settings (Apple menu →
   Floating Dock Settings… → **System**) and turn on
   *Start Floating Dock with Windows*.
5. To quit, right-click the dock (or the tray icon) → **Quit Floating Dock**.

> **Note:** Floating Dock is a *floating* dock — it sits above the Windows
> taskbar rather than replacing it, so you keep the Windows Start button and
> taskbar as a safety net. The dock is placed on the work area so it never
> covers the taskbar or the notification area.

## Design & performance notes

- **Zero dependencies** — no `windows` crate, no `serde`, no `winreg`; every
  FFI signature is declared in `src/win/ffi.rs` and statically linked against
  the system import libraries.
- **Software rendering** — frames are composed into a premultiplied BGRA
  `Image` (`gfx.rs`), copied into a 32-bit DIB and presented with a single
  `UpdateLayeredWindow` call. No Direct2D, no GPU, no flicker.
- **Event-driven** — the dock timer runs at 60 Hz only while icons are
  animating or dragging and drops to 20 Hz when idle; the menu bar only
  re-renders when its snapshot text (app name, language, clock, battery)
  changes; icon caches are keyed by path + size (`IconCache`).
- **Low memory** — working set is small: a handful of DIBs sized to the
  windows, one icon cache, and the start-menu list loaded lazily.
- **Safe boundaries** — all `unsafe` is confined to `src/win/*`; the maths,
  rendering primitives and configuration are plain safe Rust with tests.
- **Process snapshot polling** — running-app dots and click-to-minimise use a
  `Toolhelp32` snapshot refreshed at most every 400 ms, never a background
  service or WMI query.

## Limitations (by design)

- Windows-only UI. The shared logic compiles and tests on Linux/macOS, where
  `main` prints a note instead of opening windows.
- The Dock is always-on-top but does not reserve screen space (it floats over
  windows above the taskbar work area), and it does not hide the Windows
  taskbar.
- The menu bar menus are native Win32 popup menus, not custom-drawn panels.
- UWP apps installed from the Store are found via their Start-menu `.lnk`
  shortcuts; apps without a shortcut are not listed in Launchpad.
- Spotlight searches file names via a breadth-first walk of your user folders,
  Start Menu, Desktop, Documents, Downloads and Drives (not the NTFS index),
  so searches are fast but only match names.

## License

MIT — see the repository `LICENSE` file.
