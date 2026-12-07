//! Minimal, hand-written Win32 bindings.
//!
//! The `windows` crate is convenient but enormous; compiling it on this
//! toolchain takes a long time and strains the linker.  The dock only needs a
//! small, stable slice of user32/gdi32/shell32/ole32/comdlg32, so the imports
//! are declared directly.  This keeps builds fast and the binary small.

#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code, clippy::upper_case_acronyms)]

use std::ffi::c_void;

pub type HWND = *mut c_void;
pub type HINSTANCE = *mut c_void;
pub type HICON = *mut c_void;
pub type HCURSOR = *mut c_void;
pub type HBRUSH = *mut c_void;
pub type HFONT = *mut c_void;
pub type HBITMAP = *mut c_void;
pub type HGDIOBJ = *mut c_void;
pub type HDC = *mut c_void;
pub type HMONITOR = *mut c_void;
pub type HANDLE = *mut c_void;
pub type HKEY = *mut c_void;
pub type PCWSTR = *const u16;
pub type PWSTR = *mut u16;
pub type LRESULT = isize;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type BOOL = i32;
pub type HRESULT = i32;
pub type ATOM = u16;
pub type WNDENUMPROC = unsafe extern "system" fn(HWND, LPARAM) -> BOOL;

pub const S_OK: HRESULT = 0;

// ---------------------------------------------------------------------------
// Small structs
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct SIZE {
    pub cx: i32,
    pub cy: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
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
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct GUID {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl GUID {
    pub const fn new(data1: u32, data2: u16, data3: u16, d4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4: d4,
        }
    }
}

pub const CLSID_ShellLink: GUID = GUID::new(
    0x0002_1401,
    0x0000,
    0x0000,
    [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);
pub const IID_IShellLinkW: GUID = GUID::new(
    0x0002_14F9,
    0x0000,
    0x0000,
    [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);
pub const IID_IPersistFile: GUID = GUID::new(
    0x0000_010B,
    0x0000,
    0x0000,
    [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);
pub const IID_IShellItemImageFactory: GUID = GUID::new(
    0xBCC1_8B79,
    0xBA16,
    0x442F,
    [0x80, 0xC4, 0x8A, 0x59, 0xC3, 0x0C, 0x46, 0x3B],
);

#[repr(C)]
pub struct BLENDFUNCTION {
    pub BlendOp: u8,
    pub BlendFlags: u8,
    pub SourceConstantAlpha: u8,
    pub AlphaFormat: u8,
}

#[repr(C)]
pub struct BITMAPINFOHEADER {
    pub biSize: u32,
    pub biWidth: i32,
    pub biHeight: i32,
    pub biPlanes: u16,
    pub biBitCount: u16,
    pub biCompression: u32,
    pub biSizeImage: u32,
    pub biXPelsPerMeter: i32,
    pub biYPelsPerMeter: i32,
    pub biClrUsed: u32,
    pub biClrImportant: u32,
}

#[repr(C)]
pub struct BITMAPINFO {
    pub bmiHeader: BITMAPINFOHEADER,
    pub bmiColors: [u32; 1],
}

#[repr(C)]
pub struct BITMAP {
    pub bmType: i32,
    pub bmWidth: i32,
    pub bmHeight: i32,
    pub bmWidthBytes: i32,
    pub bmPlanes: u16,
    pub bmBitsPixel: u16,
    pub bmBits: *mut c_void,
}

#[repr(C)]
pub struct TRACKMOUSEEVENT {
    pub cbSize: u32,
    pub dwFlags: u32,
    pub hwndTrack: HWND,
    pub dwHoverTime: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: u32,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: u32,
    pub pt: POINT,
    pub lPrivate: u32,
}

#[repr(C)]
pub struct WNDCLASSW {
    pub style: u32,
    pub lpfnWndProc: Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: PCWSTR,
    pub lpszClassName: PCWSTR,
}

#[repr(C)]
pub struct CREATESTRUCTW {
    pub lpCreateParams: *mut c_void,
    pub hInstance: HINSTANCE,
    pub hMenu: *mut c_void,
    pub hwndParent: HWND,
    pub cy: i32,
    pub cx: i32,
    pub y: i32,
    pub x: i32,
    pub style: i32,
    pub lpszName: PCWSTR,
    pub lpszClass: PCWSTR,
    pub dwExStyle: u32,
}

#[repr(C)]
pub struct OPENFILENAMEW {
    pub lStructSize: u32,
    pub hwndOwner: HWND,
    pub hInstance: HINSTANCE,
    pub lpstrFilter: PCWSTR,
    pub lpstrCustomFilter: PWSTR,
    pub nMaxCustFilter: u32,
    pub nFilterIndex: u32,
    pub lpstrFile: PWSTR,
    pub nMaxFile: u32,
    pub lpstrFileTitle: PWSTR,
    pub nMaxFileTitle: u32,
    pub lpstrInitialDir: PCWSTR,
    pub lpstrTitle: PCWSTR,
    pub Flags: u32,
    pub nFileOffset: u16,
    pub nFileExtension: u16,
    pub lpstrDefExt: PCWSTR,
    pub lCustData: LPARAM,
    pub lpfnHook: *mut c_void,
    pub lpTemplateName: PCWSTR,
    pub pvReserved: *mut c_void,
    pub dwReserved: u32,
    pub FlagsEx: u32,
}

#[repr(C)]
pub struct PROCESSENTRY32W {
    pub dwSize: u32,
    pub cntUsage: u32,
    pub th32ProcessID: u32,
    pub th32DefaultHeapID: usize,
    pub th32ModuleID: u32,
    pub cntThreads: u32,
    pub th32ParentProcessID: u32,
    pub pcPriClassBase: i32,
    pub dwFlags: u32,
    pub szExeFile: [u16; 260],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct MONITORINFO {
    pub cbSize: u32,
    pub rcMonitor: RECT,
    pub rcWork: RECT,
    pub dwFlags: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct FILETIME {
    pub dwLowDateTime: u32,
    pub dwHighDateTime: u32,
}

impl FILETIME {
    pub fn ticks(&self) -> u64 {
        ((self.dwHighDateTime as u64) << 32) | self.dwLowDateTime as u64
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PROCESS_MEMORY_COUNTERS_EX {
    pub cb: u32,
    pub PageFaultCount: u32,
    pub PeakWorkingSetSize: usize,
    pub WorkingSetSize: usize,
    pub QuotaPeakPagedPoolUsage: usize,
    pub QuotaPagedPoolUsage: usize,
    pub QuotaPeakNonPagedPoolUsage: usize,
    pub QuotaNonPagedPoolUsage: usize,
    pub PagefileUsage: usize,
    pub PeakPagefileUsage: usize,
    pub PrivateUsage: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct MEMORYSTATUSEX {
    pub dwLength: u32,
    pub dwMemoryLoad: u32,
    pub ullTotalPhys: u64,
    pub ullAvailPhys: u64,
    pub ullTotalPageFile: u64,
    pub ullAvailPageFile: u64,
    pub ullTotalVirtual: u64,
    pub ullAvailVirtual: u64,
    pub ullAvailExtendedVirtual: u64,
}

#[repr(C)]
pub struct ICONINFO {
    pub fIcon: BOOL,
    pub xHotspot: u32,
    pub yHotspot: u32,
    pub hbmMask: HBITMAP,
    pub hbmColor: HBITMAP,
}

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

pub const WS_EX_LAYERED: u32 = 0x0008_0000;
pub const WS_EX_TOPMOST: u32 = 0x0000_0008;
pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
pub const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
pub const WS_POPUP: u32 = 0x8000_0000;

pub const SW_HIDE: i32 = 0;
pub const SW_SHOWNA: i32 = 8;
pub const SW_SHOWNOACTIVATE: i32 = 4;

pub const SWP_NOSIZE: u32 = 0x0001;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOZORDER: u32 = 0x0004;
pub const SWP_NOACTIVATE: u32 = 0x0010;
pub const SWP_SHOWWINDOW: u32 = 0x0040;
pub const HWND_TOPMOST: HWND = -1isize as HWND;
pub const HWND_NOTOPMOST: HWND = -2isize as HWND;

pub const WM_NCCREATE: u32 = 0x0081;
pub const WM_NCDESTROY: u32 = 0x0082;
pub const WM_NCHITTEST: u32 = 0x0084;
pub const WM_CREATE: u32 = 0x0001;
pub const WM_DESTROY: u32 = 0x0002;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_PAINT: u32 = 0x000F;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WM_SETCURSOR: u32 = 0x0020;
pub const WM_MOUSEACTIVATE: u32 = 0x0021;
pub const WM_ACTIVATE: u32 = 0x0006;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_KILLFOCUS: u32 = 0x0008;
pub const WM_TIMER: u32 = 0x0113;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_MOUSELEAVE: u32 = 0x02A3;
pub const WM_CAPTURECHANGED: u32 = 0x0215;
pub const WM_DISPLAYCHANGE: u32 = 0x007E;
pub const WM_DPICHANGED: u32 = 0x02E0;
pub const WM_SETTINGCHANGE: u32 = 0x001A;
pub const WM_APP: u32 = 0x8000;

pub const GWL_EXSTYLE: i32 = -20;
pub const SW_RESTORE: i32 = 9;
pub const QUNS_RUNNING_D3D_FULL_SCREEN: i32 = 3;
pub const QUNS_PRESENTATION_MODE: i32 = 4;

pub const GWLP_USERDATA: i32 = -21;
pub const MA_NOACTIVATE: isize = 3;
pub const ULW_ALPHA: u32 = 0x0000_0002;
pub const AC_SRC_OVER: u8 = 0x00;
pub const AC_SRC_ALPHA: u8 = 0x01;

pub const TME_LEAVE: u32 = 0x0000_0002;
pub const WDA_NONE: u32 = 0x0000_0000;
pub const WDA_EXCLUDEFROMCAPTURE: u32 = 0x0000_0011;

pub const DIB_RGB_COLORS: u32 = 0;
pub const BI_RGB: u32 = 0;
pub const SRCCOPY: u32 = 0x00CC_0020;
pub const CAPTUREBLT: u32 = 0x4000_0000;

pub const TRANSPARENT: i32 = 1;
pub const DT_CENTER: u32 = 0x0000_0001;
pub const DT_VCENTER: u32 = 0x0000_0004;
pub const DT_SINGLELINE: u32 = 0x0000_0020;
pub const DT_NOPREFIX: u32 = 0x0000_0800;
pub const DEFAULT_CHARSET: u32 = 1;
pub const OUT_DEFAULT_PRECIS: u32 = 0;
pub const CLIP_DEFAULT_PRECIS: u32 = 0;
pub const ANTIALIASED_QUALITY: u32 = 4;
pub const DEFAULT_PITCH: u32 = 0;

pub const MONITOR_DEFAULTTONEAREST: u32 = 2;
pub const MONITOR_DEFAULTTOPRIMARY: u32 = 1;

pub const SM_XVIRTUALSCREEN: i32 = 76;
pub const SM_YVIRTUALSCREEN: i32 = 77;
pub const SM_CXVIRTUALSCREEN: i32 = 78;
pub const SM_CYVIRTUALSCREEN: i32 = 79;
pub const SM_CXSCREEN: i32 = 0;
pub const SM_CYSCREEN: i32 = 1;

pub const IDC_ARROW: PCWSTR = 32512usize as PCWSTR;
pub const IDC_HAND: PCWSTR = 32649usize as PCWSTR;

pub const OFN_READONLY: u32 = 0x0000_0001;
pub const OFN_HIDEREADONLY: u32 = 0x0000_0004;
pub const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
pub const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
pub const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
pub const OFN_EXPLORER: u32 = 0x0008_0000;

pub const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
pub const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;

pub const KEY_QUERY_VALUE: u32 = 0x0001;
pub const KEY_SET_VALUE: u32 = 0x0002;
pub const REG_SZ: u32 = 1;

pub const PROCESS_QUERY_INFORMATION: u32 = 0x0400;
pub const PROCESS_VM_READ: u32 = 0x0010;
pub const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

pub const STGM_READ: u32 = 0;

pub const SIIGBF_RESIZETOFIT: i32 = 0;
pub const SIIGBF_BIGGERSIZEOK: i32 = 1;
pub const SIIGBF_ICONONLY: i32 = 4;

pub const CLSCTX_INPROC_SERVER: u32 = 1;
pub const COINIT_APARTMENTTHREADED: u32 = 2;

pub const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: *mut c_void = -4isize as *mut c_void;

pub fn make_int_resource(id: u32) -> PCWSTR {
    id as usize as PCWSTR
}

// ---------------------------------------------------------------------------
// user32
// ---------------------------------------------------------------------------

#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassW(lpwndclass: *const WNDCLASSW) -> ATOM;
    pub fn CreateWindowExW(
        dwexstyle: u32,
        lpclassname: PCWSTR,
        lpwindowname: PCWSTR,
        dwstyle: u32,
        x: i32,
        y: i32,
        nwidth: i32,
        nheight: i32,
        hwndparent: HWND,
        hmenu: *mut c_void,
        hinstance: HINSTANCE,
        lpparam: *mut c_void,
    ) -> HWND;
    pub fn DefWindowProcW(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT;
    pub fn DestroyWindow(hwnd: HWND) -> BOOL;
    pub fn ShowWindow(hwnd: HWND, ncmdshow: i32) -> BOOL;
    pub fn SetWindowPos(
        hwnd: HWND,
        hwndinsertafter: HWND,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        uflags: u32,
    ) -> BOOL;
    pub fn GetWindowRect(hwnd: HWND, lprect: *mut RECT) -> BOOL;
    pub fn UpdateLayeredWindow(
        hwnd: HWND,
        hdcdst: HDC,
        pptdst: *const POINT,
        psize: *const SIZE,
        hdcsrc: HDC,
        pptsrc: *const POINT,
        crkey: u32,
        pblend: *const BLENDFUNCTION,
        dwflags: u32,
    ) -> BOOL;
    pub fn GetMessageW(lpmsg: *mut MSG, hwnd: HWND, wmsgfiltermin: u32, wmsgfiltermax: u32) -> BOOL;
    pub fn TranslateMessage(lpmsg: *const MSG) -> BOOL;
    pub fn DispatchMessageW(lpmsg: *const MSG) -> LRESULT;
    pub fn PostQuitMessage(nexitcode: i32);
    pub fn PostMessageW(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> BOOL;
    pub fn SetTimer(hwnd: HWND, nidevent: usize, uelapse: u32, lptimerfunc: *mut c_void) -> usize;
    pub fn KillTimer(hwnd: HWND, uidevent: usize) -> BOOL;
    pub fn SetWindowLongPtrW(hwnd: HWND, nindex: i32, dwnewlong: isize) -> isize;
    pub fn GetWindowLongPtrW(hwnd: HWND, nindex: i32) -> isize;
    pub fn GetDC(hwnd: HWND) -> HDC;
    pub fn ReleaseDC(hwnd: HWND, hdc: HDC) -> i32;
    pub fn GetCursorPos(lppoint: *mut POINT) -> BOOL;
    pub fn SetCursor(hcursor: HCURSOR) -> HCURSOR;
    pub fn ScreenToClient(hwnd: HWND, lppoint: *mut POINT) -> BOOL;
    pub fn SetCapture(hwnd: HWND) -> HWND;
    pub fn ReleaseCapture() -> BOOL;
    pub fn TrackMouseEvent(lpeventtrack: *mut TRACKMOUSEEVENT) -> BOOL;
    pub fn SetForegroundWindow(hwnd: HWND) -> BOOL;
    pub fn GetForegroundWindow() -> HWND;
    pub fn SetWindowDisplayAffinity(hwnd: HWND, dwaffinity: u32) -> BOOL;
    pub fn LoadCursorW(hinstance: HINSTANCE, lpcursorname: PCWSTR) -> HCURSOR;
    pub fn LoadIconW(hinstance: HINSTANCE, lpiconname: PCWSTR) -> HICON;
    pub fn GetIconInfo(hicon: HICON, piconinfo: *mut ICONINFO) -> BOOL;
    pub fn DestroyIcon(hicon: HICON) -> BOOL;
    pub fn GetSystemMetrics(nindex: i32) -> i32;
    pub fn SetProcessDpiAwarenessContext(value: *mut c_void) -> BOOL;
    pub fn GetDpiForWindow(hwnd: HWND) -> u32;
    pub fn MonitorFromPoint(pt: POINT, dwflags: u32) -> HMONITOR;
    pub fn MonitorFromWindow(hwnd: HWND, dwflags: u32) -> HMONITOR;
    pub fn GetMonitorInfoW(hmonitor: HMONITOR, lpmi: *mut MONITORINFO) -> BOOL;
    pub fn FindWindowW(lpclassname: PCWSTR, lpwindowname: PCWSTR) -> HWND;
    pub fn IsWindowVisible(hwnd: HWND) -> BOOL;
    pub fn EnumWindows(lpenumfunc: WNDENUMPROC, lparam: LPARAM) -> BOOL;
    pub fn GetWindowThreadProcessId(hwnd: HWND, lpdwprocessid: *mut u32) -> u32;
    pub fn GetWindowTextLengthW(hwnd: HWND) -> i32;
    pub fn GetWindowTextW(hwnd: HWND, lpstring: *mut u16, nmaxcount: i32) -> i32;
    pub fn GetClassNameW(hwnd: HWND, lpclassname: *mut u16, nmaxcount: i32) -> i32;
    pub fn IsIconic(hwnd: HWND) -> BOOL;
    pub fn SHQueryUserNotificationState(pquns: *mut i32) -> HRESULT;
}

// ---------------------------------------------------------------------------
// gdi32
// ---------------------------------------------------------------------------

#[link(name = "gdi32")]
extern "system" {
    pub fn CreateCompatibleDC(hdc: HDC) -> HDC;
    pub fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP;
    pub fn CreateDIBSection(
        hdc: HDC,
        pbmi: *const BITMAPINFO,
        usage: u32,
        ppvbits: *mut *mut c_void,
        hsection: HANDLE,
        offset: u32,
    ) -> HBITMAP;
    pub fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    pub fn DeleteObject(ho: HGDIOBJ) -> BOOL;
    pub fn DeleteDC(hdc: HDC) -> BOOL;
    pub fn BitBlt(
        hdc: HDC,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        hdcsrc: HDC,
        x1: i32,
        y1: i32,
        rop: u32,
    ) -> BOOL;
    pub fn GetDIBits(
        hdc: HDC,
        hbm: HBITMAP,
        start: u32,
        clines: u32,
        lpvbits: *mut c_void,
        lpbmi: *mut BITMAPINFO,
        usage: u32,
    ) -> i32;
    pub fn GetObjectW(h: HGDIOBJ, c: i32, pv: *mut c_void) -> i32;
    pub fn CreateFontW(
        cheight: i32,
        cwidth: i32,
        cescapement: i32,
        corientation: i32,
        cweight: i32,
        bitalic: u32,
        bunderline: u32,
        bstrikeout: u32,
        icharset: u32,
        ioutprecision: u32,
        iclipprecision: u32,
        iquality: u32,
        ipitchandfamily: u32,
        pszfacename: PCWSTR,
    ) -> HFONT;
    pub fn DrawTextW(hdc: HDC, lpchtext: *mut u16, cchtext: i32, lprc: *mut RECT, format: u32) -> i32;
    pub fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    pub fn SetTextColor(hdc: HDC, color: u32) -> u32;
    pub fn FillRect(hdc: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    pub fn CreateSolidBrush(color: u32) -> HBRUSH;
    pub fn GetTextExtentPoint32W(hdc: HDC, lpstring: *const u16, c: i32, psizl: *mut SIZE) -> BOOL;
}

// ---------------------------------------------------------------------------
// shell32 / ole32 / comdlg32 / kernel32 / advapi32
// ---------------------------------------------------------------------------

#[link(name = "shell32")]
extern "system" {
    pub fn ShellExecuteW(
        hwnd: HWND,
        lpoperation: PCWSTR,
        lpfile: PCWSTR,
        lpparameters: PCWSTR,
        lpdirectory: PCWSTR,
        nshowcmd: i32,
    ) -> HINSTANCE;
    pub fn SHDefExtractIconW(
        pszIconFile: PCWSTR,
        iIndex: i32,
        uFlags: u32,
        phiconLarge: *mut HICON,
        phiconSmall: *mut HICON,
        nIconSize: u32,
    ) -> HRESULT;
    pub fn SHCreateItemFromParsingName(
        pszpath: PCWSTR,
        pbc: *mut c_void,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> HRESULT;
}

#[link(name = "ole32")]
extern "system" {
    pub fn CoInitializeEx(pvreserved: *mut c_void, dwcoinit: u32) -> HRESULT;
    pub fn CoUninitialize();
    pub fn CoCreateInstance(
        rclsid: *const GUID,
        punkouter: *mut c_void,
        dwclscontext: u32,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> HRESULT;
}

#[link(name = "comdlg32")]
extern "system" {
    pub fn GetOpenFileNameW(param0: *mut OPENFILENAMEW) -> BOOL;
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(lpmodulename: PCWSTR) -> HINSTANCE;
    pub fn CreateToolhelp32Snapshot(dwflags: u32, th32processid: u32) -> HANDLE;
    pub fn Process32FirstW(hsnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
    pub fn Process32NextW(hsnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
    pub fn CloseHandle(hobject: HANDLE) -> BOOL;
    pub fn GetLastError() -> u32;
    pub fn GetCurrentProcessId() -> u32;
    pub fn GetCurrentProcess() -> HANDLE;
    pub fn GetProcessTimes(
        hprocess: HANDLE,
        lpcreationtime: *mut FILETIME,
        lpexittime: *mut FILETIME,
        lpkerneltime: *mut FILETIME,
        lpusertime: *mut FILETIME,
    ) -> BOOL;
    pub fn K32GetProcessMemoryInfo(
        process: HANDLE,
        ppsmemcounters: *mut PROCESS_MEMORY_COUNTERS_EX,
        cb: u32,
    ) -> BOOL;
    pub fn OpenProcess(
        dwdesiredaccess: u32,
        binherithandle: BOOL,
        dwprocessid: u32,
    ) -> HANDLE;
    pub fn GetSystemTimes(
        lp_idle_time: *mut FILETIME,
        lp_kernel_time: *mut FILETIME,
        lp_user_time: *mut FILETIME,
    ) -> BOOL;
    pub fn GlobalMemoryStatusEx(lpbuffer: *mut MEMORYSTATUSEX) -> BOOL;
    pub fn SetProcessWorkingSetSize(
        hprocess: HANDLE,
        dwminimumworkingsetsize: usize,
        dwmaximumworkingsetsize: usize,
    ) -> BOOL;
    pub fn GetProcessHeap() -> HANDLE;
    pub fn HeapCompact(hheap: HANDLE, dwflags: u32) -> usize;
}

#[link(name = "advapi32")]
extern "system" {
    pub fn RegOpenKeyExW(
        hkey: HKEY,
        lpsubkey: PCWSTR,
        uloptions: u32,
        samdesired: u32,
        phkresult: *mut HKEY,
    ) -> i32;
    pub fn RegQueryValueExW(
        hkey: HKEY,
        lpvaluename: PCWSTR,
        lpreserved: *mut u32,
        lptype: *mut u32,
        lpdata: *mut u8,
        lpcbdata: *mut u32,
    ) -> i32;
    pub fn RegSetValueExW(
        hkey: HKEY,
        lpvaluename: PCWSTR,
        reserved: u32,
        dwtype: u32,
        lpdata: *const u8,
        cbdata: u32,
    ) -> i32;
    pub fn RegDeleteValueW(hkey: HKEY, lpvaluename: PCWSTR) -> i32;
    pub fn RegCloseKey(hkey: HKEY) -> i32;
}

pub const HKEY_CURRENT_USER: HKEY = 0x8000_0001usize as HKEY;

// ---------------------------------------------------------------------------
// COM vtables (only the methods the dock needs)
// ---------------------------------------------------------------------------

#[repr(C)]
pub struct IUnknownVtbl {
    pub QueryInterface:
        unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    pub AddRef: unsafe extern "system" fn(*mut c_void) -> u32,
    pub Release: unsafe extern "system" fn(*mut c_void) -> u32,
}

#[repr(C)]
pub struct IShellItemImageFactoryVtbl {
    pub base: IUnknownVtbl,
    pub GetImage: unsafe extern "system" fn(*mut c_void, SIZE, i32, *mut HBITMAP) -> HRESULT,
}

pub struct ShellItemImageFactory {
    pub ptr: *mut c_void,
}

impl ShellItemImageFactory {
    pub unsafe fn create(path: PCWSTR) -> Option<Self> {
        let mut ptr: *mut c_void = std::ptr::null_mut();
        let hr = SHCreateItemFromParsingName(
            path,
            std::ptr::null_mut(),
            &IID_IShellItemImageFactory,
            &mut ptr,
        );
        if hr >= 0 && !ptr.is_null() {
            Some(Self { ptr })
        } else {
            None
        }
    }

    pub unsafe fn get_image(&self, size: SIZE) -> Option<HBITMAP> {
        let vtbl = *(self.ptr as *const *const IShellItemImageFactoryVtbl);
        let mut hbmp: HBITMAP = std::ptr::null_mut();
        let hr = ((*vtbl).GetImage)(
            self.ptr,
            size,
            SIIGBF_RESIZETOFIT | SIIGBF_BIGGERSIZEOK | SIIGBF_ICONONLY,
            &mut hbmp,
        );
        if hr >= 0 && !hbmp.is_null() {
            Some(hbmp)
        } else {
            None
        }
    }
}

impl Drop for ShellItemImageFactory {
    fn drop(&mut self) {
        unsafe {
            let vtbl = *(self.ptr as *const *const IUnknownVtbl);
            ((*vtbl).Release)(self.ptr);
        }
    }
}

#[repr(C)]
pub struct IShellLinkWVtbl {
    pub base: IUnknownVtbl,
    pub GetPath: unsafe extern "system" fn(*mut c_void, *mut u16, i32, *mut c_void, u32) -> HRESULT,
    pub GetIDList: *const c_void,
    pub SetIDList: *const c_void,
    pub GetDescription: *const c_void,
    pub SetDescription: *const c_void,
    pub GetWorkingDirectory: *const c_void,
    pub SetWorkingDirectory: *const c_void,
    pub GetArguments: *const c_void,
    pub SetArguments: *const c_void,
    pub GetHotkey: *const c_void,
    pub SetHotkey: *const c_void,
    pub GetShowCmd: *const c_void,
    pub SetShowCmd: *const c_void,
    pub GetIconLocation: unsafe extern "system" fn(*mut c_void, *mut u16, i32, *mut i32, *mut u32) -> HRESULT,
    pub SetIconLocation: *const c_void,
    pub SetRelativePath: *const c_void,
    pub Resolve: *const c_void,
    pub SetPath: *const c_void,
}

#[repr(C)]
pub struct IPersistFileVtbl {
    pub base: IUnknownVtbl,
    pub GetClassID: *const c_void,
    pub IsDirty: *const c_void,
    pub Load: unsafe extern "system" fn(*mut c_void, PCWSTR, u32) -> HRESULT,
    pub Save: *const c_void,
    pub SaveCompleted: *const c_void,
    pub GetCurFile: *const c_void,
}

pub struct ShellLink {
    pub ptr: *mut c_void,
}

impl ShellLink {
    pub unsafe fn create() -> Option<Self> {
        let mut ptr: *mut c_void = std::ptr::null_mut();
        let hr = CoCreateInstance(
            &CLSID_ShellLink,
            std::ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_IShellLinkW,
            &mut ptr,
        );
        if hr >= 0 && !ptr.is_null() {
            Some(Self { ptr })
        } else {
            None
        }
    }

    pub unsafe fn resolve_target(&self, lnk_path: PCWSTR) -> Option<String> {
        let vtbl = *(self.ptr as *const *const IShellLinkWVtbl);
        let unk = &(*vtbl).base;
        let mut persist: *mut c_void = std::ptr::null_mut();
        let hr = (unk.QueryInterface)(self.ptr, &IID_IPersistFile, &mut persist);
        if hr < 0 || persist.is_null() {
            return None;
        }
        let pvtbl = *(persist as *const *const IPersistFileVtbl);
        let hr = ((*pvtbl).Load)(persist, lnk_path, STGM_READ);
        if hr < 0 {
            ((*unk).Release)(persist);
            return None;
        }
        let mut buf = [0u16; 1024];
        let hr = ((*vtbl).GetPath)(self.ptr, buf.as_mut_ptr(), 1024, std::ptr::null_mut(), 0);
        ((*unk).Release)(persist);
        if hr < 0 {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let s = String::from_utf16_lossy(&buf[..end]);
        if s.trim().is_empty() {
            None
        } else {
            Some(s)
        }
    }

    pub unsafe fn icon_location(&self, lnk_path: PCWSTR) -> Option<(String, i32)> {
        let vtbl = *(self.ptr as *const *const IShellLinkWVtbl);
        let unk = &(*vtbl).base;
        let mut persist: *mut c_void = std::ptr::null_mut();
        let hr = (unk.QueryInterface)(self.ptr, &IID_IPersistFile, &mut persist);
        if hr < 0 || persist.is_null() {
            return None;
        }
        let pvtbl = *(persist as *const *const IPersistFileVtbl);
        let hr = ((*pvtbl).Load)(persist, lnk_path, STGM_READ);
        if hr < 0 {
            ((*unk).Release)(persist);
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut index = 0i32;
        let mut flags = 0u32;
        let hr = ((*vtbl).GetIconLocation)(
            self.ptr,
            buf.as_mut_ptr(),
            buf.len() as i32,
            &mut index,
            &mut flags,
        );
        ((*unk).Release)(persist);
        if hr < 0 {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let path = String::from_utf16_lossy(&buf[..end]);
        if path.trim().is_empty() {
            None
        } else {
            Some((path, index))
        }
    }
}

impl Drop for ShellLink {
    fn drop(&mut self) {
        unsafe {
            let vtbl = *(self.ptr as *const *const IUnknownVtbl);
            ((*vtbl).Release)(self.ptr);
        }
    }
}
