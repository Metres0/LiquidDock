//! Liquid glass renderer (tiny-skia).
//!
//! Everything is drawn into one premultiplied RGBA pixmap that is handed to
//! `UpdateLayeredWindow`.  The window is a plain WS_EX_LAYERED popup, which
//! keeps the process tiny: no D3D, no DirectComposition, no webview.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};

use tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, GradientStop, LineCap, LineJoin, LinearGradient,
    Paint, Path, PathBuilder, Pattern, Pixmap, Point, RadialGradient, SpreadMode, Stroke,
    Transform,
};

use crate::config::Config;
use crate::text::{draw_text, TextEngine};
use crate::win::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    ReleaseDC,
    SelectObject, SetWindowDisplayAffinity, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT,
    DIB_RGB_COLORS, HWND, SRCCOPY, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
};

// ---------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------

pub struct Layout {
    pub scale: f32,
    pub icon: f32,
    pub gap: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    pub dot_h: f32,
    pub panel_w: f32,
    pub panel_h: f32,
    pub win_w: u32,
    pub win_h: u32,
    pub panel_x: f32,
    pub panel_top: f32,
    pub max_mag: f32,
    pub centers: Vec<f32>,
    pub plus_center: f32,
    pub tooltip_h: f32,
    pub monitor_h: f32,
    pub bottom_pad: f32,
    pub icon_bottom: f32,
    pub dot_y: f32,
}

impl Layout {
    pub fn compute(cfg: &Config, app_count: usize, dpi: u32) -> Self {
        let scale = (dpi as f32 / 96.0).max(0.75);
        let icon = cfg.icon_size as f32 * scale;
        let gap = (icon * 0.22).clamp(6.0 * scale, 14.0 * scale);
        let pad_x = icon * 0.34;
        let pad_y = icon * 0.24;
        let dot_h = icon * 0.20;
        let panel_h = icon + pad_y * 2.0 + dot_h;
        let max_mag = cfg.magnification;

        let mut centers = Vec::with_capacity(app_count);
        let mut cursor = pad_x;
        for _ in 0..app_count {
            centers.push(cursor + icon / 2.0);
            cursor += icon + gap;
        }
        if app_count > 0 {
            cursor += gap * 1.1;
        }
        let plus_center = cursor + icon / 2.0;
        cursor += icon;
        let panel_w = cursor + pad_x;

        let side = (icon * 0.62).max(20.0 * scale);
        let tooltip_h = 28.0 * scale;
        let monitor_h = if cfg.show_monitor { 22.0 * scale } else { 0.0 };
        let top_space = icon * (max_mag - 1.0) + tooltip_h + 16.0 * scale;
        let bottom_pad = 16.0 * scale;
        let win_w = (panel_w + side * 2.0).ceil() as u32;
        let win_h = (panel_h + top_space + bottom_pad).ceil() as u32;
        let panel_x = (win_w as f32 - panel_w) / 2.0;
        let panel_top = win_h as f32 - bottom_pad - panel_h;
        for c in &mut centers {
            *c += panel_x;
        }
        let plus_center = plus_center + panel_x;
        let icon_top = panel_top + pad_y;
        let icon_bottom = icon_top + icon;
        let dot_y = icon_bottom + dot_h * 0.55;

        Self {
            scale,
            icon,
            gap,
            pad_x,
            pad_y,
            dot_h,
            panel_w,
            panel_h,
            win_w,
            win_h,
            panel_x,
            panel_top,
            max_mag,
            centers,
            plus_center,
            tooltip_h,
            monitor_h,
            bottom_pad,
            icon_bottom,
            dot_y,
        }
    }
}

pub struct AppVisual {
    pub name: String,
    pub icon: Option<Pixmap>,
    pub running: bool,
    /// 0..1, 1 = idle.
    pub bounce: f32,
    /// Lower-case executable name used to detect running instances.
    pub match_name: String,
}

// ---------------------------------------------------------------------------
// Backdrop capture
// ---------------------------------------------------------------------------

pub struct Backdrop {
    pub pixmap: Pixmap,
    /// Window-local coordinates of the capture's top left corner.
    pub origin_x: f32,
    pub origin_y: f32,
    /// Bumped for every capture; invalidates the cached glass layer.
    pub rev: u64,
}

static BACKDROP_REV: AtomicU64 = AtomicU64::new(1);

struct Capture {
    w: u32,
    h: u32,
    pixels: Vec<u8>,
}

fn gdi_capture(x: i32, y: i32, w: u32, h: u32) -> Option<Capture> {
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        if screen.is_null() {
            return None;
        }
        let mem = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w as i32, h as i32);
        if mem.is_null() || bmp.is_null() {
            if !mem.is_null() {
                let _ = DeleteDC(mem);
            }
            if !bmp.is_null() {
                let _ = DeleteObject(bmp);
            }
            ReleaseDC(std::ptr::null_mut(), screen);
            return None;
        }
        let old = SelectObject(mem, bmp);
        let _ = BitBlt(
            mem,
            0,
            0,
            w as i32,
            h as i32,
            screen,
            x,
            y,
            SRCCOPY | CAPTUREBLT,
        );

        let mut info = BITMAPINFO {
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
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let lines = GetDIBits(
            mem,
            bmp,
            0,
            h,
            pixels.as_mut_ptr() as *mut _,
            &mut info,
            DIB_RGB_COLORS,
        );

        SelectObject(mem, old);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem);
        ReleaseDC(std::ptr::null_mut(), screen);

        if lines == 0 {
            None
        } else {
            Some(Capture { w, h, pixels })
        }
    }
}

fn downsample(cap: &Capture, factor: u32) -> (u32, u32, Vec<u8>) {
    let f = factor.max(1);
    let sw = (cap.w / f).max(1);
    let sh = (cap.h / f).max(1);
    let mut out = vec![0u8; (sw * sh * 4) as usize];
    let cw = cap.w as usize;
    for sy in 0..sh as usize {
        for sx in 0..sw as usize {
            let mut acc = [0u32; 4];
            let mut count = 0u32;
            let x0 = sx * f as usize;
            let y0 = sy * f as usize;
            for yy in y0..(y0 + f as usize).min(cap.h as usize) {
                for xx in x0..(x0 + f as usize).min(cw) {
                    let i = (yy * cw + xx) * 4;
                    acc[0] += cap.pixels[i] as u32;
                    acc[1] += cap.pixels[i + 1] as u32;
                    acc[2] += cap.pixels[i + 2] as u32;
                    acc[3] += cap.pixels[i + 3] as u32;
                    count += 1;
                }
            }
            let o = (sy * sw as usize + sx) * 4;
            let n = count.max(1);
            out[o] = (acc[0] / n) as u8;
            out[o + 1] = (acc[1] / n) as u8;
            out[o + 2] = (acc[2] / n) as u8;
            out[o + 3] = 255;
        }
    }
    (sw, sh, out)
}

fn box_blur(data: &mut [u8], w: usize, h: usize, radius: usize, passes: usize) {
    if radius == 0 || w == 0 || h == 0 {
        return;
    }
    let mut tmp = vec![0u8; data.len()];
    let div = (radius * 2 + 1) as u32;
    for _ in 0..passes {
        // horizontal
        for y in 0..h {
            let row = y * w * 4;
            for c in 0..4 {
                let mut sum = 0u32;
                for i in 0..=(radius * 2) {
                    let xi = (i as isize - radius as isize).clamp(0, w as isize - 1) as usize;
                    sum += data[row + xi * 4 + c] as u32;
                }
                for x in 0..w {
                    tmp[row + x * 4 + c] = (sum / div) as u8;
                    let add = (x + radius + 1).min(w - 1);
                    let sub = x.saturating_sub(radius).min(w - 1);
                    sum += data[row + add * 4 + c] as u32;
                    sum -= data[row + sub * 4 + c] as u32;
                }
            }
        }
        // vertical
        for x in 0..w {
            for c in 0..4 {
                let mut sum = 0u32;
                for i in 0..=(radius * 2) {
                    let yi = (i as isize - radius as isize).clamp(0, h as isize - 1) as usize;
                    sum += tmp[(yi * w + x) * 4 + c] as u32;
                }
                for y in 0..h {
                    data[(y * w + x) * 4 + c] = (sum / div) as u8;
                    let add = (y + radius + 1).min(h - 1);
                    let sub = y.saturating_sub(radius).min(h - 1);
                    sum += tmp[(add * w + x) * 4 + c] as u32;
                    sum -= tmp[(sub * w + x) * 4 + c] as u32;
                }
            }
        }
    }
}

fn upscale(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let mut out = vec![0u8; (dw * dh * 4) as usize];
    if sw == 0 || sh == 0 {
        return out;
    }
    for y in 0..dh {
        let sy = ((y as f32 + 0.5) / dh as f32) * sh as f32 - 0.5;
        let y0 = sy.floor().max(0.0) as u32;
        let y1 = (y0 + 1).min(sh - 1);
        let fy = (sy - y0 as f32).clamp(0.0, 1.0);
        for x in 0..dw {
            let sx = ((x as f32 + 0.5) / dw as f32) * sw as f32 - 0.5;
            let x0 = sx.floor().max(0.0) as u32;
            let x1 = (x0 + 1).min(sw - 1);
            let fx = (sx - x0 as f32).clamp(0.0, 1.0);
            let i00 = ((y0 * sw + x0) * 4) as usize;
            let i10 = ((y0 * sw + x1) * 4) as usize;
            let i01 = ((y1 * sw + x0) * 4) as usize;
            let i11 = ((y1 * sw + x1) * 4) as usize;
            let o = ((y * dw + x) * 4) as usize;
            for c in 0..4 {
                let top = src[i00 + c] as f32 * (1.0 - fx) + src[i10 + c] as f32 * fx;
                let bot = src[i01 + c] as f32 * (1.0 - fx) + src[i11 + c] as f32 * fx;
                out[o + c] = (top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

/// Grab a strip of the desktop and frost it.  The dock samples a strip that
/// sits just above its own (transparent) window, so the result is never a
/// photograph of the dock itself, and no capture-exclusion tricks are needed.
// Ambient capture for the glass
//
// The dock cannot photograph what is directly behind it (its own window covers
// that area), so it builds its environment out of three strips: the desktop
// above the dock, and the desktop at the dock's height to its left and right.
// The side strips give the glass its dark/colourful edges; the top strip gives
// it the milky interior.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct CaptureRect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

struct Frosted {
    w: u32,
    px: Vec<u8>,
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn frost_region(rect: CaptureRect, tw: u32, th: u32) -> Option<Frosted> {
    if rect.w < 4 || rect.h < 4 || tw < 2 || th < 2 {
        return None;
    }
    let cap = gdi_capture(rect.x, rect.y, rect.w, rect.h)?;
    let (sw, sh, mut small) = downsample(&cap, 3);
    box_blur(&mut small, sw as usize, sh as usize, 1, 2);
    let px = upscale(&small, sw, sh, tw, th);
    Some(Frosted { w: tw, px })
}

fn grade_pixel(rgb: &mut [f32; 3]) {
    let luma = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2];
    let sat = 1.32;
    let con = 1.04;
    for c in rgb.iter_mut() {
        let v = luma + (*c - luma) * sat;
        *c = ((v - 128.0) * con + 128.0 + 3.0).clamp(0.0, 255.0);
    }
}

/// Capture the dock's surroundings and frost them into one backdrop texture.
pub fn capture_environment(
    windows: &[HWND],
    top: CaptureRect,
    left: Option<CaptureRect>,
    right: Option<CaptureRect>,
    target_w: u32,
    target_h: u32,
) -> Option<Backdrop> {
    if target_w < 4 || target_h < 4 {
        return None;
    }
    unsafe {
        for hwnd in windows {
            let _ = SetWindowDisplayAffinity(*hwnd, WDA_EXCLUDEFROMCAPTURE);
        }
    }
    let top_f = frost_region(top, target_w, target_h);
    let left_f = left.and_then(|r| frost_region(r, (target_w / 4).max(24), target_h));
    let right_f = right.and_then(|r| frost_region(r, (target_w / 4).max(24), target_h));
    unsafe {
        for hwnd in windows {
            let _ = SetWindowDisplayAffinity(*hwnd, WDA_NONE);
        }
    }
    let top_f = top_f?;

    let mut rgba = vec![0u8; (target_w * target_h * 4) as usize];
    for y in 0..target_h {
        for x in 0..target_w {
            let u = (x as f32 + 0.5) / target_w as f32;
            let lw = (1.0 - smoothstep(0.0, 0.42, u)) * 0.82;
            let rw = smoothstep(0.58, 1.0, u) * 0.82;
            let ti = ((y * target_w + x) * 4) as usize;
            let mut rgb = [
                top_f.px[ti + 2] as f32,
                top_f.px[ti + 1] as f32,
                top_f.px[ti] as f32,
            ];
            if let Some(l) = &left_f {
                if lw > 0.001 {
                    let sx = (((1.0 - u / 0.42) * (l.w as f32 - 1.0)).clamp(0.0, (l.w - 1) as f32))
                        as u32;
                    let li = ((y * l.w + sx) * 4) as usize;
                    let lc = [l.px[li + 2] as f32, l.px[li + 1] as f32, l.px[li] as f32];
                    for c in 0..3 {
                        rgb[c] = rgb[c] * (1.0 - lw) + lc[c] * lw;
                    }
                }
            }
            if let Some(r) = &right_f {
                if rw > 0.001 {
                    let sx = (((u - 0.58) / 0.42) * (r.w as f32 - 1.0))
                        .clamp(0.0, (r.w - 1) as f32) as u32;
                    let ri = ((y * r.w + sx) * 4) as usize;
                    let rc = [r.px[ri + 2] as f32, r.px[ri + 1] as f32, r.px[ri] as f32];
                    for c in 0..3 {
                        rgb[c] = rgb[c] * (1.0 - rw) + rc[c] * rw;
                    }
                }
            }
            grade_pixel(&mut rgb);
            let o = ((y * target_w + x) * 4) as usize;
            rgba[o] = rgb[0] as u8;
            rgba[o + 1] = rgb[1] as u8;
            rgba[o + 2] = rgb[2] as u8;
            rgba[o + 3] = 255;
        }
    }

    let pixmap = Pixmap::from_vec(rgba, tiny_skia::IntSize::from_wh(target_w, target_h)?)?;
    if std::env::var_os("LIQUIDDOCK_DUMP_BACKDROP").is_some() {
        if let Some(dir) = crate::util::dirs_appdata().map(|d| d.join("LiquidDock")) {
            let _ = std::fs::create_dir_all(&dir);
            let _ = pixmap.save_png(dir.join("backdrop.png"));
        }
    }
    Some(Backdrop {
        pixmap,
        origin_x: 0.0,
        origin_y: 0.0,
        rev: BACKDROP_REV.fetch_add(1, Ordering::Relaxed),
    })
}

// ---------------------------------------------------------------------------
// Shapes
// ---------------------------------------------------------------------------

fn capsule_path(l: &Layout, bump_x: f32, bump: f32) -> Option<Path> {
    let x0 = l.panel_x;
    let x1 = l.panel_x + l.panel_w;
    let y0 = l.panel_top;
    let y1 = l.panel_top + l.panel_h;
    let r = l.panel_h / 2.0;
    let k = r * 0.552_284_8;
    let mut pb = PathBuilder::new();

    pb.move_to(x0 + r, y1);
    pb.line_to(x1 - r, y1);
    pb.cubic_to(x1 - r + k, y1, x1, y1 - r + k, x1, y1 - r);
    pb.line_to(x1, y0 + r);
    pb.cubic_to(x1, y0 + r - k, x1 - r + k, y0, x1 - r, y0);

    // top edge, right to left, with an organic bump under the cursor
    let steps = ((x1 - x0) / 2.0).ceil().max(8.0) as usize;
    let span = (x1 - r) - (x0 + r);
    if span > 0.5 {
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let x = x1 - r - span * t;
            let sigma = l.icon * 1.55;
            let d = (x - bump_x) / sigma;
            let lift = bump * (-(d * d)).exp();
            pb.line_to(x, y0 - lift);
        }
    }

    pb.cubic_to(x0 + r - k, y0, x0, y0 + r - k, x0, y0 + r);
    pb.line_to(x0, y1 - r);
    pb.cubic_to(x0, y1 - r + k, x0 + r - k, y1, x0 + r, y1);
    pb.close();
    pb.finish()
}

fn round_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let k = r * 0.552_284_8;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

fn circle_path(cx: f32, cy: f32, r: f32) -> Option<Path> {
    let k = r * 0.552_284_8;
    let mut pb = PathBuilder::new();
    pb.move_to(cx + r, cy);
    pb.cubic_to(cx + r, cy + k, cx + k, cy + r, cx, cy + r);
    pb.cubic_to(cx - k, cy + r, cx - r, cy + k, cx - r, cy);
    pb.cubic_to(cx - r, cy - k, cx - k, cy - r, cx, cy - r);
    pb.cubic_to(cx + k, cy - r, cx + r, cy - k, cx + r, cy);
    pb.close();
    pb.finish()
}

// ---------------------------------------------------------------------------
// Paints
// ---------------------------------------------------------------------------

fn solid(r: u8, g: u8, b: u8, a: u8) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(Color::from_rgba8(r, g, b, a));
    p.anti_alias = true;
    p
}

fn linear(
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    stops: &[(f32, (u8, u8, u8, u8))],
) -> Paint<'static> {
    let gs: Vec<GradientStop> = stops
        .iter()
        .map(|(p, c)| GradientStop::new(*p, Color::from_rgba8(c.0, c.1, c.2, c.3)))
        .collect();
    let mut p = Paint::default();
    if let Some(shader) = LinearGradient::new(
        Point::from_xy(x0, y0),
        Point::from_xy(x1, y1),
        gs,
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        p.shader = shader;
    }
    p.anti_alias = true;
    p
}

fn radial(cx: f32, cy: f32, r: f32, stops: &[(f32, (u8, u8, u8, u8))]) -> Paint<'static> {
    let gs: Vec<GradientStop> = stops
        .iter()
        .map(|(p, c)| GradientStop::new(*p, Color::from_rgba8(c.0, c.1, c.2, c.3)))
        .collect();
    let mut p = Paint::default();
    if let Some(shader) = RadialGradient::new(
        Point::from_xy(cx, cy),
        Point::from_xy(cx, cy),
        r,
        gs,
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        p.shader = shader;
    }
    p.anti_alias = true;
    p
}

fn fill(pm: &mut Pixmap, path: &Path, paint: &Paint) {
    pm.fill_path(path, paint, FillRule::Winding, Transform::identity(), None);
}

fn stroke(pm: &mut Pixmap, path: &Path, paint: &Paint, width: f32) {
    let st = Stroke {
        width,
        miter_limit: 2.0,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        dash: None,
    };
    pm.stroke_path(path, paint, &st, Transform::identity(), None);
}

#[derive(Clone, Copy)]
struct Palette {
    tint_a: (u8, u8, u8, u8),
    tint_b: (u8, u8, u8, u8),
    blob1: (u8, u8, u8),
    blob2: (u8, u8, u8),
    blob3: (u8, u8, u8),
    accent: (u8, u8, u8),
}

fn palette(theme: &str) -> Palette {
    match theme {
        "sunset" => Palette {
            tint_a: (46, 18, 40, 150),
            tint_b: (20, 8, 26, 170),
            blob1: (255, 122, 89),
            blob2: (255, 45, 149),
            blob3: (255, 209, 102),
            accent: (255, 170, 140),
        },
        "emerald" => Palette {
            tint_a: (6, 38, 36, 150),
            tint_b: (3, 18, 22, 170),
            blob1: (20, 241, 176),
            blob2: (59, 130, 246),
            blob3: (163, 255, 18),
            accent: (120, 255, 220),
        },
        "mono" => Palette {
            tint_a: (30, 32, 40, 150),
            tint_b: (12, 13, 18, 170),
            blob1: (220, 230, 255),
            blob2: (140, 160, 200),
            blob3: (255, 255, 255),
            accent: (235, 240, 255),
        },
        _ => Palette {
            tint_a: (24, 18, 52, 145),
            tint_b: (8, 10, 30, 165),
            blob1: (123, 92, 255),
            blob2: (41, 214, 255),
            blob3: (255, 79, 216),
            accent: (110, 231, 255),
        },
    }
}

// ---------------------------------------------------------------------------
// Image blitting
// ---------------------------------------------------------------------------

fn draw_image_scaled(
    dst: &mut Pixmap,
    src: &Pixmap,
    dx: f32,
    dy: f32,
    dw: f32,
    dh: f32,
    opacity: f32,
) {
    if dw <= 0.5 || dh <= 0.5 || opacity <= 0.0 {
        return;
    }
    let dst_w = dst.width() as i32;
    let dst_h = dst.height() as i32;
    let x0 = dx.floor().max(0.0) as i32;
    let y0 = dy.floor().max(0.0) as i32;
    let x1 = (dx + dw).ceil().min(dst_w as f32) as i32;
    let y1 = (dy + dh).ceil().min(dst_h as f32) as i32;
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let sw = src.width() as f32;
    let sh = src.height() as f32;
    let sdata = src.data();
    let ddata = dst.data_mut();
    for py in y0..y1 {
        let v = ((py as f32 + 0.5 - dy) / dh) * sh - 0.5;
        let sy0 = v.floor().max(0.0).min((src.height() - 1) as f32) as u32;
        let sy1 = (sy0 + 1).min(src.height() - 1);
        let fy = (v - sy0 as f32).clamp(0.0, 1.0);
        for px in x0..x1 {
            let u = ((px as f32 + 0.5 - dx) / dw) * sw - 0.5;
            let sx0 = u.floor().max(0.0).min((src.width() - 1) as f32) as u32;
            let sx1 = (sx0 + 1).min(src.width() - 1);
            let fx = (u - sx0 as f32).clamp(0.0, 1.0);

            let i00 = ((sy0 * sw as u32 + sx0) * 4) as usize;
            let i10 = ((sy0 * sw as u32 + sx1) * 4) as usize;
            let i01 = ((sy1 * sw as u32 + sx0) * 4) as usize;
            let i11 = ((sy1 * sw as u32 + sx1) * 4) as usize;
            let mut sample = [0f32; 4];
            for c in 0..4 {
                let top = sdata[i00 + c] as f32 * (1.0 - fx) + sdata[i10 + c] as f32 * fx;
                let bot = sdata[i01 + c] as f32 * (1.0 - fx) + sdata[i11 + c] as f32 * fx;
                sample[c] = (top * (1.0 - fy) + bot * fy) * opacity;
            }
            if sample[3] < 0.5 {
                continue;
            }
            let o = ((py as u32 * dst_w as u32 + px as u32) * 4) as usize;
            let inv = 1.0 - sample[3].min(255.0) / 255.0;
            ddata[o] = (sample[0] + ddata[o] as f32 * inv).min(255.0) as u8;
            ddata[o + 1] = (sample[1] + ddata[o + 1] as f32 * inv).min(255.0) as u8;
            ddata[o + 2] = (sample[2] + ddata[o + 2] as f32 * inv).min(255.0) as u8;
            ddata[o + 3] = (sample[3] + ddata[o + 3] as f32 * inv).min(255.0) as u8;
        }
    }
}

// ---------------------------------------------------------------------------
// Scene + renderer
// ---------------------------------------------------------------------------

pub struct Scene<'a> {
    pub layout: &'a Layout,
    pub apps: &'a [AppVisual],
    pub mags: &'a [f32],
    pub plus_mag: f32,
    pub hover_app: Option<usize>,
    pub hover_plus: bool,
    pub backdrop: Option<&'a Backdrop>,
    pub tooltip: Option<(&'a str, f32)>,
    pub toast: Option<(&'a str, f32)>,
    pub app_usage: Option<(u64, f32, f32)>,
    pub history: &'a VecDeque<(f32, f32)>,
    pub theme: &'a str,
    pub pressed_app: Option<usize>,
    pub pressed_plus: bool,
    pub show_running: bool,
    pub backdrop_rev: u64,
    pub sys_cpu: f32,
    pub sys_mem: f32,
}

struct ShadowCache {
    w: u32,
    h: u32,
    key: [i32; 4],
    pixmap: Pixmap,
}

pub struct Renderer {
    pub text: TextEngine,
    shadow: Option<ShadowCache>,
    glass: Option<GlassCache>,
}

struct GlassCache {
    w: u32,
    h: u32,
    key: u64,
    pixmap: Pixmap,
}

// ---------------------------------------------------------------------------
// Liquid glass compositor
//
// The look follows zzyoxml/md3Music's prism_ui liquid-glass shader: a frosted
// capture is bent inward near the rim (a raised lens), split into red/blue at
// the bevel for chromatic dispersion, graded, tinted, and finished with a dark
// hairline plus top/bottom specular light.  The whole panel is static, so the
// result is cached and only icons animate on top of it.
// ---------------------------------------------------------------------------

fn glass_key(scene: &Scene) -> u64 {
    use std::hash::{Hash, Hasher};
    let l = scene.layout;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    l.win_w.hash(&mut h);
    l.win_h.hash(&mut h);
    for v in [l.panel_x, l.panel_top, l.panel_w, l.panel_h, l.scale, l.icon] {
        v.to_bits().hash(&mut h);
    }
    scene.theme.hash(&mut h);
    scene.backdrop_rev.hash(&mut h);
    h.finish()
}

fn panel_sdf(px: f32, py: f32, cx: f32, cy: f32, half_w: f32, half_h: f32, r: f32) -> (f32, f32, f32) {
    let qx = (px - cx).abs() - (half_w - r);
    let qy = (py - cy).abs() - (half_h - r);
    let ax = qx.max(0.0);
    let ay = qy.max(0.0);
    let dist = (ax * ax + ay * ay).sqrt() + qx.max(qy).min(0.0) - r;
    let inset = -dist;
    let mut nx = 0.0;
    let mut ny = 0.0;
    if ax > 0.0 || ay > 0.0 {
        let len = (ax * ax + ay * ay).sqrt().max(1e-5);
        nx = ax / len * (px - cx).signum();
        ny = ay / len * (py - cy).signum();
    } else if qx > qy {
        nx = (px - cx).signum();
    } else {
        ny = (py - cy).signum();
    }
    (inset, nx, ny)
}

fn sample_backdrop(bd: &Backdrop, x: f32, y: f32) -> [f32; 3] {
    let w = bd.pixmap.width();
    let h = bd.pixmap.height();
    if w == 0 || h == 0 {
        return [0.0, 0.0, 0.0];
    }
    let u = (x - bd.origin_x).clamp(0.0, (w - 1) as f32);
    let v = (y - bd.origin_y).clamp(0.0, (h - 1) as f32);
    let x0 = u.floor() as usize;
    let y0 = v.floor() as usize;
    let x1 = (x0 + 1).min(w as usize - 1);
    let y1 = (y0 + 1).min(h as usize - 1);
    let fx = u - x0 as f32;
    let fy = v - y0 as f32;
    let d = bd.pixmap.data();
    let i00 = (y0 * w as usize + x0) * 4;
    let i10 = (y0 * w as usize + x1) * 4;
    let i01 = (y1 * w as usize + x0) * 4;
    let i11 = (y1 * w as usize + x1) * 4;
    let mut out = [0.0f32; 3];
    for c in 0..3 {
        let top = d[i00 + c] as f32 * (1.0 - fx) + d[i10 + c] as f32 * fx;
        let bot = d[i01 + c] as f32 * (1.0 - fx) + d[i11 + c] as f32 * fx;
        out[c] = top * (1.0 - fy) + bot * fy;
    }
    out
}

fn theme_tint(pal: &Palette, tx: f32, ty: f32) -> [f32; 3] {
    let t = (tx * 0.62 + ty * 0.38).clamp(0.0, 1.0);
    let accent = if t < 0.5 {
        let k = t * 2.0;
        [
            pal.blob1.0 as f32 * (1.0 - k) + pal.blob2.0 as f32 * k,
            pal.blob1.1 as f32 * (1.0 - k) + pal.blob2.1 as f32 * k,
            pal.blob1.2 as f32 * (1.0 - k) + pal.blob2.2 as f32 * k,
        ]
    } else {
        let k = (t - 0.5) * 2.0;
        [
            pal.blob2.0 as f32 * (1.0 - k) + pal.blob3.0 as f32 * k,
            pal.blob2.1 as f32 * (1.0 - k) + pal.blob3.1 as f32 * k,
            pal.blob2.2 as f32 * (1.0 - k) + pal.blob3.2 as f32 * k,
        ]
    };
    [
        pal.tint_b.0 as f32 * 0.58 + accent[0] * 0.42,
        pal.tint_b.1 as f32 * 0.58 + accent[1] * 0.42,
        pal.tint_b.2 as f32 * 0.58 + accent[2] * 0.42,
    ]
}

fn grain(x: i32, y: i32) -> f32 {
    let mut h = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h >> 24) as f32 / 255.0 - 0.5) * 6.0
}

fn draw_glass_panel(pm: &mut Pixmap, l: &Layout, bd: &Backdrop, pal: &Palette) {
    let scale = l.scale;
    let x0 = l.panel_x;
    let y0 = l.panel_top;
    let w = l.panel_w;
    let h = l.panel_h;
    let cx = x0 + w / 2.0;
    let cy = y0 + h / 2.0;
    let half_w = w / 2.0;
    let half_h = h / 2.0;
    let radius = (h / 2.0).min(w / 2.0);
    let bevel = (20.0 * scale).min(radius * 0.9).max(1.0);
    let refraction = (52.0 * scale).min(radius - 1.0).max(1.0);
    let dispersion = 4.6 * scale;
    let line = 0.8 * scale;
    let sat = 2.05;
    let contrast = -0.06;
    let tint_alpha = 0.46;

    let win_w = pm.width() as i32;
    let win_h = pm.height() as i32;
    let ix0 = (x0.floor() as i32).max(0);
    let iy0 = (y0.floor() as i32).max(0);
    let ix1 = ((x0 + w).ceil() as i32).min(win_w);
    let iy1 = ((y0 + h).ceil() as i32).min(win_h);
    let data = pm.data_mut();

    for y in iy0..iy1 {
        for x in ix0..ix1 {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let (inset, nx, ny) = panel_sdf(px, py, cx, cy, half_w, half_h, radius);
            if inset < -0.6 {
                continue;
            }
            let coverage = ((inset + 0.5) / 1.0).clamp(0.0, 1.0);
            let rise = (1.0 - (inset / bevel).clamp(0.0, 1.0)).max(0.0);
            let depth = refraction * (1.0 - (1.0 - rise * rise).max(0.0).sqrt());
            let sx = px - nx * depth;
            let sy = py - ny * depth;
            let base = sample_backdrop(bd, sx, sy);

            let mut col = base;
            let near = (1.0
                - ((inset - 7.0 * scale) / (3.0 * scale)).clamp(0.0, 1.0))
            .max(0.0);
            if dispersion > 0.05 && near > 0.0 {
                let amt = 0.5
                    * dispersion
                    * (0.6 + 0.4 * ny.abs() * (1.0 - inset / (7.0 * scale)).max(0.0))
                    * near;
                let px2 = ny * amt;
                let py2 = nx * amt;
                let red = sample_backdrop(bd, sx + px2, sy + py2);
                let blue = sample_backdrop(bd, sx - px2, sy - py2);
                col = [red[0], base[1], blue[2]];
            }

            // Saturation + gentle contrast, as the glass grade.
            let luma = 0.2126 * col[0] + 0.7152 * col[1] + 0.0722 * col[2];
            let mut rr = (luma + (col[0] - luma) * sat - 127.5) * (1.0 + contrast) + 127.5;
            let mut gg = (luma + (col[1] - luma) * sat - 127.5) * (1.0 + contrast) + 127.5;
            let mut bb = (luma + (col[2] - luma) * sat - 127.5) * (1.0 + contrast) + 127.5;

            let tx = ((px - x0) / w).clamp(0.0, 1.0);
            let ty = ((py - y0) / h).clamp(0.0, 1.0);
            let tint = theme_tint(pal, tx, ty);
            rr = rr * (1.0 - tint_alpha) + tint[0] * tint_alpha;
            gg = gg * (1.0 - tint_alpha) + tint[1] * tint_alpha;
            bb = bb * (1.0 - tint_alpha) + tint[2] * tint_alpha;

            // Dark hairline just inside the rim.
            if inset < line {
                let t = 1.0 - (inset / line).clamp(0.0, 1.0);
                rr *= 1.0 - 0.40 * t;
                gg *= 1.0 - 0.40 * t;
                bb *= 1.0 - 0.40 * t;
            }

            // Top/bottom specular band and its short tail.
            let within = (inset - line).max(0.0);
            let facing = ny * ny;
            let top_bias = if ny < 0.0 { 1.0 } else { 0.55 };
            let band = (1.0 - within / (1.7 * scale)).clamp(0.0, 1.0);
            let tail = (1.0 - within / (5.0 * scale)).clamp(0.0, 1.0) * 0.30;
            let shine = ((0.85 * facing * band * top_bias) + tail).clamp(0.0, 1.0) * 0.40;
            rr += (255.0 - rr) * shine;
            gg += (255.0 - gg) * shine;
            bb += (255.0 - bb) * shine;

            let n = grain(x, y);
            rr = (rr + n).clamp(0.0, 255.0);
            gg = (gg + n).clamp(0.0, 255.0);
            bb = (bb + n).clamp(0.0, 255.0);

            let idx = ((y as u32 * win_w as u32 + x as u32) * 4) as usize;
            let a = coverage * 255.0;
            data[idx] = (rr * coverage) as u8;
            data[idx + 1] = (gg * coverage) as u8;
            data[idx + 2] = (bb * coverage) as u8;
            data[idx + 3] = a as u8;
        }
    }
}

fn draw_glass_fallback(pm: &mut Pixmap, l: &Layout, pal: &Palette) {
    let Some(path) = capsule_path(l, l.panel_x + l.panel_w / 2.0, 0.0) else {
        return;
    };
    let paint = linear(
        l.panel_x,
        l.panel_top,
        l.panel_x,
        l.panel_top + l.panel_h,
        &[
            (0.0, (pal.tint_a.0, pal.tint_a.1, pal.tint_a.2, 236)),
            (0.55, (pal.tint_b.0, pal.tint_b.1, pal.tint_b.2, 244)),
            (1.0, (8, 9, 24, 248)),
        ],
    );
    fill(pm, &path, &paint);
}

fn draw_panel_rim(pm: &mut Pixmap, l: &Layout, pal: &Palette) {
    let Some(path) = capsule_path(l, l.panel_x + l.panel_w / 2.0, 0.0) else {
        return;
    };
    stroke(
        pm,
        &path,
        &solid(pal.accent.0, pal.accent.1, pal.accent.2, 24),
        7.0 * l.scale,
    );
    stroke(pm, &path, &solid(0, 0, 0, 66), 2.4 * l.scale);
    let rim = linear(
        l.panel_x,
        l.panel_top,
        l.panel_x + l.panel_w,
        l.panel_top + l.panel_h,
        &[
            (0.0, (255, 255, 255, 210)),
            (0.3, (pal.accent.0, pal.accent.1, pal.accent.2, 118)),
            (0.58, (255, 255, 255, 54)),
            (0.82, (pal.blob1.0, pal.blob1.1, pal.blob1.2, 82)),
            (1.0, (255, 255, 255, 150)),
        ],
    );
    stroke(pm, &path, &rim, 1.35 * l.scale);

    let inner = l.clone_for_inset(2.0);
    if let Some(p2) = capsule_path(&inner, l.panel_x + l.panel_w / 2.0, 0.0) {
        let spec = linear(
            l.panel_x,
            l.panel_top,
            l.panel_x,
            l.panel_top + l.panel_h * 0.4,
            &[
                (0.0, (255, 255, 255, 100)),
                (1.0, (255, 255, 255, 0)),
            ],
        );
        stroke(pm, &p2, &spec, 1.3 * l.scale);
    }
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

impl Renderer {
    pub fn new() -> Self {
        Self {
            text: TextEngine::default(),
            shadow: None,
            glass: None,
        }
    }

    fn ensure_glass(&mut self, scene: &Scene) {
        let l = scene.layout;
        let key = glass_key(scene);
        if let Some(cache) = &self.glass {
            if cache.key == key && cache.w == l.win_w && cache.h == l.win_h {
                return;
            }
        }
        let Some(mut pm) = Pixmap::new(l.win_w, l.win_h) else {
            return;
        };
        self.ensure_shadow(l);
        if let Some(shadow) = &self.shadow {
            let mut paint = tiny_skia::PixmapPaint::default();
            paint.opacity = 0.72;
            paint.quality = FilterQuality::Bilinear;
            let _ = pm.draw_pixmap(
                0,
                0,
                shadow.pixmap.as_ref(),
                &paint,
                Transform::identity(),
                None,
            );
        }
        let pal = palette(scene.theme);
        match scene.backdrop {
            Some(bd) => draw_glass_panel(&mut pm, l, bd, &pal),
            None => draw_glass_fallback(&mut pm, l, &pal),
        }
        draw_panel_rim(&mut pm, l, &pal);
        self.glass = Some(GlassCache {
            w: l.win_w,
            h: l.win_h,
            key,
            pixmap: pm,
        });
        // The shadow is baked into the cached glass; don't keep a second copy.
        self.shadow = None;
    }

    fn ensure_shadow(&mut self, l: &Layout) {
        let key = [
            l.panel_x as i32,
            l.panel_top as i32,
            l.panel_w as i32,
            l.panel_h as i32,
        ];
        if let Some(cache) = &self.shadow {
            if cache.w == l.win_w && cache.h == l.win_h && cache.key == key {
                return;
            }
        }
        let Some(mut pm) = Pixmap::new(l.win_w, l.win_h) else {
            return;
        };
        // Shadow geometry: the same capsule shifted a few pixels down.
        let mut shifted = Layout::compute(
            &Config {
                icon_size: (l.icon / l.scale) as u32,
                magnification: l.max_mag,
                ..Config::default()
            },
            l.centers.len(),
            (l.scale * 96.0) as u32,
        );
        shifted.win_w = l.win_w;
        shifted.win_h = l.win_h;
        shifted.panel_x = l.panel_x;
        shifted.panel_top = l.panel_top + 6.0 * l.scale;
        shifted.panel_w = l.panel_w;
        shifted.panel_h = l.panel_h;
        if let Some(path) = capsule_path(&shifted, l.panel_x + l.panel_w / 2.0, 0.0) {
            fill(&mut pm, &path, &solid(0, 0, 0, 255));
        }
        let (pw, ph) = (pm.width() as usize, pm.height() as usize);
        box_blur(
            pm.data_mut(),
            pw,
            ph,
            (l.icon * 0.38).round().max(4.0) as usize,
            3,
        );
        self.shadow = Some(ShadowCache {
            w: l.win_w,
            h: l.win_h,
            key,
            pixmap: pm,
        });
    }

    pub fn render(&mut self, pm: &mut Pixmap, scene: &Scene) {
        pm.fill(Color::TRANSPARENT);
        let l = scene.layout;
        let pal = palette(scene.theme);

        // The glass panel is static: everything that can react to the pointer
        // (icons, plus tile, tooltip) is drawn on top of the cached layer.
        self.ensure_glass(scene);
        if let Some(cache) = &self.glass {
            let mut paint = tiny_skia::PixmapPaint::default();
            paint.opacity = 1.0;
            paint.quality = FilterQuality::Nearest;
            let _ = pm.draw_pixmap(
                0,
                0,
                cache.pixmap.as_ref(),
                &paint,
                Transform::identity(),
                None,
            );
        }

        // App icons.
        for (i, app) in scene.apps.iter().enumerate() {
            let mag = scene.mags.get(i).copied().unwrap_or(1.0).clamp(1.0, l.max_mag);
            let size0 = l.icon * mag;
            let cx = l.centers.get(i).copied().unwrap_or(l.panel_x + l.pad_x);
            let bounce = bounce_offset(app.bounce, l.icon);
            let pressed = scene.pressed_app == Some(i);
            let size = if pressed { size0 * 0.93 } else { size0 };
            let x = cx - size / 2.0;
            let y = l.icon_bottom - size + bounce + if pressed { 2.0 * l.scale } else { 0.0 };
            match &app.icon {
                Some(icon) => draw_image_scaled(pm, icon, x, y, size, size, 1.0),
                None => draw_letter_tile(pm, &mut self.text, &app.name, x, y, size, pal.accent),
            }
        }

        // Plus tile.
        draw_plus_tile(
            pm,
            l,
            scene.plus_mag,
            scene.hover_plus,
            scene.pressed_plus,
            pal.accent,
            &mut self.text,
        );

        // Running indicators.
        if scene.show_running && scene.apps.iter().any(|a| a.running) {
            for (i, app) in scene.apps.iter().enumerate() {
                if !app.running {
                    continue;
                }
                let cx = l.centers.get(i).copied().unwrap_or(0.0);
                if let Some(p) = circle_path(cx, l.dot_y, 2.4 * l.scale) {
                    fill(pm, &p, &solid(pal.accent.0, pal.accent.1, pal.accent.2, 235));
                }
                if let Some(p) = circle_path(cx, l.dot_y, 5.2 * l.scale) {
                    let g = radial(
                        cx,
                        l.dot_y,
                        5.2 * l.scale,
                        &[
                            (0.0, (pal.accent.0, pal.accent.1, pal.accent.2, 90)),
                            (1.0, (pal.accent.0, pal.accent.1, pal.accent.2, 0)),
                        ],
                    );
                    fill(pm, &p, &g);
                }
            }
        }

        // Tooltip.
        if let Some((label, alpha)) = scene.tooltip {
            if alpha > 0.01 {
                let target = if let Some(hover) = scene.hover_app {
                    let mag = scene
                        .mags
                        .get(hover)
                        .copied()
                        .unwrap_or(1.0)
                        .clamp(1.0, l.max_mag);
                    let cx = l
                        .centers
                        .get(hover)
                        .copied()
                        .unwrap_or(l.panel_x + l.panel_w / 2.0);
                    Some((cx, l.icon_bottom - l.icon * mag))
                } else if scene.hover_plus {
                    Some((
                        l.plus_center,
                        l.icon_bottom - l.icon * scene.plus_mag.clamp(1.0, l.max_mag),
                    ))
                } else {
                    None
                };
                if let Some((cx, top)) = target {
                    draw_tooltip_at(pm, &mut self.text, l, cx, top, label, alpha, &pal);
                }
            }
        }

        if let Some((toast, alpha)) = scene.toast {
            if alpha > 0.01 {
                draw_tooltip_at(
                    pm,
                    &mut self.text,
                    l,
                    l.panel_x + l.panel_w / 2.0,
                    l.panel_top,
                    toast,
                    alpha,
                    &pal,
                );
            }
        }

        if scene.toast.is_none() && l.monitor_h > 0.5 {
            if let (Some(index), Some((mem, cpu, mem_pct))) = (scene.hover_app, scene.app_usage) {
                if let Some(cx) = l.centers.get(index).copied() {
                    draw_app_usage_bubbles(pm, l, &mut self.text, cx, mem, cpu, mem_pct);
                }
            } else {
                draw_monitor_bubbles(pm, l, &mut self.text, scene.sys_cpu, scene.sys_mem, scene.history);
            }
        }
    }

    pub fn render_menu(&mut self, pm: &mut Pixmap, scene: &MenuScene) {
        pm.fill(Color::TRANSPARENT);
        let pal = palette(scene.theme);
        let radius = (scene.body_h / 2.0).min(18.0 * scene.scale);
        let Some(path) = round_rect_path(
            scene.body_x,
            scene.body_y,
            scene.body_w,
            scene.body_h,
            radius,
        ) else {
            return;
        };

        // shadow
        let off = 5.0 * scene.scale;
        if let Some(shadow_path) = round_rect_path(
            scene.body_x,
            scene.body_y + off,
            scene.body_w,
            scene.body_h,
            radius,
        ) {
            if let Some(mut sp) = Pixmap::new(pm.width(), pm.height()) {
                fill(&mut sp, &shadow_path, &solid(0, 0, 0, 255));
                let (sw, sh) = (sp.width() as usize, sp.height() as usize);
                box_blur(
                    sp.data_mut(),
                    sw,
                    sh,
                    (10.0 * scene.scale) as usize,
                    2,
                );
                let mut paint = tiny_skia::PixmapPaint::default();
                paint.opacity = 0.5;
                paint.quality = FilterQuality::Bilinear;
                let _ = pm.draw_pixmap(0, 0, sp.as_ref(), &paint, Transform::identity(), None);
            }
        }

        if let Some(bd) = scene.backdrop {
            let shader = Pattern::new(
                bd.pixmap.as_ref(),
                SpreadMode::Pad,
                FilterQuality::Bilinear,
                1.0,
                Transform::from_translate(bd.origin_x, bd.origin_y),
            );
            let mut paint = Paint::default();
            paint.shader = shader;
            paint.anti_alias = true;
            fill(pm, &path, &paint);
        } else {
            let paint = linear(
                scene.body_x,
                scene.body_y,
                scene.body_x,
                scene.body_y + scene.body_h,
                &[(0.0, (28, 25, 52, 232)), (1.0, (10, 10, 24, 240))],
            );
            fill(pm, &path, &paint);
        }
        let tint = linear(
            scene.body_x,
            scene.body_y,
            scene.body_x,
            scene.body_y + scene.body_h,
            &[(0.0, (pal.tint_a.0, pal.tint_a.1, pal.tint_a.2, 150)), (1.0, (8, 10, 28, 185))],
        );
        fill(pm, &path, &tint);
        let gloss = linear(
            scene.body_x,
            scene.body_y,
            scene.body_x,
            scene.body_y + scene.body_h * 0.4,
            &[(0.0, (255, 255, 255, 26)), (1.0, (255, 255, 255, 0))],
        );
        fill(pm, &path, &gloss);
        stroke(pm, &path, &solid(0, 0, 0, 60), 2.0 * scene.scale);
        stroke(
            pm,
            &path,
            &solid(255, 255, 255, 78),
            1.0 * scene.scale,
        );

        // item hover backdrop
        if let Some(hover) = scene.hover {
            if let Some(rect) = scene.rects.get(hover) {
                if let Some(p) = round_rect_path(
                    scene.body_x + 6.0 * scene.scale,
                    scene.body_y + rect.y + 2.0 * scene.scale,
                    scene.body_w - 12.0 * scene.scale,
                    rect.h - 4.0 * scene.scale,
                    8.0 * scene.scale,
                ) {
                    fill(
                        pm,
                        &p,
                        &linear(
                            p.bounds().left(),
                            p.bounds().top(),
                            p.bounds().right(),
                            p.bounds().top(),
                            &[
                                (0.0, (pal.accent.0, pal.accent.1, pal.accent.2, 46)),
                                (1.0, (255, 255, 255, 12)),
                            ],
                        ),
                    );
                    if let Some(bar) = round_rect_path(
                        scene.body_x + 8.0 * scene.scale,
                        scene.body_y + rect.y + 10.0 * scene.scale,
                        3.0 * scene.scale,
                        (rect.h - 20.0 * scene.scale).max(4.0),
                        1.5 * scene.scale,
                    ) {
                        fill(
                            pm,
                            &bar,
                            &solid(pal.accent.0, pal.accent.1, pal.accent.2, 235),
                        );
                    }
                }
            }
        }

        // separators
        for rect in scene.rects {
            if rect.sep_before {
                let y = scene.body_y + rect.y - 4.0 * scene.scale;
                if let Some(p) = round_rect_path(
                    scene.body_x + 10.0 * scene.scale,
                    y,
                    scene.body_w - 20.0 * scene.scale,
                    1.0 * scene.scale,
                    0.5 * scene.scale,
                ) {
                    fill(pm, &p, &solid(255, 255, 255, 24));
                }
            }
        }

        // labels
        let font = 14.0 * scene.scale;
        let text_x = scene.body_x + 20.0 * scene.scale;
        for (i, item) in scene.items.iter().enumerate() {
            let Some(rect) = scene.rects.get(i) else { continue };
            let cy = scene.body_y + rect.y + rect.h / 2.0;
            let opacity = if item.disabled { 0.55 } else { 1.0 };
            if let Some(mask) = self.text.mask(&item.label, font, 500) {
                let top = cy - mask.h as f32 / 2.0;
                draw_text(
                    pm,
                    mask,
                    text_x,
                    top,
                    (238, 242, 255),
                    0.96 * opacity,
                );
            }
            if item.checked {
                let cx = scene.body_x + scene.body_w - 22.0 * scene.scale;
                let cy2 = cy;
                let mut pb = PathBuilder::new();
                pb.move_to(cx - 4.0 * scene.scale, cy2);
                pb.line_to(cx - 1.0 * scene.scale, cy2 + 3.5 * scene.scale);
                pb.line_to(cx + 5.0 * scene.scale, cy2 - 4.0 * scene.scale);
                if let Some(p) = pb.finish() {
                    stroke(
                        pm,
                        &p,
                        &solid(pal.accent.0, pal.accent.1, pal.accent.2, 240),
                        2.0 * scene.scale,
                    );
                }
            }
        }
    }
}

fn bounce_offset(bounce: f32, icon: f32) -> f32 {
    if bounce >= 1.0 {
        return 0.0;
    }
    let t = bounce.clamp(0.0, 1.0);
    -(icon * 0.42 * (t * std::f32::consts::PI * 2.6).sin().abs() * (1.0 - t))
}

impl Layout {
    fn clone_for_inset(&self, inset: f32) -> Layout {
        Layout {
            scale: self.scale,
            icon: self.icon,
            gap: self.gap,
            pad_x: self.pad_x,
            pad_y: self.pad_y,
            dot_h: self.dot_h,
            panel_w: self.panel_w,
            panel_h: self.panel_h,
            win_w: self.win_w,
            win_h: self.win_h,
            panel_x: self.panel_x,
            panel_top: self.panel_top + inset,
            max_mag: self.max_mag,
            centers: self.centers.clone(),
            plus_center: self.plus_center,
            tooltip_h: self.tooltip_h,
            monitor_h: self.monitor_h,
            bottom_pad: self.bottom_pad,
            icon_bottom: self.icon_bottom,
            dot_y: self.dot_y,
        }
    }
}

fn draw_plus_tile(
    pm: &mut Pixmap,
    l: &Layout,
    mag: f32,
    hover: bool,
    pressed: bool,
    accent: (u8, u8, u8),
    _text: &mut TextEngine,
) {
    let mut size = l.icon * mag.clamp(1.0, l.max_mag);
    if pressed {
        size *= 0.93;
    }
    let x = l.plus_center - size / 2.0;
    let y = l.icon_bottom - size + if pressed { 2.0 * l.scale } else { 0.0 };
    let radius = size * 0.3;
    let Some(p) = round_rect_path(x, y, size, size, radius) else {
        return;
    };
    let base_alpha = if hover { 96 } else { 58 };
    fill(
        pm,
        &p,
        &linear(
            x,
            y,
            x,
            y + size,
            &[
                (0.0, (255, 255, 255, base_alpha)),
                (1.0, (255, 255, 255, 14)),
            ],
        ),
    );
    let mut wash = linear(
        x,
        y,
        x + size,
        y + size,
        &[
            (0.0, (accent.0, accent.1, accent.2, 70)),
            (1.0, (123, 92, 255, 50)),
        ],
    );
    wash.blend_mode = BlendMode::Screen;
    fill(pm, &p, &wash);
    stroke(pm, &p, &solid(255, 255, 255, if hover { 190 } else { 120 }), 1.3 * l.scale);

    let arm = size * 0.2;
    let thick = size * 0.085;
    let cx = x + size / 2.0;
    let cy = y + size / 2.0;
    if let Some(h) = round_rect_path(cx - arm, cy - thick / 2.0, arm * 2.0, thick, thick / 2.0) {
        fill(pm, &h, &solid(246, 250, 255, 235));
    }
    if let Some(v) = round_rect_path(cx - thick / 2.0, cy - arm, thick, arm * 2.0, thick / 2.0) {
        fill(pm, &v, &solid(246, 250, 255, 235));
    }
    if hover {
        if let Some(glow) = round_rect_path(x - 2.0, y - 2.0, size + 4.0, size + 4.0, radius + 2.0) {
            stroke(pm, &glow, &solid(accent.0, accent.1, accent.2, 120), 1.4 * l.scale);
        }
    }
}

fn draw_letter_tile(
    pm: &mut Pixmap,
    text: &mut TextEngine,
    name: &str,
    x: f32,
    y: f32,
    size: f32,
    accent: (u8, u8, u8),
) {
    let Some(p) = round_rect_path(x + size * 0.04, y + size * 0.04, size * 0.92, size * 0.92, size * 0.24) else {
        return;
    };
    fill(
        pm,
        &p,
        &linear(
            x,
            y,
            x + size,
            y + size,
            &[
                (0.0, (accent.0, accent.1, accent.2, 235)),
                (1.0, (70, 60, 160, 235)),
            ],
        ),
    );
    stroke(pm, &p, &solid(255, 255, 255, 70), 1.2);
    let letter = name
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string());
    let font = size * 0.46;
    if let Some(mask) = text.mask(&letter, font, 600) {
        let tw = mask.w as f32;
        let th = mask.h as f32;
        draw_text(
            pm,
            mask,
            x + size / 2.0 - tw / 2.0,
            y + size / 2.0 - th / 2.0,
            (255, 255, 255),
            0.92,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_tooltip_at(
    pm: &mut Pixmap,
    text: &mut TextEngine,
    l: &Layout,
    cx: f32,
    icon_top: f32,
    label: &str,
    alpha: f32,
    pal: &Palette,
) {
    let font = 13.0 * l.scale;
    let Some(mask) = text.mask(label, font, 500) else {
        return;
    };
    let text_w = mask.w as f32;
    let text_h = mask.h as f32;
    let pad_x = 16.0 * l.scale;
    let w = text_w + pad_x * 2.0;
    let h = 30.0 * l.scale;

    let mut x = cx - w / 2.0;
    let min_x = 4.0 * l.scale;
    let max_x = pm.width() as f32 - w - 4.0 * l.scale;
    x = x.clamp(min_x, max_x.max(min_x));
    let mut y = icon_top - h - 8.0 * l.scale;
    if y < 2.0 * l.scale {
        y = 2.0 * l.scale;
    }

    let Some(path) = round_rect_path(x, y, w, h, h / 2.0) else {
        return;
    };
    let fill_paint = linear(
        x,
        y,
        x,
        y + h,
        &[
            (0.0, (40, 36, 66, (226.0 * alpha) as u8)),
            (0.55, (22, 20, 42, (232.0 * alpha) as u8)),
            (1.0, (12, 12, 26, (240.0 * alpha) as u8)),
        ],
    );
    fill(pm, &path, &fill_paint);
    let sheen = linear(
        x,
        y,
        x,
        y + h * 0.5,
        &[
            (0.0, (255, 255, 255, (34.0 * alpha) as u8)),
            (1.0, (255, 255, 255, 0)),
        ],
    );
    fill(pm, &path, &sheen);
    stroke(
        pm,
        &path,
        &solid(255, 255, 255, (110.0 * alpha) as u8),
        1.2 * l.scale,
    );
    if let Some(glow) = round_rect_path(x + 1.0, y + 1.0, w - 2.0, h - 2.0, h / 2.0) {
        stroke(
            pm,
            &glow,
            &solid(pal.blob1.0, pal.blob1.1, pal.blob1.2, (55.0 * alpha) as u8),
            1.0,
        );
    }
    draw_text(
        pm,
        &mask,
        x + w / 2.0 - text_w / 2.0,
        y + h / 2.0 - text_h / 2.0,
        (242, 246, 255),
        0.98 * alpha,
    );
}

fn usage_color(pct: f32) -> (u8, u8, u8) {
    if pct < 50.0 {
        (86, 222, 162)
    } else if pct < 80.0 {
        (255, 198, 92)
    } else {
        (255, 96, 112)
    }
}

/// Two floating glass bubbles above the dock: CPU and RAM, tinted by load.
fn format_bytes(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1024.0 {
        format!("{:.1}G", mb / 1024.0)
    } else {
        format!("{:.0}M", mb)
    }
}

fn draw_app_usage_bubbles(
    pm: &mut Pixmap,
    l: &Layout,
    text: &mut TextEngine,
    cx: f32,
    mem: u64,
    cpu: f32,
    mem_pct: f32,
) {
    let scale = l.scale;
    let h = l.monitor_h.max(12.0);
    let font = 11.5 * scale;
    let gap = 6.0 * scale;
    let y = l.panel_top - h - 5.0 * scale;
    let items = [
        (format!("内存 {}", format_bytes(mem)), usage_color(mem_pct)),
        (format!("CPU {:.1}%", cpu), usage_color(cpu)),
    ];
    let mut labels: Vec<(String, (u8, u8, u8))> = Vec::new();
    let mut widths: Vec<f32> = Vec::new();
    for (label, color) in items {
        if let Some(mask) = text.mask(&label, font, 600) {
            widths.push(mask.w as f32 + 8.0 * scale);
            labels.push((label, color));
        }
    }
    if labels.is_empty() {
        return;
    }
    let total: f32 = widths.iter().sum::<f32>() + gap * (labels.len() as f32 - 1.0);
    let min_x = l.panel_x + 4.0 * scale;
    let max_x = (l.panel_x + l.panel_w - total - 4.0 * scale).max(min_x);
    let mut x = (cx - total / 2.0).clamp(min_x, max_x);
    for ((label, color), bw) in labels.iter().zip(widths.iter()) {
        let bw = *bw;
        let Some(mask) = text.mask(label, font, 600) else {
            continue;
        };
        let Some(path) = round_rect_path(x, y, bw, h, h / 2.0) else {
            continue;
        };
        fill(
            pm,
            &path,
            &linear(
                x,
                y,
                x,
                y + h,
                &[(0.0, (20, 18, 38, 232)), (1.0, (10, 10, 24, 240))],
            ),
        );
        let glow = radial(
            x + bw / 2.0,
            y + h / 2.0,
            bw * 0.8,
            &[
                (0.0, (color.0, color.1, color.2, 40)),
                (1.0, (color.0, color.1, color.2, 0)),
            ],
        );
        fill(pm, &path, &glow);
        stroke(
            pm,
            &path,
            &solid(color.0, color.1, color.2, 190),
            1.1 * scale,
        );
        draw_text(
            pm,
            mask,
            x + (bw - mask.w as f32) / 2.0,
            y + (h - mask.h as f32) / 2.0,
            (236, 242, 255),
            0.96,
        );
        x += bw + gap;
    }
}

fn draw_monitor_bubbles(
    pm: &mut Pixmap,
    l: &Layout,
    text: &mut TextEngine,
    cpu: f32,
    mem: f32,
    history: &VecDeque<(f32, f32)>,
) {
    if l.monitor_h <= 0.5 {
        return;
    }
    let scale = l.scale;
    let font = 11.5 * scale;
    let h = l.monitor_h.max(12.0);
    let y = l.panel_top - h - 5.0 * scale;
    let graph_w = 28.0 * scale;
    let mut right = l.panel_x + l.panel_w;

    // Draw right to left: RAM first, then CPU.
    for (label, pct, memory) in [("内存", mem, true), ("CPU", cpu, false)] {
        let label_text = format!("{} {:.0}%", label, pct);
        let Some(mask) = text.mask(&label_text, font, 600) else {
            continue;
        };
        let tw = mask.w as f32;
        let bw = tw + 8.0 * scale + graph_w;
        let x = right - bw;
        let Some(path) = round_rect_path(x, y, bw, h, h / 2.0) else {
            continue;
        };
        let color = usage_color(pct);
        fill(
            pm,
            &path,
            &linear(
                x,
                y,
                x,
                y + h,
                &[(0.0, (20, 18, 38, 232)), (1.0, (10, 10, 24, 240))],
            ),
        );
        let glow = radial(
            x + bw / 2.0,
            y + h / 2.0,
            bw * 0.8,
            &[
                (0.0, (color.0, color.1, color.2, 40)),
                (1.0, (color.0, color.1, color.2, 0)),
            ],
        );
        fill(pm, &path, &glow);
        stroke(
            pm,
            &path,
            &solid(color.0, color.1, color.2, 190),
            1.1 * scale,
        );
        draw_text(
            pm,
            &mask,
            x + 4.0 * scale,
            y + (h - mask.h as f32) / 2.0,
            (236, 242, 255),
            0.96,
        );

        // Tiny history sparkline (last 26 samples).
        let values: Vec<f32> = history
            .iter()
            .rev()
            .take(26)
            .map(|(c, m)| if memory { *m } else { *c })
            .collect();
        if values.len() >= 2 {
            let gx0 = x + tw + 6.0 * scale;
            let gy0 = y + 4.0 * scale;
            let gh = h - 8.0 * scale;
            let gw = (x + bw - 3.0 * scale - gx0).max(1.0);
            let mut pb = PathBuilder::new();
            let n = values.len();
            for (i, v) in values.iter().rev().enumerate() {
                let px = gx0 + gw * i as f32 / (n - 1) as f32;
                let py = gy0 + gh * (1.0 - (v / 100.0).clamp(0.0, 1.0));
                if i == 0 {
                    pb.move_to(px, py);
                } else {
                    pb.line_to(px, py);
                }
            }
            if let Some(spark) = pb.finish() {
                stroke(
                    pm,
                    &spark,
                    &solid(color.0, color.1, color.2, 235),
                    1.3 * scale,
                );
            }
        }
        right = x - 6.0 * scale;
    }
}

// ---------------------------------------------------------------------------
// Menu scene
// ---------------------------------------------------------------------------

pub struct MenuItemVisual {
    pub label: String,
    pub checked: bool,
    pub disabled: bool,
}

pub struct MenuItemRect {
    pub y: f32,
    pub h: f32,
    pub sep_before: bool,
}

pub struct MenuScene<'a> {
    pub items: &'a [MenuItemVisual],
    pub rects: &'a [MenuItemRect],
    pub body_x: f32,
    pub body_y: f32,
    pub body_w: f32,
    pub body_h: f32,
    pub hover: Option<usize>,
    pub backdrop: Option<&'a Backdrop>,
    pub scale: f32,
    pub theme: &'a str,
}

