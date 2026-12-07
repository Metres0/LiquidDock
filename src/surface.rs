//! Per-pixel alpha window surface backed by a 32-bit DIB.

use std::ffi::c_void;

use tiny_skia::Pixmap;

use crate::win::*;

pub struct LayeredSurface {
    screen: HDC,
    mem: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    pub w: u32,
    pub h: u32,
}

impl LayeredSurface {
    pub fn new(w: u32, h: u32) -> Option<Self> {
        if w == 0 || h == 0 {
            return None;
        }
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
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(mem, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                if !bmp.is_null() {
                    let _ = DeleteObject(bmp);
                }
                let _ = DeleteDC(mem);
                ReleaseDC(std::ptr::null_mut(), screen);
                return None;
            }
            let old = SelectObject(mem, bmp);
            Some(Self {
                screen,
                mem,
                bmp,
                old,
                bits: bits as *mut u8,
                w,
                h,
            })
        }
    }

    /// Copy a premultiplied RGBA pixmap into the window and push it to DWM.
    pub fn present(&mut self, hwnd: HWND, pixmap: &Pixmap) {
        if pixmap.width() != self.w || pixmap.height() != self.h {
            return;
        }
        unsafe {
            let src = pixmap.data();
            let count = (self.w * self.h) as usize;
            let dst = std::slice::from_raw_parts_mut(self.bits, count * 4);
            for i in 0..count {
                dst[i * 4] = src[i * 4 + 2];
                dst[i * 4 + 1] = src[i * 4 + 1];
                dst[i * 4 + 2] = src[i * 4];
                dst[i * 4 + 3] = src[i * 4 + 3];
            }
            let size = SIZE {
                cx: self.w as i32,
                cy: self.h as i32,
            };
            let src_pt = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA,
            };
            let _ = UpdateLayeredWindow(
                hwnd,
                self.screen,
                std::ptr::null(),
                &size,
                self.mem,
                &src_pt,
                0,
                &blend,
                ULW_ALPHA,
            );
        }
    }
}

impl Drop for LayeredSurface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.mem, self.old);
            let _ = DeleteObject(self.bmp);
            let _ = DeleteDC(self.mem);
            ReleaseDC(std::ptr::null_mut(), self.screen);
        }
    }
}
