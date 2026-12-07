//! App icon loading through the shell (works for .exe and .lnk files).

use std::ffi::c_void;

use tiny_skia::{IntSize, Pixmap};

use crate::util::wide;
use crate::win::*;

/// Resolve a Windows shortcut to the path it points at.
pub fn resolve_lnk(path: &str) -> Option<String> {
    unsafe {
        let link = ShellLink::create()?;
        let wpath = wide(path);
        link.resolve_target(wpath.as_ptr())
    }
}

fn hbitmap_to_pixmap(hbmp: HBITMAP) -> Option<Pixmap> {
    unsafe {
        let mut bmp = BITMAP {
            bmType: 0,
            bmWidth: 0,
            bmHeight: 0,
            bmWidthBytes: 0,
            bmPlanes: 0,
            bmBitsPixel: 0,
            bmBits: std::ptr::null_mut(),
        };
        let got = GetObjectW(
            hbmp,
            std::mem::size_of::<BITMAP>() as i32,
            &mut bmp as *mut _ as *mut c_void,
        );
        if got == 0 || bmp.bmWidth <= 0 || bmp.bmHeight <= 0 {
            let _ = DeleteObject(hbmp);
            return None;
        }
        let w = bmp.bmWidth as u32;
        let h = bmp.bmHeight as u32;
        if w == 0 || h == 0 || w > 1024 || h > 1024 {
            let _ = DeleteObject(hbmp);
            return None;
        }

        let screen = GetDC(std::ptr::null_mut());
        let mut data = vec![0u8; (w * h * 4) as usize];
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [0],
        };
        let lines = GetDIBits(
            screen,
            hbmp,
            0,
            h,
            data.as_mut_ptr() as *mut c_void,
            &mut bi,
            DIB_RGB_COLORS,
        );
        ReleaseDC(std::ptr::null_mut(), screen);
        let _ = DeleteObject(hbmp);
        if lines == 0 {
            return None;
        }

        // Some shell bitmaps come back opaque; others carry premultiplied alpha.
        let mut any_alpha = false;
        let mut looks_straight = false;
        for px in data.chunks_exact(4) {
            let a = px[3];
            if a != 0 {
                any_alpha = true;
            }
            if px[0] > a || px[1] > a || px[2] > a {
                looks_straight = true;
            }
        }
        if !any_alpha {
            for px in data.chunks_exact_mut(4) {
                px[3] = 255;
            }
        } else if looks_straight {
            for px in data.chunks_exact_mut(4) {
                let a = px[3] as u32;
                px[0] = ((px[0] as u32 * a + 127) / 255) as u8;
                px[1] = ((px[1] as u32 * a + 127) / 255) as u8;
                px[2] = ((px[2] as u32 * a + 127) / 255) as u8;
            }
        }

        let mut rgba = vec![0u8; data.len()];
        for (i, px) in data.chunks_exact(4).enumerate() {
            rgba[i * 4] = px[2];
            rgba[i * 4 + 1] = px[1];
            rgba[i * 4 + 2] = px[0];
            rgba[i * 4 + 3] = px[3];
        }
        Pixmap::from_vec(rgba, IntSize::from_wh(w, h)?)
    }
}

fn shell_image(path: &str, size: u32) -> Option<HBITMAP> {
    unsafe {
        let wpath = wide(path);
        let factory = ShellItemImageFactory::create(wpath.as_ptr())?;
        factory.get_image(SIZE {
            cx: size as i32,
            cy: size as i32,
        })
    }
}

fn extract_icon_file(path: &str, index: i32, size: u32) -> Option<Pixmap> {
    unsafe {
        let wpath = wide(path);
        let mut large: HICON = std::ptr::null_mut();
        let mut small: HICON = std::ptr::null_mut();
        let sz = (size & 0xFFFF) | ((size & 0xFFFF) << 16);
        let hr = SHDefExtractIconW(
            wpath.as_ptr(),
            index,
            0,
            &mut large,
            &mut small,
            sz,
        );
        if hr < 0 || large.is_null() {
            if !small.is_null() {
                let _ = DestroyIcon(small);
            }
            return None;
        }
        let mut info: ICONINFO = std::mem::zeroed();
        if GetIconInfo(large, &mut info) == 0 {
            let _ = DestroyIcon(large);
            if !small.is_null() {
                let _ = DestroyIcon(small);
            }
            return None;
        }
        let pixmap = if !info.hbmColor.is_null() {
            hbitmap_to_pixmap(info.hbmColor)
        } else {
            None
        };
        if !info.hbmMask.is_null() {
            let _ = DeleteObject(info.hbmMask);
        }
        let _ = DestroyIcon(large);
        if !small.is_null() {
            let _ = DestroyIcon(small);
        }
        pixmap
    }
}

/// Shortcuts may carry a custom icon (icon file + index), independent of the
/// target executable.  Extract that first so customised shortcuts do not show
/// the target application's default icon.
fn shortcut_custom_icon(lnk_path: &str, size: u32) -> Option<Pixmap> {
    unsafe {
        let link = ShellLink::create()?;
        let wpath = wide(lnk_path);
        let (icon_path, index) = link.icon_location(wpath.as_ptr())?;
        let mut path = std::path::PathBuf::from(&icon_path);
        if !path.is_absolute() {
            if let Some(parent) = std::path::Path::new(lnk_path).parent() {
                path = parent.join(path);
            }
        }
        if !path.is_file() {
            return None;
        }
        extract_icon_file(&path.to_string_lossy(), index, size)
    }
}

pub fn load_icon(path: &str, size: u32) -> Option<Pixmap> {
    let mut target = path.to_string();
    if path.to_lowercase().ends_with(".lnk") {
        if let Some(icon) = shortcut_custom_icon(path, size) {
            return Some(icon);
        }
        if let Some(resolved) = resolve_lnk(path) {
            target = resolved;
        }
    }

    let hbmp = shell_image(&target, size).or_else(|| shell_image(path, size))?;
    hbitmap_to_pixmap(hbmp)
}
