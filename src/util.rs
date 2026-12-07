//! Small Win32 helpers shared by the rest of the crate.

use std::path::Path;

use crate::win::*;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn pcwstr(buf: &[u16]) -> PCWSTR {
    buf.as_ptr()
}

pub fn from_wide_buf(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub fn file_stem(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}

pub fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}

pub fn parent_dir(path: &str) -> Option<String> {
    Path::new(path)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
}

pub fn shell_open(path: &str, args: Option<&str>, cwd: Option<&str>, hwnd: HWND) -> bool {
    let op = wide("open");
    let file = wide(path);
    let params = args.map(wide).unwrap_or_default();
    let dir = cwd.map(wide).unwrap_or_default();
    let params_ptr = if params.is_empty() {
        std::ptr::null()
    } else {
        pcwstr(&params)
    };
    let dir_ptr = if dir.is_empty() {
        std::ptr::null()
    } else {
        pcwstr(&dir)
    };
    let h = unsafe {
        ShellExecuteW(
            hwnd,
            pcwstr(&op),
            pcwstr(&file),
            params_ptr,
            dir_ptr,
            1,
        )
    };
    h as isize > 32
}

/// Reveal a file in Explorer.
pub fn reveal_in_explorer(path: &str) -> bool {
    let args = format!("/select,\"{}\"", path);
    shell_open("explorer.exe", Some(&args), None, std::ptr::null_mut())
}

pub fn open_folder(path: &str) -> bool {
    shell_open(path, None, None, std::ptr::null_mut())
}

pub fn log(msg: &str) {
    use std::io::Write;
    if let Some(dir) = dirs_appdata().map(|d| d.join("LiquidDock")) {
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("liquid-dock.log"))
        {
            let _ = writeln!(f, "{}", msg);
        }
    }
}

pub fn dirs_appdata() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(std::path::PathBuf::from)
}

pub fn post(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> bool {
    unsafe { PostMessageW(hwnd, msg, w, l) != 0 }
}
