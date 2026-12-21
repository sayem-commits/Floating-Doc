//! String, timing and small Win32 helper utilities.
#![allow(dead_code)]

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::OnceLock;
use std::time::Instant;

use super::ffi::*;

/// Encode a Rust string to a NUL-terminated UTF-16 buffer (safe for Win32).
pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Encode without the trailing NUL (for APIs that take a length).
pub fn to_wide_raw(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

pub fn to_wide_os(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// Convert a NUL-terminated UTF-16 buffer to a String.
pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Decode a UTF-16 buffer of fixed capacity (stopping at NUL).
pub fn wide_to_string(buf: &[u16]) -> String {
    from_wide(buf)
}

pub fn ptr_to_string(buf: &[u16], len: usize) -> String {
    String::from_utf16_lossy(&buf[..len.min(buf.len())])
}

/// `QueryFullProcessImageNameW` for a PID, or empty string on failure.
pub fn process_path(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h == 0 {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as DWORD;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut size);
        CloseHandle(h);
        if ok != 0 && size > 0 {
            Some(String::from_utf16_lossy(&buf[..size as usize]))
        } else {
            None
        }
    }
}

/// Current local wall-clock time.
pub fn local_time() -> SYSTEMTIME {
    let mut st = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut st) };
    st
}

/// Current time of day as (hours, minutes, seconds).
pub fn local_hms() -> (u32, u32, u32) {
    let st = local_time();
    (st.wHour as u32, st.wMinute as u32, st.wSecond as u32)
}

/// Monotonic milliseconds since process start (cheap, for animations).
pub fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    let start = START.get_or_init(Instant::now);
    start.elapsed().as_millis() as u64
}

/// System tick count in ms (wraps after 49 days).
pub fn tick_ms() -> u64 {
    unsafe { GetTickCount64() }
}

/// Days since the Unix epoch for a civil date (Howard Hinnant's algorithm).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Convert a local SYSTEMTIME date to "days since epoch" + ms of day in UTC.
/// (Windows SYSTEMTIME from GetLocalTime is local time; we convert it back to
/// UTC via SystemTimeToTzSpecificLocalTime only for display ordering, so for
/// our clock we simply show local time directly.)
pub fn local_minutes_of_day() -> u32 {
    let st = local_time();
    st.wHour as u32 * 60 + st.wMinute as u32
}

const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// Format the menu bar clock: `Mon 21 Dec  14:05`.
pub fn format_clock(st: &SYSTEMTIME) -> String {
    let wd = DAYS.get(st.wDayOfWeek as usize).copied().unwrap_or("");
    let mo = MONTHS.get(st.wMonth.saturating_sub(1) as usize).copied().unwrap_or("");
    format!("{} {} {}  {:02}:{:02}", wd, st.wDay, mo, st.wHour, st.wMinute)
}

/// Format a short date only: `Mon 21 Dec`.
pub fn format_date(st: &SYSTEMTIME) -> String {
    let wd = DAYS.get(st.wDayOfWeek as usize).copied().unwrap_or("");
    let mo = MONTHS.get(st.wMonth.saturating_sub(1) as usize).copied().unwrap_or("");
    format!("{} {} {}", wd, st.wDay, mo)
}

/// Format a Windows FILETIME as `2024-05-01 13:40`.
pub fn format_filetime(ft: &FILETIME) -> String {
    let mut st = SYSTEMTIME::default();
    let mut local = FILETIME::default();
    unsafe {
        if FileTimeToLocalFileTime(ft, &mut local) == 0 {
            return String::new();
        }
        if FileTimeToSystemTime(&local, &mut st) == 0 {
            return String::new();
        }
    }
    format!("{:04}-{:02}-{:02} {:02}:{:02}", st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute)
}

/// Human-readable "x minutes ago" for file listings.
pub fn relative_time(ft: &FILETIME) -> String {
    let mut local = FILETIME::default();
    let mut st = SYSTEMTIME::default();
    unsafe {
        if FileTimeToLocalFileTime(ft, &mut local) == 0 || FileTimeToSystemTime(&local, &mut st) == 0 {
            return String::new();
        }
    }
    let then = days_from_civil(st.wYear as i64, st.wMonth as i64, st.wDay as i64) * 86400
        + st.wHour as i64 * 3600
        + st.wMinute as i64 * 60
        + st.wSecond as i64;
    let now_st = local_time();
    let now = days_from_civil(now_st.wYear as i64, now_st.wMonth as i64, now_st.wDay as i64) * 86400
        + now_st.wHour as i64 * 3600
        + now_st.wMinute as i64 * 60
        + now_st.wSecond as i64;
    let diff = (now - then).max(0);
    if diff < 60 {
        "just now".into()
    } else if diff < 3600 {
        format!("{} min ago", diff / 60)
    } else if diff < 86400 {
        format!("{} h ago", diff / 3600)
    } else if diff < 86400 * 7 {
        format!("{} d ago", diff / 86400)
    } else {
        format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay)
    }
}

/// Expand `%VAR%` environment strings.
pub fn expand_env(s: &str) -> String {
    let w = to_wide(s);
    let needed = unsafe { ExpandEnvironmentStringsW(w.as_ptr(), std::ptr::null_mut(), 0) };
    if needed == 0 {
        return s.to_string();
    }
    let mut out = vec![0u16; needed as usize];
    let n = unsafe { ExpandEnvironmentStringsW(w.as_ptr(), out.as_mut_ptr(), needed) };
    if n == 0 {
        return s.to_string();
    }
    from_wide(&out)
}

/// Read an environment variable (expanded).
pub fn env_var(name: &str) -> Option<String> {
    let w = to_wide(name);
    let needed = unsafe { GetEnvironmentVariableW(w.as_ptr(), std::ptr::null_mut(), 0) };
    if needed == 0 {
        return None;
    }
    let mut out = vec![0u16; needed as usize];
    let n = unsafe { GetEnvironmentVariableW(w.as_ptr(), out.as_mut_ptr(), needed) };
    if n == 0 {
        None
    } else {
        Some(String::from_utf16_lossy(&out[..n as usize]))
    }
}

/// Windows build number (e.g. 19045 for Windows 10 22H2).
pub fn windows_build() -> u32 {
    let mut info = OSVERSIONINFOW::default();
    info.dwOSVersionInfoSize = std::mem::size_of::<OSVERSIONINFOW>() as DWORD;
    unsafe { RtlGetVersion(&mut info) };
    info.dwBuildNumber
}

/// Windows major version (10 or 11-ish; both report 10 with build numbers).
pub fn windows_major() -> u32 {
    let mut info = OSVERSIONINFOW::default();
    info.dwOSVersionInfoSize = std::mem::size_of::<OSVERSIONINFOW>() as DWORD;
    unsafe { RtlGetVersion(&mut info) };
    info.dwMajorVersion
}

/// True when a file or directory exists.
pub fn path_exists(path: &str) -> bool {
    let w = to_wide(path);
    unsafe { GetFileAttributesW(w.as_ptr()) != 0xFFFF_FFFF }
}

/// True when `path` is a directory.
pub fn is_dir(path: &str) -> bool {
    let w = to_wide(path);
    let attr = unsafe { GetFileAttributesW(w.as_ptr()) };
    attr != 0xFFFF_FFFF && (attr & FILE_ATTRIBUTE_DIRECTORY) != 0
}

/// Directory of the running executable.
pub fn exe_dir() -> String {
    let mut buf = [0u16; 1024];
    let n = unsafe { GetModuleFileNameW(0, buf.as_mut_ptr(), buf.len() as DWORD) };
    if n == 0 {
        return String::new();
    }
    let full = String::from_utf16_lossy(&buf[..n as usize]);
    match full.rfind(['\\', '/']) {
        Some(i) => full[..i].to_string(),
        None => full,
    }
}

/// Full path of the running executable.
pub fn exe_path() -> String {
    let mut buf = [0u16; 1024];
    let n = unsafe { GetModuleFileNameW(0, buf.as_mut_ptr(), buf.len() as DWORD) };
    if n == 0 {
        String::new()
    } else {
        String::from_utf16_lossy(&buf[..n as usize])
    }
}

/// `%APPDATA%\FloatingDock` (created on demand).
pub fn app_data_dir() -> String {
    let base = env_var("APPDATA").unwrap_or_else(|| ".".to_string());
    let dir = format!("{}\\FloatingDock", base);
    if !path_exists(&dir) {
        let w = to_wide(&dir);
        unsafe { CreateDirectoryW(w.as_ptr(), std::ptr::null()) };
    }
    dir
}

/// File name (last path component).
pub fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).to_string()
}

/// Stem of a file name (without the last extension).
pub fn file_stem(path: &str) -> String {
    let name = file_name(path);
    match name.rfind('.') {
        Some(i) if i > 0 => name[..i].to_string(),
        _ => name,
    }
}

/// Lowercase extension without the dot.
pub fn extension(path: &str) -> String {
    let name = file_name(path);
    match name.rfind('.') {
        Some(i) => name[i + 1..].to_ascii_lowercase(),
        None => String::new(),
    }
}

/// Nice display name for a path: drops `.exe`/`.lnk` and turns `_`/`-` into spaces.
pub fn display_name(path: &str) -> String {
    let stem = file_stem(path);
    let ext = extension(path);
    if ext == "lnk" {
        // Shortcuts carry their own display name; use the file stem as fallback.
        return stem;
    }
    if ext == "exe" || ext == "url" {
        return stem;
    }
    file_name(path)
}

/// Join a directory and a child name.
pub fn join(dir: &str, name: &str) -> String {
    if dir.ends_with('\\') || dir.ends_with('/') {
        format!("{dir}{name}")
    } else {
        format!("{dir}\\{name}")
    }
}

/// Free / total space in bytes for the drive holding `path`.
pub fn disk_space(path: &str) -> Option<(u64, u64)> {
    let root: String = match path.find(':') {
        Some(i) => format!("{}:\\", &path[..=i]),
        None => path.to_string(),
    };
    let w = to_wide(&root);
    let mut free = 0u64;
    let mut total = 0u64;
    let ok = unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut free, &mut total, std::ptr::null_mut()) };
    if ok != 0 && total > 0 {
        Some((free, total))
    } else {
        None
    }
}

/// Format bytes as "12.3 MB".
pub fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[0])
    } else {
        format!("{:.1} {}", value, UNITS[unit])
    }
}

/// Simple FNV-1a hash for cache keys.
pub fn hash_str(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01B3);
    }
    h
}

/// Lowercase a string (fast ASCII path, full Unicode fallback).
pub fn lower(s: &str) -> String {
    s.to_lowercase()
}

/// Query a REG_SZ value under HKCU/HKLM.
pub fn reg_get_string(root: HKEY, subkey: &str, name: &str) -> Option<String> {
    let sub = to_wide(subkey);
    let val = to_wide(name);
    let mut size: DWORD = 0;
    let rc = unsafe {
        RegGetValueW(
            root,
            sub.as_ptr(),
            val.as_ptr(),
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if rc != 0 || size == 0 {
        return None;
    }
    let mut buf = vec![0u16; (size / 2 + 1) as usize];
    let rc = unsafe {
        RegGetValueW(
            root,
            sub.as_ptr(),
            val.as_ptr(),
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut _,
            &mut size,
        )
    };
    if rc != 0 {
        return None;
    }
    Some(from_wide(&buf))
}

/// Query a REG_DWORD value.
pub fn reg_get_u32(root: HKEY, subkey: &str, name: &str) -> Option<u32> {
    let sub = to_wide(subkey);
    let val = to_wide(name);
    let mut data: u32 = 0;
    let mut size: DWORD = 4;
    let rc = unsafe {
        RegGetValueW(
            root,
            sub.as_ptr(),
            val.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut data as *mut u32 as *mut _,
            &mut size,
        )
    };
    if rc == 0 {
        Some(data)
    } else {
        None
    }
}

pub fn reg_set_string(subkey: &str, name: &str, value: &str) -> bool {
    let sub = to_wide(subkey);
    let val = to_wide(name);
    let data = to_wide_raw(value);
    let bytes = (data.len() + 1) * 2;
    let rc = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            sub.as_ptr(),
            val.as_ptr(),
            1, // REG_SZ
            data.as_ptr() as *const _,
            bytes as DWORD,
        )
    };
    rc == 0
}

pub fn reg_delete_value(subkey: &str, name: &str) -> bool {
    let sub = to_wide(subkey);
    let val = to_wide(name);
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, sub.as_ptr(), val.as_ptr()) == 0 }
}

/// Whether Windows is running with a remote desktop session.
pub fn is_remote_session() -> bool {
    unsafe { GetSystemMetrics(SM_REMOTESESSION) != 0 }
}

/// Play the standard "ding" (used for errors / new message style alerts).
pub fn beep_info() {
    unsafe {
        MessageBeep(0x0000_0040);
    }
}

/// Key state helpers for modifier keys.
pub fn pressed(vk: i32) -> bool {
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
}

pub fn shift_down() -> bool {
    pressed(VK_SHIFT as i32) || pressed(VK_LSHIFT as i32)
}
pub fn ctrl_down() -> bool {
    pressed(VK_CONTROL as i32) || pressed(VK_LCONTROL as i32)
}
pub fn alt_down() -> bool {
    pressed(VK_MENU as i32) || pressed(VK_LMENU as i32)
}
pub fn win_down() -> bool {
    pressed(VK_LWIN as i32) || pressed(VK_RWIN as i32)
}

/// Simulate a key press (for Spotlight: sending a key to the system, etc.).
pub fn send_key(vk: u8) {
    unsafe {
        keybd_event(vk, 0, 0, 0);
        keybd_event(vk, 0, KEYEVENTF_KEYUP, 0);
    }
}

/// Bring `hwnd` to the foreground, attaching to the current foreground
/// thread's input queue when Windows refuses a background process. Also
/// takes keyboard focus so text windows receive WM_CHAR/WM_KEYDOWN.
pub fn force_foreground(hwnd: HWND) {
    unsafe {
        let fg = GetForegroundWindow();
        if fg != hwnd {
            let fg_tid = GetWindowThreadProcessId(fg, std::ptr::null_mut());
            let my_tid = GetCurrentThreadId();
            if fg_tid != 0 && fg_tid != my_tid {
                AttachThreadInput(my_tid, fg_tid, 1);
                SetForegroundWindow(hwnd);
                BringWindowToTop(hwnd);
                AttachThreadInput(my_tid, fg_tid, 0);
            } else {
                SetForegroundWindow(hwnd);
                BringWindowToTop(hwnd);
            }
        }
        SetFocus(hwnd);
    }
}

/// Resolve a PID to its executable path (accessible wrapper).
pub fn pid_path(pid: u32) -> String {
    process_path(pid).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_names() {
        assert_eq!(file_name("C:\\Windows\\notepad.exe"), "notepad.exe");
        assert_eq!(file_stem("C:\\Windows\\notepad.exe"), "notepad");
        assert_eq!(display_name("C:\\Windows\\notepad.exe"), "notepad");
        assert_eq!(display_name("C:\\x\\My App.lnk"), "My App");
        assert_eq!(extension("C:\\x\\a.PNG"), "png");
        assert_eq!(join("C:\\x", "y"), "C:\\x\\y");
        assert_eq!(join("C:\\x\\", "y"), "C:\\x\\y");
        assert_eq!(human_bytes(1536), "1.5 KB");
        assert_eq!(human_bytes(512), "512 B");
    }

    #[test]
    fn civil_days() {
        // 1970-01-01 is day 0
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(1970, 1, 2), 1);
        assert_eq!(days_from_civil(2000, 1, 1), 10957);
        assert_eq!(days_from_civil(2024, 1, 1), 19723);
    }
}
