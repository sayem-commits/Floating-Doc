//! Shell integration: launching apps, files and settings, recycle bin,
//! Start menu lists, autostart, shutdown, and UAC elevation.

use std::ffi::c_void;

use super::ffi::*;
use super::util::*;

/// Launch any path/document/URL. Returns true when ShellExecute accepted it.
pub fn open(target: &str) -> bool {
    let w = to_wide(target);
    let rc = unsafe { ShellExecuteW(0, std::ptr::null(), w.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
    rc > 32
}

/// Open a target with a specific verb (`open`, `runas`, `explore`, `print`...).
pub fn open_with(target: &str, verb: &str) -> bool {
    let v = to_wide(verb);
    let w = to_wide(target);
    let rc = unsafe { ShellExecuteW(0, v.as_ptr(), w.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
    rc > 32
}

/// Open a folder in File Explorer.
pub fn reveal(path: &str) -> bool {
    if is_dir(path) {
        open(path)
    } else {
        let cmd = format!("/select,\"{}\"", path);
        let exe = to_wide("explorer.exe");
        let params = to_wide(&cmd);
        let rc = unsafe { ShellExecuteW(0, std::ptr::null(), exe.as_ptr(), params.as_ptr(), std::ptr::null(), SW_SHOWNORMAL) };
        rc > 32
    }
}

/// Open the Windows Settings app at a given page.
pub fn open_settings_page(page: &str) -> bool {
    open(&format!("ms-settings:{}", page))
}

/// Open a URL in the default browser.
pub fn open_url(url: &str) -> bool {
    open(url)
}

/// Launch a program with arguments.
pub fn launch_command(program: &str, args: &str) -> bool {
    let target = if args.is_empty() { program.to_string() } else { format!("\"{}\" {}", program, args) };
    open(&target)
}

/// Shell "Open file location" for a process path.
pub fn open_file_location(path: &str) -> bool {
    reveal(path)
}

/// Simulate Win+R via keybd_event.
pub fn press_win_r() {
    unsafe {
        keybd_event(VK_LWIN as u8, 0, 0, 0);
        keybd_event(b'R', 0, 0, 0);
        keybd_event(b'R', 0, KEYEVENTF_KEYUP, 0);
        keybd_event(VK_LWIN as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}

/// Simulate Win+D (show desktop).
pub fn press_win_d() {
    unsafe {
        keybd_event(VK_LWIN as u8, 0, 0, 0);
        keybd_event(b'D', 0, 0, 0);
        keybd_event(b'D', 0, KEYEVENTF_KEYUP, 0);
        keybd_event(VK_LWIN as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}

/// Simulate Alt+Tab (switch windows).
pub fn press_alt_tab() {
    unsafe {
        keybd_event(VK_MENU as u8, 0, 0, 0);
        keybd_event(0x09, 0, 0, 0);
        keybd_event(0x09, 0, KEYEVENTF_KEYUP, 0);
        keybd_event(VK_MENU as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}

/// Simulate Ctrl+Esc (open Start).
pub fn press_ctrl_esc() {
    unsafe {
        keybd_event(VK_CONTROL as u8, 0, 0, 0);
        keybd_event(0x1B, 0, 0, 0);
        keybd_event(0x1B, 0, KEYEVENTF_KEYUP, 0);
        keybd_event(VK_CONTROL as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}

/// Simulate Win+L (lock).
pub fn lock_workstation() -> bool {
    unsafe { LockWorkStation() != 0 }
}

/// Sign out (asks Windows to log the user off).
pub fn sign_out() -> bool {
    unsafe { ExitWindowsEx(EWX_LOGOFF, 0) != 0 }
}

pub fn restart_pc() -> bool {
    unsafe { ExitWindowsEx(EWX_REBOOT | EWX_FORCEIFHUNG, 0) != 0 }
}

pub fn shutdown_pc() -> bool {
    unsafe { ExitWindowsEx(EWX_SHUTDOWN | EWX_FORCEIFHUNG, 0) != 0 }
}

pub fn sleep_pc() -> bool {
    // SetSuspendState is a powrprof export; call it via shell so we don't need
    // to link powrprof (not present in the self-contained mingw CRT subset).
    open("rundll32.exe powrprof.dll,SetSuspendState 0,1,0")
}

/// Enable the shutdown privilege for the current process (needed for ExitWindowsEx).
pub fn enable_shutdown_privilege() {
    unsafe {
        let mut token: HANDLE = 0;
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token) == 0 {
            return;
        }
        let mut luid = LUID::default();
        let name = to_wide("SeShutdownPrivilege");
        if LookupPrivilegeValueW(std::ptr::null(), name.as_ptr(), &mut luid) != 0 {
            let mut tp = TOKEN_PRIVILEGES::default();
            tp.PrivilegeCount = 1;
            tp.Privileges[0].Luid = luid;
            tp.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
            AdjustTokenPrivileges(token, 0, &tp, 0, std::ptr::null_mut(), std::ptr::null_mut());
        }
        CloseHandle(token);
    }
}

/// Ask the shell to empty the recycle bin (with confirmation).
pub fn empty_recycle_bin(confirm: bool) -> bool {
    let flags = if confirm { 0 } else { SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND };
    unsafe { SHEmptyRecycleBinW(0, std::ptr::null(), flags) >= 0 }
}

/// Query the recycle bin (item count, total bytes).
pub fn recycle_bin_info() -> (u64, u64) {
    let mut info = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as DWORD, i64Size: 0, i64NumItems: 0 };
    let rc = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) };
    if rc == 0 {
        (info.i64NumItems.max(0) as u64, info.i64Size.max(0) as u64)
    } else {
        (0, 0)
    }
}

/// Show the macOS-style "About this PC" message box with useful system info.
pub fn about_this_pc() {
    let build = windows_build();
    let mut text = format!("Floating Dock 1.0\n\nA macOS-style desktop for Windows 10/11, written in pure Rust.\n\nWindows build: {build}\n");
    let mut mem = MEMORYSTATUSEX::default();
    mem.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as DWORD;
    if unsafe { GlobalMemoryStatusEx(&mut mem) } != 0 {
        text.push_str(&format!(
            "Memory: {} total, {} available\n",
            human_bytes(mem.ullTotalPhys),
            human_bytes(mem.ullAvailPhys)
        ));
    }
    if let Some(host) = env_var("COMPUTERNAME") {
        text.push_str(&format!("Computer: {host}\n"));
    }
    if let Some(user) = env_var("USERNAME") {
        text.push_str(&format!("User: {user}\n"));
    }
    text.push_str("\nShortcuts: Win+S Spotlight · F4 Launchpad · Right-click the dock for options");
    let title = to_wide("About This PC");
    let body = to_wide(&text);
    unsafe { MessageBoxW(0, body.as_ptr(), title.as_ptr(), MB_OK | MB_ICONINFORMATION) };
}

/// Start-menu programs (Start Menu\Programs, recursive, .lnk and .url only).
#[derive(Clone, Debug)]
pub struct StartApp {
    pub name: String,
    pub path: String,
    pub category: String,
}

pub fn start_menu_apps() -> Vec<StartApp> {
    let mut roots = Vec::new();
    if let Some(appdata) = env_var("APPDATA") {
        roots.push(format!("{}\\Microsoft\\Windows\\Start Menu\\Programs", appdata));
    }
    if let Some(pd) = env_var("ProgramData") {
        roots.push(format!("{}\\Microsoft\\Windows\\Start Menu\\Programs", pd));
    }
    let mut out = Vec::new();
    for root in roots {
        scan_start_menu(&root, "", &mut out, 0);
    }
    // De-duplicate by name (user entry wins, listed first).
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    out
}

fn scan_start_menu(dir: &str, category: &str, out: &mut Vec<StartApp>, depth: u32) {
    if depth > 6 {
        return;
    }
    let pattern = format!("{}\\*", dir);
    let w = to_wide(&pattern);
    let mut data = WIN32_FIND_DATAW::default();
    let find = unsafe { FindFirstFileW(w.as_ptr(), &mut data) };
    if find == INVALID_HANDLE_VALUE || find == 0 {
        return;
    }
    loop {
        let name = from_wide(&data.cFileName);
        if name != "." && name != ".." {
            let full = join(dir, &name);
            let is_directory = (data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0;
            if is_directory {
                let cat = if category.is_empty() { name.clone() } else { category.to_string() };
                scan_start_menu(&full, &cat, out, depth + 1);
            } else {
                let ext = extension(&name);
                if ext == "lnk" || ext == "url" {
                    let display = file_stem(&name);
                    let cat = if category.is_empty() { "Programs".to_string() } else { category.to_string() };
                    out.push(StartApp { name: display, path: full, category: cat });
                }
            }
        }
        let more = unsafe { FindNextFileW(find, &mut data) };
        if more == 0 {
            break;
        }
    }
    unsafe { FindClose(find) };
}

/// Resolve the target of a `.lnk` shortcut. Returns the target path if found.
pub fn resolve_shortcut(lnk_path: &str) -> Option<String> {
    // Use WScript.Shell through PowerShell only as a fallback would be slow.
    // Instead read the binary .lnk: the local path is stored as a UTF-16
    // string after the LinkTargetIDList, but the simplest reliable route is
    // the "HasLinkInfo" section's LocalBasePath (ANSI/UTF-16 depending).
    // For our use (icon + launch) ShellExecute on the .lnk itself works, so
    // resolving is optional; we use a small heuristic reader.
    let bytes = std::fs::read(lnk_path).ok()?;
    find_lnk_target(&bytes)
}

/// Minimal .lnk parser: looks for the LocalBasePath / CommonPathSuffix strings.
fn find_lnk_target(data: &[u8]) -> Option<String> {
    if data.len() < 0x4C {
        return None;
    }
    let flags = u32::from_le_bytes([data[0x14], data[0x15], data[0x16], data[0x17]]);
    if flags & 0x02 == 0 {
        return None; // no LinkInfo
    }
    let mut pos = 0x4C;
    // Skip LinkTargetIDList if present.
    if flags & 0x01 != 0 {
        if pos + 2 > data.len() {
            return None;
        }
        let id_list_size = u16::from_le_bytes([data[pos], data[pos + 1]]) as usize;
        pos += 2 + id_list_size;
    }
    if pos + 0x1C > data.len() {
        return None;
    }
    let header_size = u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
    let local_base_path_offset = u32::from_le_bytes([data[pos + 16], data[pos + 17], data[pos + 18], data[pos + 19]]) as usize;
    let common_path_suffix_offset = u32::from_le_bytes([data[pos + 24], data[pos + 25], data[pos + 26], data[pos + 27]]) as usize;
    let base = pos + local_base_path_offset;
    let suffix = pos + common_path_suffix_offset;
    let read_z = |start: usize, wide: bool| -> Option<String> {
        if wide {
            let mut out = Vec::new();
            let mut i = start;
            while i + 1 < data.len() {
                let c = u16::from_le_bytes([data[i], data[i + 1]]);
                if c == 0 {
                    break;
                }
                out.push(c);
                i += 2;
            }
            Some(String::from_utf16_lossy(&out))
        } else {
            let end = data[start..].iter().position(|&b| b == 0)?;
            Some(String::from_utf8_lossy(&data[start..start + end]).to_string())
        }
    };
    if base < data.len() && header_size > 0 {
        let base_path = read_z(base, false).unwrap_or_default();
        let suffix_path = if suffix < data.len() { read_z(suffix, false).unwrap_or_default() } else { String::new() };
        if !base_path.is_empty() {
            return Some(format!("{base_path}{suffix_path}"));
        }
    }
    None
}

/// Add/remove Floating Dock from the current user's startup (Run key).
pub fn set_autostart(enable: bool) -> bool {
    let key = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    if enable {
        let exe = exe_path();
        if exe.is_empty() {
            return false;
        }
        reg_set_string(key, "FloatingDock", &format!("\"{}\"", exe))
    } else {
        reg_delete_value(key, "FloatingDock");
        true
    }
}

pub fn autostart_enabled() -> bool {
    reg_get_string(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Run", "FloatingDock").is_some()
}

/// Read the current username (short).
pub fn username() -> String {
    env_var("USERNAME").unwrap_or_else(|| "User".into())
}

/// Read the computer name.
pub fn computer_name() -> String {
    env_var("COMPUTERNAME").unwrap_or_else(|| "PC".into())
}

/// True when the process is elevated (admin) — used to hint about UAC.
pub fn is_elevated() -> bool {
    unsafe { is_user_an_admin_best_effort() }
}

unsafe fn is_user_an_admin_best_effort() -> bool {
    // shell32!IsUserAnAdmin is available in the bundled import library.
    extern "system" {
        fn IsUserAnAdmin() -> BOOL;
    }
    IsUserAnAdmin() != 0
}

/// Send a file to the recycle bin via SHFileOperationW (double-NUL list).
pub fn recycle_file(path: &str) -> bool {
    #[repr(C)]
    struct SHFILEOPSTRUCTW {
        hwnd: HWND,
        wFunc: UINT,
        pFrom: *const u16,
        pTo: *const u16,
        fFlags: u16,
        fAnyOperationsAborted: BOOL,
        hNameMappings: *mut c_void,
        lpszProgressTitle: *const u16,
    }
    let mut from = to_wide_raw(path);
    from.push(0); // double NUL terminated
    let op = SHFILEOPSTRUCTW {
        hwnd: 0,
        wFunc: 0x0003, // FO_DELETE
        pFrom: from.as_ptr(),
        pTo: std::ptr::null(),
        fFlags: 0x0040 | 0x0010 | 0x0004, // ALLOWUNDO | NOCONFIRMATION | SILENT
        fAnyOperationsAborted: 0,
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: std::ptr::null(),
    };
    extern "system" {
        fn SHFileOperationW(op: *const SHFILEOPSTRUCTW) -> i32;
    }
    unsafe { SHFileOperationW(&op) == 0 }
}

/// All files in a folder (non-recursive), for folder stacks and menus.
pub fn list_folder(dir: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let pattern = format!("{}\\*", dir.trim_end_matches(['\\', '/']));
    let w = to_wide(&pattern);
    let mut data = WIN32_FIND_DATAW::default();
    let find = unsafe { FindFirstFileW(w.as_ptr(), &mut data) };
    if find == INVALID_HANDLE_VALUE || find == 0 {
        return out;
    }
    loop {
        let name = from_wide(&data.cFileName);
        if name != "." && name != ".." {
            let is_directory = (data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0;
            out.push((name, is_directory));
        }
        if unsafe { FindNextFileW(find, &mut data) } == 0 {
            break;
        }
    }
    unsafe { FindClose(find) };
    out.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    out
}

/// Standard user folders for quick navigation.
pub fn user_folders() -> Vec<(String, String)> {
    let home = env_var("USERPROFILE").unwrap_or_default();
    let mut out = vec![("Home".to_string(), home.clone())];
    for (name, sub) in [("Desktop", "Desktop"), ("Documents", "Documents"), ("Downloads", "Downloads"), ("Pictures", "Pictures"), ("Music", "Music"), ("Videos", "Videos")] {
        let p = format!("{}\\{}", home, sub);
        if path_exists(&p) {
            out.push((name.to_string(), p));
        }
    }
    out
}

/// Root drives currently mounted and ready.
pub fn drives() -> Vec<String> {
    let mask = unsafe { GetLogicalDrives() };
    let mut out = Vec::new();
    for i in 0..26 {
        if mask & (1 << i) != 0 {
            let root = format!("{}:\\", (b'A' + i as u8) as char);
            if path_exists(&root) {
                out.push(root);
            }
        }
    }
    out
}
