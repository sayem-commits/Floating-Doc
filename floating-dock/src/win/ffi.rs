//! Hand-written Win32 bindings.
//!
//! Floating Dock deliberately has **zero crate dependencies**: rather than
//! pulling `windows`/`windows-sys` (tens of megabytes of generated bindings),
//! this module declares exactly the functions, constants and structs the app
//! uses. Compile time is a couple of seconds and the release binary is small.
#![allow(non_snake_case, non_camel_case_types, dead_code, clippy::upper_case_acronyms)]

use std::ffi::c_void;

// ---------------------------------------------------------------------------
// Basic types
// ---------------------------------------------------------------------------
pub type BOOL = i32;
pub type BYTE = u8;
pub type UINT = u32;
pub type DWORD = u32;
pub type WORD = u16;
pub type LONG = i32;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type LRESULT = isize;
pub type HWND = isize;
pub type HDC = isize;
pub type HINSTANCE = isize;
pub type HICON = isize;
pub type HCURSOR = isize;
pub type HBRUSH = isize;
pub type HBITMAP = isize;
pub type HMENU = isize;
pub type HFONT = isize;
pub type HRGN = isize;
pub type HANDLE = isize;
pub type HKEY = isize;
pub type HIMAGELIST = isize;
pub type LPCWSTR = *const u16;
pub type LPWSTR = *mut u16;
pub type LPVOID = *mut c_void;
pub type LPCVOID = *const c_void;
pub type COLORREF = u32;
pub type ATOM = u16;

pub type WNDPROC = unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT;
pub type HOOKPROC = unsafe extern "system" fn(i32, WPARAM, LPARAM) -> LRESULT;
pub type HHOOK = isize;
pub type HKL = isize;

pub const TRUE: BOOL = 1;
pub const FALSE: BOOL = 0;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl RECT {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct SIZE {
    pub cx: i32,
    pub cy: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: UINT,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: DWORD,
    pub pt: POINT,
    pub lPrivate: DWORD,
}

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cbSize: UINT,
    pub style: UINT,
    pub lpfnWndProc: Option<WNDPROC>,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: LPCWSTR,
    pub lpszClassName: LPCWSTR,
    pub hIconSm: HICON,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct FILETIME {
    pub dwLowDateTime: DWORD,
    pub dwHighDateTime: DWORD,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct SYSTEMTIME {
    pub wYear: WORD,
    pub wMonth: WORD,
    pub wDayOfWeek: WORD,
    pub wDay: WORD,
    pub wHour: WORD,
    pub wMinute: WORD,
    pub wSecond: WORD,
    pub wMilliseconds: WORD,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct OSVERSIONINFOW {
    pub dwOSVersionInfoSize: DWORD,
    pub dwMajorVersion: DWORD,
    pub dwMinorVersion: DWORD,
    pub dwBuildNumber: DWORD,
    pub dwPlatformId: DWORD,
    pub szCSDVersion: [u16; 128],
}

impl Default for OSVERSIONINFOW {
    fn default() -> Self {
        unsafe { std::mem::zeroed() }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MEMORYSTATUSEX {
    pub dwLength: DWORD,
    pub dwMemoryLoad: DWORD,
    pub ullTotalPhys: u64,
    pub ullAvailPhys: u64,
    pub ullTotalPageFile: u64,
    pub ullAvailPageFile: u64,
    pub ullTotalVirtual: u64,
    pub ullAvailVirtual: u64,
    pub ullAvailExtendedVirtual: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct SYSTEM_POWER_STATUS {
    pub ACLineStatus: BYTE,
    pub BatteryFlag: BYTE,
    pub BatteryLifePercent: BYTE,
    pub SystemStatusFlag: BYTE,
    pub BatteryLifeTime: DWORD,
    pub BatteryFullLifeTime: DWORD,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct BLENDFUNCTION {
    pub BlendOp: BYTE,
    pub BlendFlags: BYTE,
    pub SourceConstantAlpha: BYTE,
    pub AlphaFormat: BYTE,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RGBQUAD {
    pub rgbBlue: BYTE,
    pub rgbGreen: BYTE,
    pub rgbRed: BYTE,
    pub rgbReserved: BYTE,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct BITMAPINFOHEADER {
    pub biSize: DWORD,
    pub biWidth: i32,
    pub biHeight: i32,
    pub biPlanes: WORD,
    pub biBitCount: WORD,
    pub biCompression: DWORD,
    pub biSizeImage: DWORD,
    pub biXPelsPerMeter: i32,
    pub biYPelsPerMeter: i32,
    pub biClrUsed: DWORD,
    pub biClrImportant: DWORD,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct BITMAPINFO {
    pub bmiHeader: BITMAPINFOHEADER,
    pub bmiColors: [RGBQUAD; 1],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct BITMAP {
    pub bmType: i32,
    pub bmWidth: i32,
    pub bmHeight: i32,
    pub bmWidthBytes: i32,
    pub bmPlanes: WORD,
    pub bmBitsPixel: WORD,
    pub bmBits: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ICONINFO {
    pub fIcon: BOOL,
    pub xHotspot: DWORD,
    pub yHotspot: DWORD,
    pub hbmMask: HBITMAP,
    pub hbmColor: HBITMAP,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct SHFILEINFOW {
    pub hIcon: HICON,
    pub iIcon: i32,
    pub dwAttributes: DWORD,
    pub szDisplayName: [u16; 260],
    pub szTypeName: [u16; 80],
}

impl Default for SHFILEINFOW {
    fn default() -> Self {
        SHFILEINFOW {
            hIcon: 0,
            iIcon: 0,
            dwAttributes: 0,
            szDisplayName: [0; 260],
            szTypeName: [0; 80],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct SHSTOCKICONINFO {
    pub cbSize: DWORD,
    pub hIcon: HICON,
    pub iSysImageIndex: i32,
    pub iIcon: i32,
    pub szPath: [u16; 260],
}

impl Default for SHSTOCKICONINFO {
    fn default() -> Self {
        SHSTOCKICONINFO { cbSize: std::mem::size_of::<SHSTOCKICONINFO>() as DWORD, hIcon: 0, iSysImageIndex: 0, iIcon: 0, szPath: [0; 260] }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MONITORINFO {
    pub cbSize: DWORD,
    pub rcMonitor: RECT,
    pub rcWork: RECT,
    pub dwFlags: DWORD,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct WIN32_FIND_DATAW {
    pub dwFileAttributes: DWORD,
    pub ftCreationTime: FILETIME,
    pub ftLastAccessTime: FILETIME,
    pub ftLastWriteTime: FILETIME,
    pub nFileSizeHigh: DWORD,
    pub nFileSizeLow: DWORD,
    pub dwReserved0: DWORD,
    pub dwReserved1: DWORD,
    pub cFileName: [u16; 260],
    pub cAlternateFileName: [u16; 14],
}

impl Default for WIN32_FIND_DATAW {
    fn default() -> Self {
        // Safety: all fields are plain integers / arrays.
        unsafe { std::mem::zeroed() }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct TRACKMOUSEEVENT {
    pub cbSize: DWORD,
    pub dwFlags: DWORD,
    pub hwndTrack: HWND,
    pub dwHoverTime: DWORD,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct GUID {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct LUID {
    pub LowPart: DWORD,
    pub HighPart: LONG,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct LUID_AND_ATTRIBUTES {
    pub Luid: LUID,
    pub Attributes: DWORD,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct TOKEN_PRIVILEGES {
    pub PrivilegeCount: DWORD,
    pub Privileges: [LUID_AND_ATTRIBUTES; 1],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct SHQUERYRBINFO {
    pub cbSize: DWORD,
    pub i64Size: i64,
    pub i64NumItems: i64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MENUITEMINFOW {
    pub cbSize: UINT,
    pub fMask: UINT,
    pub fType: UINT,
    pub fState: UINT,
    pub wID: UINT,
    pub hSubMenu: HMENU,
    pub hbmpChecked: HBITMAP,
    pub hbmpUnchecked: HBITMAP,
    pub dwItemData: usize,
    pub dwTypeData: LPWSTR,
    pub cch: UINT,
    pub hbmpItem: HBITMAP,
}

impl Default for MENUITEMINFOW {
    fn default() -> Self {
        MENUITEMINFOW {
            cbSize: std::mem::size_of::<MENUITEMINFOW>() as UINT,
            fMask: 0,
            fType: 0,
            fState: 0,
            wID: 0,
            hSubMenu: 0,
            hbmpChecked: 0,
            hbmpUnchecked: 0,
            dwItemData: 0,
            dwTypeData: std::ptr::null_mut(),
            cch: 0,
            hbmpItem: 0,
        }
    }
}

#[repr(C)]
pub struct PROCESSENTRY32W {
    pub dwSize: DWORD,
    pub cntUsage: DWORD,
    pub th32ProcessID: DWORD,
    pub th32DefaultHeapID: usize,
    pub th32ModuleID: DWORD,
    pub cntThreads: DWORD,
    pub th32ParentProcessID: DWORD,
    pub pcPriClassBase: i32,
    pub dwFlags: DWORD,
    pub szExeFile: [u16; 260],
}

impl Default for PROCESSENTRY32W {
    fn default() -> Self {
        PROCESSENTRY32W {
            dwSize: 0,
            cntUsage: 0,
            th32ProcessID: 0,
            th32DefaultHeapID: 0,
            th32ModuleID: 0,
            cntThreads: 0,
            th32ParentProcessID: 0,
            pcPriClassBase: 0,
            dwFlags: 0,
            szExeFile: [0; 260],
        }
    }
}

#[repr(C)]
pub struct NOTIFYICONDATAW {
    pub cbSize: DWORD,
    pub hWnd: HWND,
    pub uID: UINT,
    pub uFlags: UINT,
    pub uCallbackMessage: UINT,
    pub hIcon: HICON,
    pub szTip: [u16; 128],
    pub dwState: DWORD,
    pub dwStateMask: DWORD,
    pub szInfo: [u16; 256],
    pub uVersion: UINT,
    pub szInfoTitle: [u16; 64],
    pub dwInfoFlags: DWORD,
    pub guidItem: GUID,
    pub hBalloonIcon: HICON,
}

impl Default for NOTIFYICONDATAW {
    fn default() -> Self {
        unsafe { std::mem::zeroed() }
    }
}

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------
pub const WS_POPUP: DWORD = 0x8000_0000;
pub const WS_VISIBLE: DWORD = 0x1000_0000;
pub const WS_CHILD: DWORD = 0x4000_0000;
pub const WS_EX_LAYERED: DWORD = 0x0008_0000;
pub const WS_EX_TOPMOST: DWORD = 0x0000_0008;
pub const WS_EX_TOOLWINDOW: DWORD = 0x0000_0080;
pub const WS_EX_NOACTIVATE: DWORD = 0x0800_0000;
pub const WS_EX_APPWINDOW: DWORD = 0x0004_0000;
pub const WS_EX_TRANSPARENT: DWORD = 0x0000_0020;

pub const GWL_STYLE: i32 = -16;
pub const GWL_EXSTYLE: i32 = -20;

pub const WM_DESTROY: UINT = 0x0002;
pub const WM_ACTIVATE: UINT = 0x0006;
pub const WM_KILLFOCUS: UINT = 0x0008;
pub const WA_INACTIVE: UINT = 0;
pub const WM_CLOSE: UINT = 0x0010;
pub const WM_QUERYENDSESSION: UINT = 0x0011;
pub const WM_ENDSESSION: UINT = 0x0016;
pub const WM_SETTINGCHANGE: UINT = 0x001A;
pub const WM_DISPLAYCHANGE: UINT = 0x007E;
pub const WM_TIMER: UINT = 0x0113;
pub const WM_HOTKEY: UINT = 0x0312;
pub const WM_MOUSEMOVE: UINT = 0x0200;
pub const WM_LBUTTONDOWN: UINT = 0x0201;
pub const WM_LBUTTONUP: UINT = 0x0202;
pub const WM_LBUTTONDBLCLK: UINT = 0x0203;
pub const WM_RBUTTONDOWN: UINT = 0x0204;
pub const WM_RBUTTONUP: UINT = 0x0205;
pub const WM_MOUSEWHEEL: UINT = 0x020A;
pub const WM_CREATE: UINT = 0x0001;
pub const WM_DROPFILES: UINT = 0x0233;
pub const WM_MOUSEACTIVATE: UINT = 0x0021;
pub const WM_MOUSELEAVE: UINT = 0x02A3;
pub const WM_CAPTURECHANGED: UINT = 0x0215;
pub const WM_DPICHANGED: UINT = 0x02E0;
pub const WM_KEYDOWN: UINT = 0x0100;
pub const WM_KEYUP: UINT = 0x0101;
pub const WM_CHAR: UINT = 0x0102;
pub const WM_SYSKEYDOWN: UINT = 0x0104;
pub const WM_APP: UINT = 0x8000;
pub const WM_USER: UINT = 0x0400;

/// Private message: settings changed, reload config and repaint.
pub const WM_FD_RELOAD: UINT = WM_APP + 1;
/// Private message: tray icon callback.
pub const WM_FD_TRAY: UINT = WM_APP + 2;
/// Private message: open Spotlight.
pub const WM_FD_SPOTLIGHT: UINT = WM_APP + 3;
/// Private message: toggle Launchpad.
pub const WM_FD_LAUNCHPAD: UINT = WM_APP + 4;
/// Private message: open Settings.
pub const WM_FD_SETTINGS: UINT = WM_APP + 5;

pub const SW_HIDE: i32 = 0;
pub const SW_SHOWNORMAL: i32 = 1;
pub const SW_SHOWMINIMIZED: i32 = 2;
pub const SW_SHOW: i32 = 5;
pub const SW_MINIMIZE: i32 = 6;
pub const SW_RESTORE: i32 = 9;

pub const SWP_NOSIZE: UINT = 0x0001;
pub const SWP_NOMOVE: UINT = 0x0002;
pub const SWP_NOZORDER: UINT = 0x0004;
pub const SWP_NOACTIVATE: UINT = 0x0010;
pub const SWP_FRAMECHANGED: UINT = 0x0020;
pub const SWP_SHOWWINDOW: UINT = 0x0040;
pub const SWP_HIDEWINDOW: UINT = 0x0080;
pub const HWND_TOPMOST: HWND = -1;
pub const HWND_NOTOPMOST: HWND = -2;

pub const SW_SHOWNOACTIVATE: i32 = 4;

pub const SM_CXSCREEN: i32 = 0;
pub const SM_CYSCREEN: i32 = 1;
pub const SM_CMONITORS: i32 = 80;
pub const SM_REMOTESESSION: i32 = 0x1000;

pub const MONITOR_DEFAULTTONEAREST: DWORD = 2;
pub const SPI_GETWORKAREA: UINT = 0x0030;

pub const PROCESS_QUERY_LIMITED_INFORMATION: DWORD = 0x1000;
pub const SYNCHRONIZE: DWORD = 0x0010_0000;

pub const CREATE_NO_WINDOW: DWORD = 0x0800_0000;
pub const CREATE_NEW_PROCESS_GROUP: DWORD = 0x0000_0200;

pub const HKEY_CURRENT_USER: HKEY = 0x8000_0001u32 as i32 as isize;
pub const HKEY_LOCAL_MACHINE: HKEY = 0x8000_0002u32 as i32 as isize;
pub const KEY_READ: DWORD = 0x0002_0019;
pub const KEY_WRITE: DWORD = 0x0002_0006;
pub const RRF_RT_REG_SZ: DWORD = 0x0000_0002;
pub const RRF_RT_REG_EXPAND_SZ: DWORD = 0x0000_0004;
pub const RRF_RT_REG_DWORD: DWORD = 0x0000_0010;

pub const AC_SRC_OVER: BYTE = 0;
pub const AC_SRC_ALPHA: BYTE = 1;
pub const ULW_ALPHA: DWORD = 0x02;

pub const SHGFI_ICON: UINT = 0x0000_0100;
pub const SHGFI_LARGEICON: UINT = 0x0000_0000;
pub const SHGFI_PIDL: UINT = 0x0000_0008;
pub const SHGFI_USEFILEATTRIBUTES: UINT = 0x0000_0010;
pub const SHGFI_DISPLAYNAME: UINT = 0x0000_0200;
pub const SHGFI_TYPENAME: UINT = 0x0000_0400;

pub const CSIDL_BITBUCKET: i32 = 0x000A;
pub const CSIDL_DRIVES: i32 = 0x0011;

pub const SIID_RECYCLER: i32 = 29;
pub const SIID_RECYCLERFULL: i32 = 30;

pub const MF_STRING: UINT = 0x0000;
pub const MF_SEPARATOR: UINT = 0x0800;
pub const MF_CHECKED: UINT = 0x0008;
pub const MF_POPUP: UINT = 0x0010;
pub const MF_GRAYED: UINT = 0x0001;
pub const MF_DISABLED: UINT = 0x0002;
pub const MF_DEFAULT: UINT = 0x1000;

pub const TPM_LEFTALIGN: UINT = 0x0000;
pub const TPM_CENTERALIGN: UINT = 0x0004;
pub const TPM_RIGHTALIGN: UINT = 0x0008;
pub const TPM_RIGHTBUTTON: UINT = 0x0002;
pub const TPM_BOTTOMALIGN: UINT = 0x0020;
pub const TPM_NONOTIFY: UINT = 0x0080;
pub const TPM_RETURNCMD: UINT = 0x0100;
pub const TPM_WORKAREA: UINT = 0x10000;

pub const NIM_ADD: DWORD = 0;
pub const NIM_MODIFY: DWORD = 1;
pub const NIM_DELETE: DWORD = 2;
pub const NIF_MESSAGE: UINT = 0x01;
pub const NIF_ICON: UINT = 0x02;
pub const NIF_TIP: UINT = 0x04;

pub const MB_OK: UINT = 0x0;
pub const MB_ICONINFORMATION: UINT = 0x40;
pub const MB_ICONWARNING: UINT = 0x30;
pub const MB_ICONERROR: UINT = 0x10;
pub const MB_YESNO: UINT = 0x4;
pub const IDYES: i32 = 6;

pub const EWX_LOGOFF: UINT = 0x0;
pub const EWX_SHUTDOWN: UINT = 0x1;
pub const EWX_REBOOT: UINT = 0x2;
pub const EWX_POWEROFF: UINT = 0x8;
pub const EWX_FORCEIFHUNG: UINT = 0x10;

pub const TOKEN_ADJUST_PRIVILEGES: DWORD = 0x0020;
pub const TOKEN_QUERY: DWORD = 0x0008;
pub const SE_PRIVILEGE_ENABLED: DWORD = 0x0002;

pub const TME_HOVER: DWORD = 0x0000_0001;
pub const TME_LEAVE: DWORD = 0x0000_0002;

pub const KEYEVENTF_KEYUP: DWORD = 0x0002;
pub const VK_SHIFT: u32 = 0x10;
pub const VK_CONTROL: u32 = 0x11;
pub const VK_MENU: u32 = 0x12;
pub const VK_LWIN: u32 = 0x5B;
pub const VK_RWIN: u32 = 0x5C;
pub const VK_LSHIFT: u32 = 0xA0;
pub const VK_LCONTROL: u32 = 0xA2;
pub const VK_LMENU: u32 = 0xA4;

pub const FILE_ATTRIBUTE_DIRECTORY: DWORD = 0x10;
pub const INVALID_HANDLE_VALUE: HANDLE = -1isize;
pub const COINIT_APARTMENTTHREADED: DWORD = 0x2;
pub const COINIT_DISABLE_OLE1DDE: DWORD = 0x4;
pub const CLSCTX_INPROC_SERVER: DWORD = 0x1;
pub const STGM_READ: DWORD = 0x0;

pub const DT_TOP: UINT = 0x0000;
pub const DT_LEFT: UINT = 0x0000;
pub const DT_CENTER: UINT = 0x0001;
pub const DT_RIGHT: UINT = 0x0002;
pub const DT_VCENTER: UINT = 0x0004;
pub const DT_WORDBREAK: UINT = 0x0010;
pub const DT_SINGLELINE: UINT = 0x0020;
pub const DT_NOPREFIX: UINT = 0x0800;
pub const DT_END_ELLIPSIS: UINT = 0x8000;
pub const DT_CALCRECT: UINT = 0x0400;
pub const DT_EXPANDTABS: UINT = 0x0040;

pub const ANTIALIASED_QUALITY: u32 = 4;
pub const CLEARTYPE_QUALITY: u32 = 5;
pub const DEFAULT_CHARSET: DWORD = 1;
pub const TRANSPARENT: i32 = 1;
pub const DIB_RGB_COLORS: UINT = 0;
pub const BI_RGB: DWORD = 0;
pub const PS_SOLID: i32 = 0;
pub const FW_REGULAR: i32 = 400;
pub const FW_MEDIUM: i32 = 500;
pub const FW_SEMIBOLD: i32 = 600;
pub const FW_BOLD: i32 = 700;

pub const SHERB_NOCONFIRMATION: DWORD = 0x1;
pub const SHERB_NOPROGRESSUI: DWORD = 0x2;
pub const SHERB_NOSOUND: DWORD = 0x4;

// ---------------------------------------------------------------------------
// DLL imports
// ---------------------------------------------------------------------------
#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassExW(wc: *const WNDCLASSEXW) -> ATOM;
    pub fn CreateWindowExW(
        ex_style: DWORD,
        class_name: LPCWSTR,
        window_name: LPCWSTR,
        style: DWORD,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: HWND,
        menu: HMENU,
        instance: HINSTANCE,
        param: LPVOID,
    ) -> HWND;
    pub fn DestroyWindow(hwnd: HWND) -> BOOL;
    pub fn DefWindowProcW(hwnd: HWND, msg: UINT, w: WPARAM, l: LPARAM) -> LRESULT;
    pub fn ShowWindow(hwnd: HWND, cmd: i32) -> BOOL;
    pub fn UpdateWindow(hwnd: HWND) -> BOOL;
    pub fn SetWindowPos(hwnd: HWND, after: HWND, x: i32, y: i32, cx: i32, cy: i32, flags: UINT) -> BOOL;
    pub fn GetWindowRect(hwnd: HWND, rect: *mut RECT) -> BOOL;
    pub fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> BOOL;
    pub fn IsWindow(hwnd: HWND) -> BOOL;
    pub fn IsWindowVisible(hwnd: HWND) -> BOOL;
    pub fn IsIconic(hwnd: HWND) -> BOOL;
    pub fn IsZoomed(hwnd: HWND) -> BOOL;
    pub fn GetForegroundWindow() -> HWND;
    pub fn SetForegroundWindow(hwnd: HWND) -> BOOL;
    pub fn BringWindowToTop(hwnd: HWND) -> BOOL;
    pub fn AllowSetForegroundWindow(pid: DWORD) -> BOOL;
    pub fn GetWindowThreadProcessId(hwnd: HWND, pid: *mut DWORD) -> DWORD;
    pub fn AttachThreadInput(id_attach: DWORD, id_attach_to: DWORD, attach: BOOL) -> BOOL;
    pub fn GetWindowTextW(hwnd: HWND, buf: LPWSTR, max: i32) -> i32;
    pub fn GetWindowTextLengthW(hwnd: HWND) -> i32;
    pub fn GetClassNameW(hwnd: HWND, buf: LPWSTR, max: i32) -> i32;
    pub fn GetWindowLongPtrW(hwnd: HWND, index: i32) -> isize;
    pub fn SetWindowLongPtrW(hwnd: HWND, index: i32, value: isize) -> isize;
    pub fn EnumWindows(cb: unsafe extern "system" fn(HWND, LPARAM) -> BOOL, lparam: LPARAM) -> BOOL;
    pub fn GetWindow(hwnd: HWND, cmd: UINT) -> HWND;
    pub fn GetAncestor(hwnd: HWND, flags: UINT) -> HWND;
    pub fn GetCursorPos(pt: *mut POINT) -> BOOL;
    pub fn SetCursorPos(x: i32, y: i32) -> BOOL;
    pub fn GetSystemMetrics(index: i32) -> i32;
    pub fn SystemParametersInfoW(action: UINT, param: UINT, pv: LPVOID, winini: UINT) -> BOOL;
    pub fn MonitorFromWindow(hwnd: HWND, flags: DWORD) -> isize;
    pub fn MonitorFromPoint(pt: POINT, flags: DWORD) -> isize;
    pub fn GetMonitorInfoW(monitor: isize, info: *mut MONITORINFO) -> BOOL;
    pub fn SetTimer(hwnd: HWND, id: usize, elapse: UINT, func: Option<unsafe extern "system" fn(HWND, UINT, usize, DWORD)>) -> usize;
    pub fn KillTimer(hwnd: HWND, id: usize) -> BOOL;
    pub fn RegisterHotKey(hwnd: HWND, id: i32, modifiers: UINT, vk: UINT) -> BOOL;
    pub fn UnregisterHotKey(hwnd: HWND, id: i32) -> BOOL;
    pub fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: UINT, max: UINT) -> BOOL;
    pub fn PeekMessageW(msg: *mut MSG, hwnd: HWND, min: UINT, max: UINT, remove: UINT) -> BOOL;
    pub fn TranslateMessage(msg: *const MSG) -> BOOL;
    pub fn DispatchMessageW(msg: *const MSG) -> LRESULT;
    pub fn PostMessageW(hwnd: HWND, msg: UINT, w: WPARAM, l: LPARAM) -> BOOL;
    pub fn PostQuitMessage(code: i32);
    pub fn SendMessageW(hwnd: HWND, msg: UINT, w: WPARAM, l: LPARAM) -> LRESULT;
    pub fn InvalidateRect(hwnd: HWND, rect: *const RECT, erase: BOOL) -> BOOL;
    pub fn RedrawWindow(hwnd: HWND, rect: *const RECT, rgn: HRGN, flags: UINT) -> BOOL;
    pub fn GetDC(hwnd: HWND) -> HDC;
    pub fn ReleaseDC(hwnd: HWND, dc: HDC) -> i32;
    pub fn FillRect(dc: HDC, rect: *const RECT, brush: HBRUSH) -> i32;
    pub fn DrawTextW(dc: HDC, text: LPCWSTR, count: i32, rect: *mut RECT, format: UINT) -> i32;
    pub fn SetFocus(hwnd: HWND) -> HWND;
    pub fn GetFocus() -> HWND;
    pub fn SetActiveWindow(hwnd: HWND) -> HWND;
    pub fn TrackMouseEvent(tme: *mut TRACKMOUSEEVENT) -> BOOL;
    pub fn SetCapture(hwnd: HWND) -> HWND;
    pub fn ReleaseCapture() -> BOOL;
    pub fn GetCapture() -> HWND;
    pub fn SetWindowTextW(hwnd: HWND, text: LPCWSTR) -> BOOL;
    pub fn MessageBoxW(hwnd: HWND, text: LPCWSTR, caption: LPCWSTR, flags: UINT) -> i32;
    pub fn MessageBeep(kind: UINT) -> BOOL;
    pub fn CreatePopupMenu() -> HMENU;
    pub fn AppendMenuW(menu: HMENU, flags: UINT, id: usize, text: LPCWSTR) -> BOOL;
    pub fn InsertMenuW(menu: HMENU, pos: UINT, flags: UINT, id: usize, text: LPCWSTR) -> BOOL;
    pub fn DestroyMenu(menu: HMENU) -> BOOL;
    pub fn TrackPopupMenuEx(menu: HMENU, flags: UINT, x: i32, y: i32, hwnd: HWND, params: *const c_void) -> BOOL;
    pub fn SetMenuDefaultItem(menu: HMENU, item: UINT, by_pos: UINT) -> BOOL;
    pub fn CheckMenuItem(menu: HMENU, id: UINT, flags: UINT) -> DWORD;
    pub fn EnableMenuItem(menu: HMENU, id: UINT, flags: UINT) -> DWORD;
    pub fn GetSystemMenu(hwnd: HWND, revert: BOOL) -> HMENU;
    pub fn SetProcessDPIAware() -> BOOL;
    pub fn GetDpiForSystem() -> UINT;
    pub fn GetDpiForWindow(hwnd: HWND) -> UINT;
    pub fn keybd_event(vk: BYTE, scan: BYTE, flags: DWORD, extra: usize);
    pub fn GetSystemMetricsForDpi(index: i32, dpi: UINT) -> i32;
    pub fn LockWorkStation() -> BOOL;
    pub fn ExitWindowsEx(flags: UINT, reason: DWORD) -> BOOL;
    pub fn GetWindowLongW(hwnd: HWND, index: i32) -> i32;
    pub fn PrivateExtractIconsW(
        file: LPCWSTR,
        index: i32,
        cx: i32,
        cy: i32,
        icons: *mut HICON,
        ids: *mut UINT,
        count: UINT,
        flags: UINT,
    ) -> UINT;
    pub fn DrawIconEx(
        dc: HDC,
        x: i32,
        y: i32,
        icon: HICON,
        cx: i32,
        cy: i32,
        step: UINT,
        brush: HBRUSH,
        flags: UINT,
    ) -> BOOL;
    pub fn DestroyIcon(icon: HICON) -> BOOL;
    pub fn GetIconInfo(icon: HICON, info: *mut ICONINFO) -> BOOL;
    pub fn GetCursorInfo(info: *mut CURSORINFO) -> BOOL;
    pub fn RegisterWindowMessageW(text: LPCWSTR) -> UINT;
    pub fn GetAsyncKeyState(vk: i32) -> i16;
    pub fn GetKeyState(vk: i32) -> i16;
    pub fn MessageBeepRaw(kind: UINT) -> BOOL;
    pub fn LoadImageW(inst: HINSTANCE, name: *const u16, kind: UINT, cx: i32, cy: i32, flags: UINT) -> HANDLE;
    pub fn DestroyCursor(cur: HCURSOR) -> BOOL;
    pub fn SetSystemCursor(cur: HCURSOR, id: DWORD) -> BOOL;
    pub fn GetMessagePos() -> DWORD;
    pub fn LoadIconW(inst: HINSTANCE, name: LPCWSTR) -> HICON;
    pub fn UpdateLayeredWindow(
        hwnd: HWND,
        dst_dc: HDC,
        dst_pt: *const POINT,
        size: *const SIZE,
        src_dc: HDC,
        src_pt: *const POINT,
        color_key: COLORREF,
        blend: *const BLENDFUNCTION,
        flags: DWORD,
    ) -> BOOL;
    pub fn SetLayeredWindowAttributes(hwnd: HWND, key: COLORREF, alpha: BYTE, flags: DWORD) -> BOOL;
    pub fn FindWindowW(class: LPCWSTR, title: LPCWSTR) -> HWND;
    pub fn FindWindowExW(parent: HWND, after: HWND, class: LPCWSTR, title: LPCWSTR) -> HWND;
    pub fn DragAcceptFiles(hwnd: HWND, accept: BOOL);
    pub fn DragQueryFileW(drop: HANDLE, index: UINT, buf: LPWSTR, size: UINT) -> UINT;
    pub fn DragFinish(drop: HANDLE);
    pub fn IsWindowUnicode(hwnd: HWND) -> BOOL;
    pub fn SetWindowRgn(hwnd: HWND, rgn: HRGN, redraw: BOOL) -> i32;
    pub fn MoveWindow(hwnd: HWND, x: i32, y: i32, w: i32, h: i32, repaint: BOOL) -> BOOL;
    pub fn GetKeyboardLayout(thread: DWORD) -> HKL;



















































































































































































    pub fn GetDesktopWindow() -> HWND;
    pub fn GetShellWindow() -> HWND;
    pub fn OpenClipboard(hwnd: HWND) -> BOOL;
    pub fn CloseClipboard() -> BOOL;
    pub fn EmptyClipboard() -> BOOL;
    pub fn SetClipboardData(fmt: UINT, mem: HANDLE) -> HANDLE;
    pub fn GetClipboardData(fmt: UINT) -> HANDLE;
    pub fn IsClipboardFormatAvailable(fmt: UINT) -> BOOL;































































































































































    pub fn SetWindowsHookExW(id: i32, proc_: Option<HOOKPROC>, module: HINSTANCE, thread: DWORD) -> HHOOK;
    pub fn UnhookWindowsHookEx(hook: HHOOK) -> BOOL;
    pub fn CallNextHookEx(hook: HHOOK, code: i32, w: WPARAM, l: LPARAM) -> LRESULT;
    pub fn MsgWaitForMultipleObjects(count: DWORD, handles: *const HANDLE, wait_all: BOOL, ms: DWORD, mask: DWORD) -> DWORD;
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct CURSORINFO {
    pub cbSize: DWORD,
    pub flags: DWORD,
    pub hCursor: HCURSOR,
    pub ptScreenPos: POINT,
}

#[link(name = "gdi32")]
extern "system" {
    pub fn CreateCompatibleDC(dc: HDC) -> HDC;
    pub fn DeleteDC(dc: HDC) -> BOOL;
    pub fn CreateDIBSection(dc: HDC, bmi: *const BITMAPINFO, usage: UINT, bits: *mut *mut c_void, section: HANDLE, offset: DWORD) -> HBITMAP;
    pub fn SelectObject(dc: HDC, obj: isize) -> isize;
    pub fn DeleteObject(obj: isize) -> BOOL;
    pub fn GetDIBits(dc: HDC, bmp: HBITMAP, start: UINT, lines: UINT, bits: LPVOID, bmi: *mut BITMAPINFO, usage: UINT) -> i32;
    pub fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: DWORD,
        underline: DWORD,
        strike_out: DWORD,
        charset: DWORD,
        out_precision: DWORD,
        clip_precision: DWORD,
        quality: DWORD,
        pitch_and_family: DWORD,
        face: LPCWSTR,
    ) -> HFONT;
    pub fn SetBkMode(dc: HDC, mode: i32) -> i32;
    pub fn SetBkColor(dc: HDC, color: COLORREF) -> COLORREF;
    pub fn SetTextColor(dc: HDC, color: COLORREF) -> COLORREF;
    pub fn GetTextExtentPoint32W(dc: HDC, text: LPCWSTR, count: i32, size: *mut SIZE) -> BOOL;
    pub fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
    pub fn CreatePen(style: i32, width: i32, color: COLORREF) -> isize;
    pub fn GetObjectW(obj: isize, size: i32, buf: LPVOID) -> i32;
    pub fn GetStockObject(index: i32) -> isize;
    pub fn GdiFlush() -> BOOL;
}

#[link(name = "shell32")]
extern "system" {
    pub fn ShellExecuteW(hwnd: HWND, verb: LPCWSTR, file: LPCWSTR, params: LPCWSTR, dir: LPCWSTR, show: i32) -> HINSTANCE;
    pub fn SHGetFileInfoW(path: LPCWSTR, attrs: DWORD, info: *mut SHFILEINFOW, size: UINT, flags: UINT) -> usize;
    pub fn SHGetSpecialFolderLocation(hwnd: HWND, csidl: i32, pidl: *mut *mut c_void) -> i32;
    pub fn SHGetStockIconInfo(id: i32, flags: UINT, info: *mut SHSTOCKICONINFO) -> i32;
    pub fn SHGetFolderPathW(hwnd: HWND, csidl: i32, token: HANDLE, flags: DWORD, path: LPWSTR) -> i32;
    pub fn SHEmptyRecycleBinW(hwnd: HWND, root: LPCWSTR, flags: DWORD) -> i32;
    pub fn SHQueryRecycleBinW(root: LPCWSTR, info: *mut SHQUERYRBINFO) -> i32;
    pub fn CommandLineToArgvW(cmdline: LPCWSTR, argc: *mut i32) -> *mut LPWSTR;
    pub fn FindExecutableW(file: LPCWSTR, dir: LPCWSTR, result: LPWSTR) -> isize;
    pub fn Shell_NotifyIconW(msg: DWORD, data: *const NOTIFYICONDATAW) -> BOOL;
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(name: LPCWSTR) -> HINSTANCE;
    pub fn GetModuleFileNameW(module: HINSTANCE, path: LPWSTR, size: DWORD) -> DWORD;
    pub fn GetCurrentProcessId() -> DWORD;
    pub fn GetCurrentThreadId() -> DWORD;
    pub fn GetCurrentProcess() -> HANDLE;
    pub fn OpenProcess(access: DWORD, inherit: BOOL, pid: DWORD) -> HANDLE;
    pub fn CloseHandle(handle: HANDLE) -> BOOL;
    pub fn CreateToolhelp32Snapshot(flags: DWORD, pid: DWORD) -> HANDLE;
    pub fn Process32FirstW(snap: HANDLE, entry: *mut PROCESSENTRY32W) -> BOOL;
    pub fn Process32NextW(snap: HANDLE, entry: *mut PROCESSENTRY32W) -> BOOL;

    pub fn WaitForSingleObject(handle: HANDLE, ms: DWORD) -> DWORD;
    pub fn QueryFullProcessImageNameW(process: HANDLE, flags: DWORD, path: LPWSTR, size: *mut DWORD) -> BOOL;
    pub fn CreateMutexW(attrs: *const c_void, owner: BOOL, name: LPCWSTR) -> HANDLE;
    pub fn GetLastError() -> DWORD;
    pub fn SetLastError(code: DWORD);
    pub fn GetLocalTime(st: *mut SYSTEMTIME);
    pub fn GetTickCount64() -> u64;
    pub fn GlobalMemoryStatusEx(buf: *mut MEMORYSTATUSEX) -> BOOL;
    pub fn GetSystemPowerStatus(status: *mut SYSTEM_POWER_STATUS) -> BOOL;
    pub fn GetSystemTimeAsFileTime(ft: *mut FILETIME);
    pub fn FileTimeToSystemTime(ft: *const FILETIME, st: *mut SYSTEMTIME) -> BOOL;
    pub fn SystemTimeToFileTime(st: *const SYSTEMTIME, ft: *mut FILETIME) -> BOOL;
    pub fn FileTimeToLocalFileTime(ft: *const FILETIME, local: *mut FILETIME) -> BOOL;
    pub fn SystemTimeToTzSpecificLocalTime(tz: *const c_void, utc: *const SYSTEMTIME, local: *mut SYSTEMTIME) -> BOOL;
    pub fn FindFirstFileW(pattern: LPCWSTR, data: *mut WIN32_FIND_DATAW) -> HANDLE;
    pub fn FindNextFileW(find: HANDLE, data: *mut WIN32_FIND_DATAW) -> BOOL;
    pub fn FindClose(find: HANDLE) -> BOOL;
    pub fn GetFileAttributesW(path: LPCWSTR) -> DWORD;
    pub fn CreateDirectoryW(path: LPCWSTR, attrs: *const c_void) -> BOOL;
    pub fn GetEnvironmentVariableW(name: LPCWSTR, value: LPWSTR, size: DWORD) -> DWORD;
    pub fn ExpandEnvironmentStringsW(src: LPCWSTR, dst: LPWSTR, size: DWORD) -> DWORD;
    pub fn GetModuleHandleExW(flags: DWORD, name: LPCWSTR, module: *mut HINSTANCE) -> BOOL;
    pub fn FreeLibrary(module: HINSTANCE) -> BOOL;
    pub fn LoadLibraryExW(path: LPCWSTR, file: HANDLE, flags: DWORD) -> HINSTANCE;
    pub fn GetProcAddress(module: HINSTANCE, name: *const u8) -> *const c_void;
    pub fn SetEnvironmentVariableW(name: LPCWSTR, value: LPCWSTR) -> BOOL;
    pub fn GetUserDefaultLocaleName(name: LPWSTR, size: i32) -> i32;
    pub fn GetUserDefaultUILanguage() -> u16;
    pub fn lstrlenW(text: LPCWSTR) -> i32;
    pub fn Sleep(ms: DWORD);
    pub fn CreateEventW(attrs: *const c_void, manual: BOOL, initial: BOOL, name: LPCWSTR) -> HANDLE;
    pub fn SetEvent(event: HANDLE) -> BOOL;
    pub fn ResetEvent(event: HANDLE) -> BOOL;
    pub fn CreateThread(attrs: *const c_void, stack: usize, start: unsafe extern "system" fn(LPVOID) -> DWORD, param: LPVOID, flags: DWORD, tid: *mut DWORD) -> HANDLE;
    pub fn CreateProcessW(
        app: LPCWSTR,
        cmdline: LPWSTR,
        proc_attrs: *const c_void,
        thread_attrs: *const c_void,
        inherit: BOOL,
        flags: DWORD,
        env: LPVOID,
        dir: LPCWSTR,
        startup: *mut STARTUPINFOW,
        info: *mut PROCESS_INFORMATION,
    ) -> BOOL;
    pub fn GetExitCodeProcess(process: HANDLE, code: *mut DWORD) -> BOOL;
    pub fn QueryPerformanceCounter(counter: *mut i64) -> BOOL;
    pub fn QueryPerformanceFrequency(freq: *mut i64) -> BOOL;
    pub fn GetTickCount() -> DWORD;
    pub fn GlobalAlloc(flags: UINT, bytes: usize) -> LPVOID;
    pub fn GlobalFree(mem: LPVOID) -> LPVOID;
    pub fn GlobalLock(mem: LPVOID) -> LPVOID;
    pub fn GlobalUnlock(mem: LPVOID) -> BOOL;
    pub fn SetThreadPriority(thread: HANDLE, prio: i32) -> BOOL;
    pub fn GetLogicalDrives() -> DWORD;
    pub fn GetDiskFreeSpaceExW(dir: LPCWSTR, free_to_caller: *mut u64, total: *mut u64, free_total: *mut u64) -> BOOL;
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct STARTUPINFOW {
    pub cb: DWORD,
    pub lpReserved: LPWSTR,
    pub lpDesktop: LPWSTR,
    pub lpTitle: LPWSTR,
    pub dwX: DWORD,
    pub dwY: DWORD,
    pub dwXSize: DWORD,
    pub dwYSize: DWORD,
    pub dwXCountChars: DWORD,
    pub dwYCountChars: DWORD,
    pub dwFillAttribute: DWORD,
    pub dwFlags: DWORD,
    pub wShowWindow: WORD,
    pub cbReserved2: WORD,
    pub lpReserved2: *mut u8,
    pub hStdInput: HANDLE,
    pub hStdOutput: HANDLE,
    pub hStdError: HANDLE,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PROCESS_INFORMATION {
    pub hProcess: HANDLE,
    pub hThread: HANDLE,
    pub dwProcessId: DWORD,
    pub dwThreadId: DWORD,
}

#[link(name = "ole32")]
extern "system" {
    pub fn CoInitializeEx(reserved: *mut c_void, coinit: DWORD) -> i32;
    pub fn CoUninitialize();
    pub fn CoCreateInstance(clsid: *const GUID, outer: *mut c_void, ctx: DWORD, iid: *const GUID, out: *mut *mut c_void) -> i32;
    pub fn CoTaskMemFree(ptr: *mut c_void);
    pub fn CoTaskMemAlloc(bytes: usize) -> *mut c_void;
}

#[link(name = "advapi32")]
extern "system" {
    pub fn RegGetValueW(key: HKEY, subkey: LPCWSTR, value: LPCWSTR, flags: DWORD, kind: *mut DWORD, data: *mut c_void, size: *mut DWORD) -> i32;
    pub fn RegSetKeyValueW(key: HKEY, subkey: LPCWSTR, value: LPCWSTR, kind: DWORD, data: *const c_void, size: DWORD) -> i32;
    pub fn RegDeleteKeyValueW(key: HKEY, subkey: LPCWSTR, value: LPCWSTR) -> i32;
    pub fn RegDeleteTreeW(key: HKEY, subkey: LPCWSTR) -> i32;
    pub fn RegOpenKeyExW(key: HKEY, subkey: LPCWSTR, options: DWORD, sam: DWORD, out: *mut HKEY) -> i32;
    pub fn RegCloseKey(key: HKEY) -> i32;
    pub fn RegCreateKeyExW(
        key: HKEY,
        subkey: LPCWSTR,
        reserved: DWORD,
        class: LPWSTR,
        options: DWORD,
        sam: DWORD,
        attrs: *const c_void,
        out: *mut HKEY,
        disposition: *mut DWORD,
    ) -> i32;
    pub fn OpenProcessToken(process: HANDLE, access: DWORD, token: *mut HANDLE) -> BOOL;
    pub fn LookupPrivilegeValueW(system: LPCWSTR, name: LPCWSTR, luid: *mut LUID) -> BOOL;
    pub fn AdjustTokenPrivileges(token: HANDLE, disable_all: BOOL, new_state: *const TOKEN_PRIVILEGES, len: DWORD, prev: *mut c_void, ret_len: *mut DWORD) -> BOOL;
}

#[link(name = "ntdll")]
extern "system" {
    pub fn RtlGetVersion(info: *mut OSVERSIONINFOW) -> i32;
}

#[link(name = "psapi")]
extern "system" {
    pub fn GetModuleFileNameExW(process: HANDLE, module: HINSTANCE, path: LPWSTR, size: DWORD) -> DWORD;
}

#[repr(C)]
pub struct OPENFILENAMEW {
    pub lStructSize: DWORD,
    pub hwndOwner: HWND,
    pub hInstance: HINSTANCE,
    pub lpstrFilter: LPCWSTR,
    pub lpstrCustomFilter: LPWSTR,
    pub nMaxCustFilter: DWORD,
    pub nFilterIndex: DWORD,
    pub lpstrFile: LPWSTR,
    pub nMaxFile: DWORD,
    pub lpstrFileTitle: LPWSTR,
    pub nMaxFileTitle: DWORD,
    pub lpstrInitialDir: LPCWSTR,
    pub lpstrTitle: LPCWSTR,
    pub Flags: DWORD,
    pub nFileOffset: u16,
    pub nFileExtension: u16,
    pub lpstrDefExt: LPCWSTR,
    pub lCustData: isize,
    pub lpfnHook: *const c_void,
    pub lpTemplateName: LPCWSTR,
    pub pvReserved: *mut c_void,
    pub dwReserved: DWORD,
    pub FlagsEx: DWORD,
}

impl Default for OPENFILENAMEW {
    fn default() -> Self {
        OPENFILENAMEW {
            lStructSize: 0,
            hwndOwner: 0,
            hInstance: 0,
            lpstrFilter: std::ptr::null(),
            lpstrCustomFilter: std::ptr::null_mut(),
            nMaxCustFilter: 0,
            nFilterIndex: 0,
            lpstrFile: std::ptr::null_mut(),
            nMaxFile: 0,
            lpstrFileTitle: std::ptr::null_mut(),
            nMaxFileTitle: 0,
            lpstrInitialDir: std::ptr::null(),
            lpstrTitle: std::ptr::null(),
            Flags: 0,
            nFileOffset: 0,
            nFileExtension: 0,
            lpstrDefExt: std::ptr::null(),
            lCustData: 0,
            lpfnHook: std::ptr::null(),
            lpTemplateName: std::ptr::null(),
            pvReserved: std::ptr::null_mut(),
            dwReserved: 0,
            FlagsEx: 0,
        }
    }
}

#[link(name = "comdlg32")]
extern "system" {
    pub fn GetOpenFileNameW(ofn: *mut OPENFILENAMEW) -> BOOL;
    pub fn GetSaveFileNameW(ofn: *mut OPENFILENAMEW) -> BOOL;
    pub fn CommDlgExtendedError() -> DWORD;
}
