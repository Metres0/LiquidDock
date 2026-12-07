//! Tiny GDI based text rasterizer.
//!
//! The dock only needs short labels.  A label is rendered once into an 8-bit
//! coverage mask with GDI (antialiased, no ClearType) and then blended into the
//! premultiplied pixmap manually.  The result is cached, so GDI is only touched
//! when a new label appears.

use std::collections::HashMap;

use tiny_skia::Pixmap;

use crate::util::wide;
use crate::win::*;

#[derive(Clone)]
pub struct TextMask {
    pub w: u32,
    pub h: u32,
    pub alpha: Vec<u8>,
}

#[derive(Hash, PartialEq, Eq)]
struct Key {
    text: String,
    px10: u32,
    weight: i32,
}

pub struct TextEngine {
    masks: HashMap<Key, TextMask>,
}

impl Default for TextEngine {
    fn default() -> Self {
        Self {
            masks: HashMap::new(),
        }
    }
}

impl TextEngine {
    pub fn mask(&mut self, text: &str, px: f32, weight: i32) -> Option<&TextMask> {
        if text.is_empty() || px < 1.0 {
            return None;
        }
        let key = Key {
            text: text.to_string(),
            px10: (px * 10.0).round() as u32,
            weight,
        };
        use std::collections::hash_map::Entry;
        match self.masks.entry(key) {
            Entry::Occupied(e) => Some(e.into_mut()),
            Entry::Vacant(e) => {
                let mask = build_mask(text, px, weight)?;
                Some(e.insert(mask))
            }
        }
    }

    pub fn measure(&mut self, text: &str, px: f32, weight: i32) -> (u32, u32) {
        match self.mask(text, px, weight) {
            Some(m) => (m.w, m.h),
            None => (0, 0),
        }
    }
}

fn build_mask(text: &str, px: f32, weight: i32) -> Option<TextMask> {
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        if screen.is_null() {
            return None;
        }
        let mem = CreateCompatibleDC(screen);
        if mem.is_null() {
            ReleaseDC(std::ptr::null_mut(), screen);
            return None;
        }

        let face = wide("Microsoft YaHei UI");
        let font = CreateFontW(
            -((px * 1.02).round() as i32),
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            DEFAULT_PITCH,
            face.as_ptr(),
        );
        if font.is_null() {
            DeleteDC(mem);
            ReleaseDC(std::ptr::null_mut(), screen);
            return None;
        }
        let old_font = SelectObject(mem, font);

        let text_wide = wide(text);
        let mut extent = SIZE::default();
        GetTextExtentPoint32W(
            mem,
            text_wide.as_ptr(),
            (text_wide.len() - 1) as i32,
            &mut extent,
        );
        let w = (extent.cx + 8).max(1) as u32;
        let h = (extent.cy + 8).max(1) as u32;

        let bi = BITMAPINFO {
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
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(
            mem,
            &bi,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );
        if bmp.is_null() {
            SelectObject(mem, old_font);
            DeleteObject(font);
            DeleteDC(mem);
            ReleaseDC(std::ptr::null_mut(), screen);
            return None;
        }
        let old_bmp = SelectObject(mem, bmp);

        let black = CreateSolidBrush(0);
        let full = RECT {
            left: 0,
            top: 0,
            right: w as i32,
            bottom: h as i32,
        };
        FillRect(mem, &full, black);
        DeleteObject(black);

        SetBkMode(mem, TRANSPARENT);
        SetTextColor(mem, 0x00FF_FFFF);
        let mut rect = full;
        let mut mutable = text_wide.clone();
        DrawTextW(
            mem,
            mutable.as_mut_ptr(),
            -1,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        let mut alpha = vec![0u8; (w * h) as usize];
        if !bits.is_null() {
            let src = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
            for i in 0..alpha.len() {
                let b = src[i * 4];
                let g = src[i * 4 + 1];
                let r = src[i * 4 + 2];
                alpha[i] = r.max(g).max(b);
            }
        }

        SelectObject(mem, old_bmp);
        DeleteObject(bmp);
        SelectObject(mem, old_font);
        DeleteObject(font);
        DeleteDC(mem);
        ReleaseDC(std::ptr::null_mut(), screen);

        Some(TextMask { w, h, alpha })
    }
}

/// Source-over a coverage mask tinted with `color` (straight RGB) into a
/// premultiplied pixmap.
pub fn draw_text(
    dst: &mut Pixmap,
    mask: &TextMask,
    x: f32,
    y: f32,
    color: (u8, u8, u8),
    opacity: f32,
) {
    if opacity <= 0.0 {
        return;
    }
    let dw = dst.width() as i32;
    let dh = dst.height() as i32;
    let ox = x.round() as i32;
    let oy = y.round() as i32;
    let width = dst.width();
    let data = dst.data_mut();
    for my in 0..mask.h as i32 {
        let py = oy + my;
        if py < 0 || py >= dh {
            continue;
        }
        for mx in 0..mask.w as i32 {
            let px = ox + mx;
            if px < 0 || px >= dw {
                continue;
            }
            let cov = mask.alpha[(my as u32 * mask.w + mx as u32) as usize];
            if cov == 0 {
                continue;
            }
            let a = (cov as f32 / 255.0) * opacity;
            let idx = ((py as u32 * width + px as u32) * 4) as usize;
            let inv = 1.0 - a;
            let sr = color.0 as f32 * a;
            let sg = color.1 as f32 * a;
            let sb = color.2 as f32 * a;
            data[idx] = (sr + data[idx] as f32 * inv).min(255.0) as u8;
            data[idx + 1] = (sg + data[idx + 1] as f32 * inv).min(255.0) as u8;
            data[idx + 2] = (sb + data[idx + 2] as f32 * inv).min(255.0) as u8;
            data[idx + 3] = ((a * 255.0) + data[idx + 3] as f32 * inv).min(255.0) as u8;
        }
    }
}
