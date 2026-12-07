//! Standalone file picker used by the dock.
//!
//! The shell file dialog loads a lot of shell extensions / preview handlers
//! into whichever process opens it.  Running it in a short-lived helper
//! process keeps the resident dock at its low idle footprint; the helper exits
//! as soon as the user picks a file and the dock only reads the resulting path.

use std::io::Write;

use crate::util::{from_wide_buf, wide};
use crate::win::*;

pub fn run(out_path: &str) -> bool {
    let mut file_buf = vec![0u16; 32768];
    let mut filter: Vec<u16> = Vec::new();
    for part in [
        "应用程序 (*.exe;*.lnk;*.bat;*.cmd)",
        "*.exe;*.lnk;*.bat;*.cmd",
        "所有文件 (*.*)",
        "*.*",
    ] {
        filter.extend(part.encode_utf16());
        filter.push(0);
    }
    filter.push(0);
    let title = wide("选择要添加到 Dock 的应用");

    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = file_buf.as_mut_ptr();
    ofn.nMaxFile = file_buf.len() as u32;
    ofn.lpstrTitle = title.as_ptr();
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_EXPLORER | OFN_NOCHANGEDIR;

    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    let mut file = match std::fs::File::create(out_path) {
        Ok(file) => file,
        Err(_) => return false,
    };
    if ok != 0 {
        let path = from_wide_buf(&file_buf);
        let _ = file.write_all(path.as_bytes());
    }
    true
}

pub const ARG: &str = "--pick-file";

/// Extracts the output path when the process was started in picker mode.
pub fn requested_path(args: &[String]) -> Option<&str> {
    let pos = args.iter().position(|a| a == ARG)?;
    args.get(pos + 1).map(|s| s.as_str())
}
