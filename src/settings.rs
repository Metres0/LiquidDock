//! Glass settings panel.
//!
//! A separate layered popup (same rendering primitives as the dock) with
//! +/- steppers and toggles.  Changes are posted to the owner window, which
//! applies and saves them immediately; this window never owns the config.

use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, Path, PathBuilder,
    Pixmap, Point, Stroke, Transform,
};

use crate::config::Config;
use crate::surface::LayeredSurface;
use crate::text::{draw_text, TextEngine};
use crate::util::wide;
use crate::win::*;

pub const WM_SETTINGS_CMD: u32 = WM_APP + 5;

pub const ACT_ICON_MINUS: u32 = 1;
pub const ACT_ICON_PLUS: u32 = 2;
pub const ACT_MAG_MINUS: u32 = 3;
pub const ACT_MAG_PLUS: u32 = 4;
pub const ACT_THEME_PREV: u32 = 5;
pub const ACT_THEME_NEXT: u32 = 6;
pub const ACT_AUTOHIDE: u32 = 7;
pub const ACT_MONITOR: u32 = 8;
pub const ACT_TOOLTIPS: u32 = 9;
pub const ACT_RUNNING: u32 = 10;
pub const ACT_STARTUP: u32 = 11;
pub const ACT_BOTTOM_MINUS: u32 = 12;
pub const ACT_BOTTOM_PLUS: u32 = 13;
pub const ACT_RESET: u32 = 14;
pub const ACT_FOLLOW_MONITOR: u32 = 15;

const CLASS_NAME: &str = "LiquidDockSettingsWnd";

#[derive(Clone)]
pub struct SettingsModel {
    pub icon_size: u32,
    pub magnification: f32,
    pub theme: String,
    pub auto_hide: bool,
    pub show_monitor: bool,
    pub show_tooltips: bool,
    pub show_running: bool,
    pub start_with_windows: bool,
    pub bottom_margin: u32,
    pub follow_cursor_monitor: bool,
}

impl From<&Config> for SettingsModel {
    fn from(cfg: &Config) -> Self {
        Self {
            icon_size: cfg.icon_size,
            magnification: cfg.magnification,
            theme: cfg.theme.clone(),
            auto_hide: cfg.auto_hide,
            show_monitor: cfg.show_monitor,
            show_tooltips: cfg.show_tooltips,
            show_running: cfg.show_running_indicators,
            start_with_windows: cfg.start_with_windows,
            bottom_margin: cfg.bottom_margin,
            follow_cursor_monitor: cfg.follow_cursor_monitor,
        }
    }
}

fn accent(theme: &str) -> (u8, u8, u8) {
    match theme {
        "sunset" => (255, 186, 150),
        "emerald" => (120, 255, 220),
        "mono" => (236, 241, 255),
        _ => (110, 231, 255),
    }
}

fn theme_label(theme: &str) -> &'static str {
    match theme {
        "sunset" => "日落",
        "emerald" => "翡翠",
        "mono" => "单色",
        _ => "极光",
    }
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

fn solid(r: u8, g: u8, b: u8, a: u8) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(Color::from_rgba8(r, g, b, a));
    p.anti_alias = true;
    p
}

fn linear(x0: f32, y0: f32, x1: f32, y1: f32, stops: &[(f32, (u8, u8, u8, u8))]) -> Paint<'static> {
    let gs: Vec<GradientStop> = stops
        .iter()
        .map(|(p, c)| GradientStop::new(*p, Color::from_rgba8(c.0, c.1, c.2, c.3)))
        .collect();
    let mut paint = Paint::default();
    if let Some(shader) = LinearGradient::new(
        Point::from_xy(x0, y0),
        Point::from_xy(x1, y1),
        gs,
        tiny_skia::SpreadMode::Pad,
        Transform::identity(),
    ) {
        paint.shader = shader;
    }
    paint.anti_alias = true;
    paint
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
struct Hit {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    action: u32,
}

pub struct SettingsWindow {
    pub hwnd: HWND,
    owner: HWND,
    pub open: bool,
    scale: f32,
    model: SettingsModel,
    pixmap: Pixmap,
    surface: Option<LayeredSurface>,
    text: TextEngine,
    hits: Vec<Hit>,
    hover: Option<usize>,
    selected: Option<usize>,
    body: (f32, f32, f32, f32),
    closing: bool,
}

impl SettingsWindow {
    pub fn create() -> Option<Box<Self>> {
        unsafe {
            let hinstance = GetModuleHandleW(std::ptr::null());
            let class = wide(CLASS_NAME);
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(settings_wndproc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: LoadIconW(hinstance, make_int_resource(1)),
                hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: class.as_ptr(),
            };
            let atom = RegisterClassW(&wc);
            if atom == 0 && GetLastError() != 1410 {
                return None;
            }
            let title = wide("LiquidDock 设置");
            let state = Box::new(Self {
                hwnd: std::ptr::null_mut(),
                owner: std::ptr::null_mut(),
                open: false,
                scale: 1.0,
                model: SettingsModel::from(&Config::default()),
                pixmap: Pixmap::new(1, 1)?,
                surface: None,
                text: TextEngine::default(),
                hits: Vec::new(),
                hover: None,
                selected: None,
                body: (0.0, 0.0, 1.0, 1.0),
                closing: false,
            });
            let ptr = Box::into_raw(state);
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                class.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                0,
                0,
                10,
                10,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinstance,
                ptr as *mut std::ffi::c_void,
            );
            if hwnd.is_null() {
                drop(Box::from_raw(ptr));
                return None;
            }
            Some(Box::from_raw(ptr))
        }
    }

    pub fn open(&mut self, owner: HWND, model: SettingsModel, scale: f32) {
        self.owner = owner;
        self.model = model;
        self.scale = scale.max(0.75);
        self.open = true;
        self.closing = false;
        self.hover = None;
        self.selected = None;

        let scale = self.scale;
        let body_w = 500.0 * scale;
        let row_h = 36.0 * scale;
        let header_h = 68.0 * scale;
        let footer_h = 62.0 * scale;
        let pad_bottom = 14.0 * scale;
        let body_h = header_h + row_h * 10.0 + footer_h + pad_bottom;
        let margin = 22.0 * scale;
        let win_w = (body_w + margin * 2.0).ceil() as i32;
        let win_h = (body_h + margin * 2.0).ceil() as i32;
        self.body = (margin, margin, body_w, body_h);

        if self.pixmap.width() != win_w as u32 || self.pixmap.height() != win_h as u32 {
            if let Some(pm) = Pixmap::new(win_w as u32, win_h as u32) {
                self.pixmap = pm;
            }
            self.surface = LayeredSurface::new(win_w as u32, win_h as u32);
        }
        if self.surface.is_none() {
            self.surface = LayeredSurface::new(win_w as u32, win_h as u32);
        }

        let mon = unsafe { MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST) };
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            GetMonitorInfoW(mon, &mut mi);
        }
        let x = mi.rcWork.left + (mi.rcWork.width() - win_w) / 2;
        let y = mi.rcWork.top + (mi.rcWork.height() - win_h) / 2;
        unsafe {
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                x,
                y,
                win_w,
                win_h,
                SWP_NOACTIVATE,
            );
            SetWindowPos(
                owner,
                HWND_NOTOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }

        self.redraw();
        unsafe {
            ShowWindow(self.hwnd, SW_SHOWNA);
            SetForegroundWindow(self.hwnd);
        }
    }

    pub fn refresh(&mut self, model: SettingsModel) {
        self.model = model;
        if self.open {
            self.redraw();
        }
    }

    pub fn close(&mut self) {
        if !self.open || self.closing {
            return;
        }
        self.closing = true;
        self.open = false;
        unsafe {
            ShowWindow(self.hwnd, SW_HIDE);
            if !self.owner.is_null() {
                SetWindowPos(
                    self.owner,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
        self.hover = None;
        self.surface = None;
        if let Some(pm) = Pixmap::new(1, 1) {
            self.pixmap = pm;
        }
        self.text = TextEngine::default();
        self.closing = false;
        crate::perf::trim_working_set();
    }

    fn move_selection(&mut self, delta: isize) {
        let n = 10isize;
        let mut next = self.selected.map(|i| i as isize).unwrap_or(if delta > 0 { -1 } else { n });
        next = (next + delta).clamp(0, n - 1);
        self.selected = Some(next as usize);
        self.redraw();
    }

    fn row_keys(row: usize) -> (u32, u32, u32) {
        match row {
            0 => (ACT_ICON_MINUS, ACT_ICON_PLUS, 0),
            1 => (ACT_MAG_MINUS, ACT_MAG_PLUS, 0),
            2 => (ACT_THEME_PREV, ACT_THEME_NEXT, ACT_THEME_NEXT),
            3 => (ACT_AUTOHIDE, ACT_AUTOHIDE, ACT_AUTOHIDE),
            4 => (ACT_FOLLOW_MONITOR, ACT_FOLLOW_MONITOR, ACT_FOLLOW_MONITOR),
            5 => (ACT_MONITOR, ACT_MONITOR, ACT_MONITOR),
            6 => (ACT_TOOLTIPS, ACT_TOOLTIPS, ACT_TOOLTIPS),
            7 => (ACT_RUNNING, ACT_RUNNING, ACT_RUNNING),
            8 => (ACT_STARTUP, ACT_STARTUP, ACT_STARTUP),
            9 => (ACT_BOTTOM_MINUS, ACT_BOTTOM_PLUS, 0),
            _ => (0, 0, 0),
        }
    }

    fn key_action(&mut self, action: u32) {
        if action != 0 {
            crate::util::post(
                self.owner,
                WM_SETTINGS_CMD,
                action as WPARAM,
                0,
            );
        }
    }

    fn client_cursor(&self) -> (f32, f32) {
        unsafe {
            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            ScreenToClient(self.hwnd, &mut pt);
            (pt.x as f32, pt.y as f32)
        }
    }

    fn redraw(&mut self) {
        let (bx, by, bw, bh) = self.body;
        let s = self.scale;
        let acc = accent(&self.model.theme);
        let mut pm = std::mem::replace(&mut self.pixmap, Pixmap::new(1, 1).unwrap());
        pm.fill(Color::TRANSPARENT);

        // Soft offset shadow + glass body.
        for (dy, alpha) in [(8.0, 26u8), (4.0, 34)] {
            if let Some(p) = round_rect_path(bx, by + dy * s, bw, bh, 24.0 * s) {
                fill(&mut pm, &p, &solid(0, 0, 20, alpha));
            }
        }
        if let Some(p) = round_rect_path(bx, by, bw, bh, 24.0 * s) {
            fill(
                &mut pm,
                &p,
                &linear(
                    bx,
                    by,
                    bx + bw,
                    by + bh,
                    &[
                        (0.0, (32, 27, 62, 246)),
                        (0.5, (18, 17, 40, 248)),
                        (1.0, (10, 11, 26, 250)),
                    ],
                ),
            );
            fill(
                &mut pm,
                &p,
                &linear(
                    bx,
                    by,
                    bx,
                    by + bh * 0.35,
                    &[(0.0, (255, 255, 255, 26)), (1.0, (255, 255, 255, 0))],
                ),
            );
            stroke(&mut pm, &p, &solid(0, 0, 0, 70), 2.0 * s);
            stroke(
                &mut pm,
                &p,
                &linear(
                    bx,
                    by,
                    bx + bw,
                    by + bh,
                    &[
                        (0.0, (255, 255, 255, 180)),
                        (0.45, (acc.0, acc.1, acc.2, 100)),
                        (1.0, (255, 255, 255, 60)),
                    ],
                ),
                1.2 * s,
            );
        }

        let mut hits: Vec<Hit> = Vec::new();
        let control_right = bx + bw - 28.0 * s;
        let mut y = by + 68.0 * s;
        let row_h = 36.0 * s;

        // Title.
        self.draw_text_line(&mut pm, "LiquidDock 设置", bx + 28.0 * s, by + 20.0 * s, 19.0 * s, 600, (242, 246, 255), 1.0);
        self.draw_text_line(&mut pm, "实时生效 · 自动保存", bx + 28.0 * s, by + 45.0 * s, 10.5 * s, 400, (160, 170, 200), 0.95);

        self.row(&mut pm, &mut hits, bx, y, row_h, 0, "图标大小", &format!("{}", self.model.icon_size), true, false);
        y += row_h;
        self.row(&mut pm, &mut hits, bx, y, row_h, 1, "放大倍率", &format!("{:.2}", self.model.magnification), true, false);
        y += row_h;
        self.row(&mut pm, &mut hits, bx, y, row_h, 2, "主题", theme_label(&self.model.theme), false, true);
        y += row_h;
        self.row(&mut pm, &mut hits, bx, y, row_h, 3, "自动隐藏", "", false, false);
        y += row_h;
        self.row(&mut pm, &mut hits, bx, y, row_h, 4, "跟随鼠标屏幕", "", false, false);
        y += row_h;
        self.row(&mut pm, &mut hits, bx, y, row_h, 5, "资源气泡", "", false, false);
        y += row_h;
        self.row(&mut pm, &mut hits, bx, y, row_h, 6, "悬停提示", "", false, false);
        y += row_h;
        self.row(&mut pm, &mut hits, bx, y, row_h, 7, "运行圆点", "", false, false);
        y += row_h;
        self.row(&mut pm, &mut hits, bx, y, row_h, 8, "开机启动", "", false, false);
        y += row_h;
        self.row(&mut pm, &mut hits, bx, y, row_h, 9, "底边距", &format!("{}", self.model.bottom_margin), true, false);

        // Footer buttons.
        let footer_y = by + bh - 54.0 * s;
        let done_w = 92.0 * s;
        let done_h = 32.0 * s;
        let done_x = control_right - done_w;
        let done = (done_x, footer_y, done_w, done_h);
        hits.push(Hit {
            x: done.0,
            y: done.1,
            w: done.2,
            h: done.3,
            action: 0,
        });
        if let Some(p) = round_rect_path(done.0, done.1, done.2, done.3, 10.0 * s) {
            fill(
                &mut pm,
                &p,
                &linear(
                    done.0,
                    done.1,
                    done.0,
                    done.1 + done.3,
                    &[
                        (0.0, (acc.0, acc.1, acc.2, 220)),
                        (1.0, (acc.0, acc.1, acc.2, 150)),
                    ],
                ),
            );
            stroke(&mut pm, &p, &solid(255, 255, 255, 150), 1.0 * s);
        }
        self.draw_text_center(&mut pm, "完成", done.0, done.1, done.2, done.3, 13.0 * s, 600, (12, 16, 28));

        let reset_w = 110.0 * s;
        let reset_x = done_x - 14.0 * s - reset_w;
        let reset = (reset_x, footer_y, reset_w, done_h);
        hits.push(Hit {
            x: reset.0,
            y: reset.1,
            w: reset.2,
            h: reset.3,
            action: ACT_RESET,
        });
        if let Some(p) = round_rect_path(reset.0, reset.1, reset.2, reset.3, 10.0 * s) {
            fill(&mut pm, &p, &solid(255, 255, 255, 20));
            stroke(&mut pm, &p, &solid(255, 255, 255, 90), 1.0 * s);
        }
        self.draw_text_center(&mut pm, "恢复默认", reset.0, reset.1, reset.2, reset.3, 12.5 * s, 500, (230, 236, 255));

        self.hits = hits;
        self.hover = self.hit_at_from_hits(&self.hits);
        self.pixmap = pm;
        if let Some(surface) = &mut self.surface {
            surface.present(self.hwnd, &self.pixmap);
        }
    }

    fn hit_at_from_hits(&self, hits: &[Hit]) -> Option<usize> {
        let (x, y) = self.client_cursor();
        hits.iter().position(|h| x >= h.x && x <= h.x + h.w && y >= h.y && y <= h.y + h.h)
    }

    #[allow(clippy::too_many_arguments)]
    fn row(
        &mut self,
        pm: &mut Pixmap,
        hits: &mut Vec<Hit>,
        bx: f32,
        y: f32,
        row_h: f32,
        row_idx: usize,
        label: &str,
        value: &str,
        numeric: bool,
        theme_row: bool,
    ) {
        let s = self.scale;
        let (_bx0, _by, bw, _bh) = self.body;
        let acc = accent(&self.model.theme);
        let label_x = bx + 28.0 * s;
        let right = bx + bw - 28.0 * s;
        let cy = y + row_h / 2.0;

        if self.selected == Some(row_idx) {
            if let Some(p) = round_rect_path(bx + 14.0 * s, y + 2.0 * s, bw - 28.0 * s, row_h - 4.0 * s, 10.0 * s) {
                fill(pm, &p, &solid(255, 255, 255, 14));
                stroke(pm, &p, &solid(acc.0, acc.1, acc.2, 90), 1.0 * s);
            }
        }

        // separators
        if let Some(p) = round_rect_path(bx + 20.0 * s, y, bw - 40.0 * s, 1.0 * s, 0.5 * s) {
            fill(pm, &p, &solid(255, 255, 255, 18));
        }
        self.draw_text_line(
            pm,
            label,
            label_x,
            cy - 8.0 * s,
            12.5 * s,
            450,
            (225, 231, 250),
            0.96,
        );

        let action_base = match label {
            "图标大小" => ACT_ICON_MINUS,
            "放大倍率" => ACT_MAG_MINUS,
            "主题" => ACT_THEME_PREV,
            "自动隐藏" => ACT_AUTOHIDE,
            "跟随鼠标屏幕" => ACT_FOLLOW_MONITOR,
            "资源气泡" => ACT_MONITOR,
            "悬停提示" => ACT_TOOLTIPS,
            "运行圆点" => ACT_RUNNING,
            "开机启动" => ACT_STARTUP,
            "底边距" => ACT_BOTTOM_MINUS,
            _ => 0,
        };

        if numeric {
            let btn = 28.0 * s;
            let plus_x = right - btn;
            let val_w = 54.0 * s;
            let minus_x = plus_x - val_w - btn;
            hits.push(Hit { x: minus_x, y: cy - btn / 2.0, w: btn, h: btn, action: action_base });
            hits.push(Hit { x: plus_x, y: cy - btn / 2.0, w: btn, h: btn, action: action_base + 1 });
            for (x, sign) in [(minus_x, "-"), (plus_x, "+")] {
                if let Some(p) = round_rect_path(x, cy - btn / 2.0, btn, btn, 8.0 * s) {
                    fill(pm, &p, &solid(255, 255, 255, 18));
                    stroke(pm, &p, &solid(255, 255, 255, 70), 1.0 * s);
                }
                self.draw_text_center(pm, sign, x, cy - btn / 2.0, btn, btn, 14.0 * s, 500, (235, 241, 255));
            }
            self.draw_text_center(
                pm,
                value,
                minus_x + btn,
                cy - 10.0 * s,
                val_w,
                20.0 * s,
                12.0 * s,
                500,
                (205, 214, 240),
            );
            if theme_row {
                let _ = (acc, value);
            }
        } else if theme_row {
            let btn = 28.0 * s;
            let right_btn = right - btn;
            let left_btn = right_btn - 96.0 * s - btn;
            hits.push(Hit { x: left_btn, y: cy - btn / 2.0, w: btn, h: btn, action: action_base });
            hits.push(Hit { x: right_btn, y: cy - btn / 2.0, w: btn, h: btn, action: action_base + 1 });
            for (x, glyph) in [(left_btn, "<"), (right_btn, ">")] {
                if let Some(p) = round_rect_path(x, cy - btn / 2.0, btn, btn, 8.0 * s) {
                    fill(pm, &p, &solid(255, 255, 255, 18));
                    stroke(pm, &p, &solid(255, 255, 255, 70), 1.0 * s);
                }
                self.draw_text_center(pm, glyph, x, cy - btn / 2.0, btn, btn, 13.0 * s, 500, (235, 241, 255));
            }
            self.draw_text_center(
                pm,
                value,
                left_btn + btn,
                cy - 10.0 * s,
                96.0 * s,
                20.0 * s,
                12.0 * s,
                500,
                (205, 214, 240),
            );
        } else {
            let on = match label {
                "自动隐藏" => self.model.auto_hide,
                "跟随鼠标屏幕" => self.model.follow_cursor_monitor,
                "资源气泡" => self.model.show_monitor,
                "悬停提示" => self.model.show_tooltips,
                "运行圆点" => self.model.show_running,
                "开机启动" => self.model.start_with_windows,
                _ => false,
            };
            let pill_w = 46.0 * s;
            let pill_h = 24.0 * s;
            let px = right - pill_w;
            hits.push(Hit { x: px, y: cy - pill_h / 2.0, w: pill_w, h: pill_h, action: action_base });
            if let Some(p) = round_rect_path(px, cy - pill_h / 2.0, pill_w, pill_h, pill_h / 2.0) {
                if on {
                    fill(pm, &p, &solid(acc.0, acc.1, acc.2, 210));
                } else {
                    fill(pm, &p, &solid(20, 20, 38, 220));
                    stroke(pm, &p, &solid(255, 255, 255, 70), 1.0 * s);
                }
            }
            let knob = pill_h - 6.0 * s;
            let kx = if on { px + pill_w - knob - 3.0 * s } else { px + 3.0 * s };
            if let Some(p) = round_rect_path(kx, cy - knob / 2.0, knob, knob, knob / 2.0) {
                fill(pm, &p, &solid(255, 255, 255, 240));
            }
        }
    }

    fn draw_text_line(
        &mut self,
        pm: &mut Pixmap,
        text: &str,
        x: f32,
        y: f32,
        px: f32,
        weight: i32,
        color: (u8, u8, u8),
        opacity: f32,
    ) {
        if let Some(mask) = self.text.mask(text, px, weight) {
            draw_text(pm, mask, x, y, color, opacity);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text_center(
        &mut self,
        pm: &mut Pixmap,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        px: f32,
        weight: i32,
        color: (u8, u8, u8),
    ) {
        if let Some(mask) = self.text.mask(text, px, weight) {
            let tx = x + w / 2.0 - mask.w as f32 / 2.0;
            let ty = y + h / 2.0 - mask.h as f32 / 2.0;
            draw_text(pm, mask, tx, ty, color, 0.98);
        }
    }

    fn handle(&mut self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_MOUSEMOVE => {
                let (x, y) = self.client_cursor();
                let hit = self.hits.iter().position(|h| {
                    x >= h.x && x <= h.x + h.w && y >= h.y && y <= h.y + h.h
                });
                if hit != self.hover {
                    self.hover = hit;
                    self.redraw();
                }
                Some(0)
            }
            WM_LBUTTONUP => {
                let (x, y) = self.client_cursor();
                if let Some(hit) = self.hits.iter().find(|h| {
                    x >= h.x && x <= h.x + h.w && y >= h.y && y <= h.y + h.h
                }) {
                    if hit.action == 0 {
                        self.close();
                    } else {
                        let _ = (wparam, lparam);
                        crate::util::post(
                            self.owner,
                            WM_SETTINGS_CMD,
                            hit.action as WPARAM,
                            0,
                        );
                    }
                }
                Some(0)
            }
            WM_KEYDOWN => {
                match wparam as u32 {
                    0x1B => self.close(),
                    0x26 => self.move_selection(-1),
                    0x28 => self.move_selection(1),
                    0x25 => {
                        if let Some(row) = self.selected {
                            let (left, _, _) = Self::row_keys(row);
                            self.key_action(left);
                        }
                    }
                    0x27 => {
                        if let Some(row) = self.selected {
                            let (_, right, _) = Self::row_keys(row);
                            self.key_action(right);
                        }
                    }
                    0x0D | 0x20 => {
                        if let Some(row) = self.selected {
                            let (left, right, enter) = Self::row_keys(row);
                            self.key_action(if enter != 0 { enter } else if right != left { right } else { left });
                        }
                    }
                    _ => {}
                }
                Some(0)
            }
            WM_CLOSE => {
                self.close();
                Some(0)
            }
            _ => None,
        }
    }
}

unsafe extern "system" fn settings_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = lparam as *const CREATESTRUCTW;
        if !cs.is_null() {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, (*cs).lpCreateParams as isize);
        }
        return 1;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsWindow;
    if !ptr.is_null() {
        let window = &mut *ptr;
        if window.hwnd.is_null() {
            window.hwnd = hwnd;
        }
        if let Some(result) = window.handle(msg, wparam, lparam) {
            return result;
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}
