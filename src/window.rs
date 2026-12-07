//! The dock window: layout, animation, input and commands.

use std::collections::HashSet;
use std::ffi::c_void;
use std::time::Instant;

use tiny_skia::Pixmap;

use crate::config::{self, AppEntry, Config};
use crate::icons;
use crate::menu::{self, MenuItem, MenuWindow};
use crate::perf::Perf;
use crate::settings::{self, SettingsModel, SettingsWindow};
use crate::sysmon::{self, SysMon};
use crate::render::{capture_environment, AppVisual, Backdrop, CaptureRect, Layout, Renderer, Scene};
use crate::surface::LayeredSurface;
use crate::util::{self, wide};
use crate::win::*;

pub const CLASS_NAME: &str = "LiquidDockWnd";
const WINDOW_TITLE: &str = "Liquid Dock";
const TIMER_FRAME: usize = 1;
const TIMER_POLL: usize = 2;
const ICON_SOURCE_LOW: u32 = 128;

pub struct Dock {
    pub hwnd: HWND,
    cfg: Config,
    apps: Vec<AppVisual>,
    layout: Layout,
    renderer: Renderer,
    pixmap: Pixmap,
    surface: Option<LayeredSurface>,
    dpi: u32,
    menu: Box<MenuWindow>,
    settings: Option<Box<SettingsWindow>>,

    cursor: (f32, f32),
    mouse_inside: bool,
    pointer_active: bool,
    hover_app: Option<usize>,
    hover_plus: bool,
    mags: Vec<f32>,
    plus_mag: f32,
    tooltip_alpha: f32,

    hide_t: f32,
    hide_target: f32,
    normal_x: i32,
    normal_y: i32,
    hidden_y: i32,
    cur_y: i32,
    work: RECT,
    monitor_rect: RECT,
    monitor_handle: HMONITOR,
    monitor_pending: Option<HMONITOR>,
    monitor_pending_since: Instant,
    last_monitor_check: Instant,

    backdrop: Option<Backdrop>,
    frame_timer: bool,
    last_tick: Instant,

    pressed_app: Option<usize>,
    pressed_plus: bool,
    dragging: Option<usize>,
    pointer_down_x: i32,

    running_at: Instant,
    shown: bool,
    modal: bool,
    perf: Perf,
    sysmon: SysMon,
    last_sys: Instant,
    last_trim: Instant,
    toast_text: String,
    toast_alpha: f32,
    toast_born: Instant,
    last_removed: Option<(AppEntry, usize)>,
    app_sampler: sysmon::AppSampler,
    app_usage: Option<(String, u64, f32, f32)>,
    last_app_sample: Instant,
    fullscreen_hidden: bool,
    last_fs_check: Instant,
}

fn theme_label(theme: &str) -> &'static str {
    match theme {
        "sunset" => "日落",
        "emerald" => "翡翠",
        "mono" => "单色",
        _ => "极光",
    }
}

fn next_theme(theme: &str) -> &'static str {
    match theme {
        "aurora" => "sunset",
        "sunset" => "emerald",
        "emerald" => "mono",
        _ => "aurora",
    }
}

fn icon_source_size(layout: &Layout) -> u32 {
    let need = (layout.icon * layout.max_mag * 1.15).ceil() as u32;
    if need > 192 {
        256
    } else if need > 128 {
        192
    } else {
        ICON_SOURCE_LOW
    }
}

fn build_apps(cfg: &Config) -> Vec<AppVisual> {
    cfg.apps
        .iter()
        .map(|entry| {
            let match_path = if entry.path.to_lowercase().ends_with(".lnk") {
                icons::resolve_lnk(&entry.path).unwrap_or_else(|| entry.path.clone())
            } else {
                entry.path.clone()
            };
            AppVisual {
                name: entry.display_name(),
                icon: icons::load_icon(&entry.path, ICON_SOURCE_LOW),
                running: false,
                bounce: 1.0,
                match_name: util::file_name(&match_path).to_lowercase(),
            }
        })
        .collect()
}

impl Dock {
    pub fn create(mut cfg: Config) -> Option<Box<Dock>> {
        cfg.normalize();
        let apps = build_apps(&cfg);
        let layout = Layout::compute(&cfg, apps.len(), 96);
        let pixmap = Pixmap::new(layout.win_w.max(1), layout.win_h.max(1))?;
        let menu = MenuWindow::create()?;

        unsafe {
            let hinstance = GetModuleHandleW(std::ptr::null());
            let class = wide(CLASS_NAME);
            let title = wide(WINDOW_TITLE);
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(wndproc),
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

            let mut dock = Box::new(Dock {
                hwnd: std::ptr::null_mut(),
                cfg,
                apps,
                layout,
                renderer: Renderer::new(),
                pixmap,
                surface: None,
                dpi: 96,
                menu,
                settings: None,
                cursor: (0.0, 0.0),
                mouse_inside: false,
                pointer_active: false,
                hover_app: None,
                hover_plus: false,
                mags: Vec::new(),
                plus_mag: 1.0,
                tooltip_alpha: 0.0,
                hide_t: 0.0,
                hide_target: 0.0,
                normal_x: 0,
                normal_y: 0,
                hidden_y: 0,
                cur_y: 0,
                work: RECT::default(),
                monitor_rect: RECT::default(),
                monitor_handle: std::ptr::null_mut(),
                monitor_pending: None,
                monitor_pending_since: Instant::now(),
                last_monitor_check: Instant::now(),
                backdrop: None,
                frame_timer: false,
                last_tick: Instant::now(),
                pressed_app: None,
                pressed_plus: false,
                dragging: None,
                pointer_down_x: 0,
                running_at: Instant::now(),
                shown: false,
                modal: false,
                perf: Perf::new(),
                sysmon: SysMon::new(),
                last_sys: Instant::now(),
                last_trim: Instant::now(),
                toast_text: String::new(),
                toast_alpha: 0.0,
                toast_born: Instant::now(),
                last_removed: None,
                app_sampler: sysmon::AppSampler::default(),
                app_usage: None,
                last_app_sample: Instant::now(),
                fullscreen_hidden: false,
                last_fs_check: Instant::now(),
            });

            let ptr = &mut *dock as *mut Dock as *mut c_void;
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                -2000,
                -2000,
                dock.layout.win_w as i32,
                dock.layout.win_h as i32,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinstance,
                ptr,
            );
            if hwnd.is_null() {
                return None;
            }
            dock.hwnd = hwnd;
            let dpi = GetDpiForWindow(hwnd);
            dock.dpi = if dpi == 0 { 96 } else { dpi };

            dock.rebuild(dock.dpi > 96);
            dock.update_timers();
            dock.position_now();
            dock.refresh_backdrop();
            dock.render();
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            dock.shown = true;
            crate::perf::trim_working_set();
            Some(dock)
        }
    }

    // -----------------------------------------------------------------
    // Layout / placement
    // -----------------------------------------------------------------

    fn rebuild(&mut self, reload_icons: bool) {
        // Keep the dock usable when many apps are added: if the computed bar
        // would exceed the monitor width, shrink the effective icon size
        // without touching the user's configuration.
        let max_w = unsafe {
            let mon = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(mon, &mut mi) != 0 && mi.rcWork.width() > 0 {
                mi.rcWork.width()
            } else {
                GetSystemMetrics(SM_CXSCREEN)
            }
        } as f32;
        let mut effective = self.cfg.clone();
        self.layout = loop {
            let layout = Layout::compute(&effective, self.apps.len(), self.dpi);
            if layout.win_w as f32 <= max_w - 48.0 || effective.icon_size <= 26 {
                break layout;
            }
            effective.icon_size = effective.icon_size.saturating_sub(4).max(26);
        };

        let w = self.layout.win_w;
        let h = self.layout.win_h;
        if self.pixmap.width() != w || self.pixmap.height() != h {
            if let Some(pm) = Pixmap::new(w, h) {
                self.pixmap = pm;
            }
            self.surface = LayeredSurface::new(w, h);
        }
        if self.surface.is_none() {
            self.surface = LayeredSurface::new(w, h);
        }
        self.mags = vec![1.0; self.apps.len()];
        self.plus_mag = 1.0;
        for app in &mut self.apps {
            app.bounce = 1.0;
        }
        if reload_icons {
            let size = icon_source_size(&self.layout);
            for (app, entry) in self.apps.iter_mut().zip(self.cfg.apps.iter()) {
                app.icon = icons::load_icon(&entry.path, size);
            }
        }
        self.compute_positions();
    }

    fn compute_positions(&mut self) {
        let mon = unsafe {
            if self.cfg.follow_cursor_monitor {
                let mut pt = POINT::default();
                GetCursorPos(&mut pt);
                let by_cursor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
                if by_cursor.is_null() {
                    MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST)
                } else {
                    by_cursor
                }
            } else {
                MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST)
            }
        };
        if mon.is_null() {
            return;
        }
        self.monitor_handle = mon;
        unsafe {
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(mon, &mut mi) == 0 {
                let screen_w = GetSystemMetrics(SM_CXSCREEN);
                let screen_h = GetSystemMetrics(SM_CYSCREEN);
                mi.rcWork = RECT {
                    left: 0,
                    top: 0,
                    right: screen_w,
                    bottom: screen_h,
                };
                mi.rcMonitor = mi.rcWork;
            }
            self.work = mi.rcWork;
            self.monitor_rect = mi.rcMonitor;
        }
        let l = &self.layout;
        let margin = (self.cfg.bottom_margin as f32 * l.scale).round() as i32;
        self.normal_x = self.work.left + (self.work.width() - l.win_w as i32) / 2;
        self.normal_y = self.work.bottom - margin - (l.win_h as i32 - l.bottom_pad as i32);
        self.hidden_y = self.monitor_rect.bottom - 3 - l.panel_top as i32;
        let y = self.current_y();
        self.cur_y = y;
        unsafe {
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                self.normal_x,
                y,
                l.win_w as i32,
                l.win_h as i32,
                SWP_NOACTIVATE,
            );
        }
    }

    fn current_y(&self) -> i32 {
        (self.normal_y as f32 + (self.hidden_y - self.normal_y) as f32 * self.hide_t).round() as i32
    }

    fn position_now(&mut self) {
        let y = self.current_y();
        self.cur_y = y;
        let settings_open = self.settings.as_ref().map(|s| s.open).unwrap_or(false);
        let insert_after = if self.menu.is_open() || settings_open {
            HWND_NOTOPMOST
        } else {
            HWND_TOPMOST
        };
        unsafe {
            SetWindowPos(
                self.hwnd,
                insert_after,
                self.normal_x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    fn update_timers(&mut self) {
        let poll = if self.cfg.auto_hide { 60 } else { 140 };
        unsafe {
            SetTimer(self.hwnd, TIMER_POLL, poll, std::ptr::null_mut());
        }
    }

    fn ensure_frame_timer(&mut self) {
        if !self.frame_timer {
            unsafe {
                SetTimer(self.hwnd, TIMER_FRAME, 16, std::ptr::null_mut());
            }
            self.frame_timer = true;
            self.last_tick = Instant::now();
        }
    }

    fn stop_frame_timer(&mut self) {
        if self.frame_timer {
            unsafe {
                KillTimer(self.hwnd, TIMER_FRAME);
            }
            self.frame_timer = false;
        }
    }

    fn show_toast(&mut self, text: &str) {
        self.toast_text = text.chars().take(72).collect();
        self.toast_alpha = 0.0;
        self.toast_born = Instant::now();
        self.ensure_frame_timer();
    }

    // -----------------------------------------------------------------
    // Background sampling
    // -----------------------------------------------------------------

    fn refresh_backdrop(&mut self) {
        if !self.cfg.live_blur || self.hide_t > 0.02 {
            self.backdrop = None;
            return;
        }
        let l = &self.layout;
        let scale = l.scale;
        let target_w = (l.panel_w.round() as i32).max(8);
        let vertical_margin = 20.0 * scale;
        let target_h = (l.panel_h + vertical_margin * 2.0).round().max(8.0) as i32;

        let mut wr = RECT::default();
        unsafe {
            GetWindowRect(self.hwnd, &mut wr);
        }
        let mon = self.monitor_rect;

        // 1. Milky strip from above the dock (its own window is transparent
        //    there, so nothing of the dock is photographed).
        let mut sx = wr.left + l.panel_x.round() as i32;
        let mut sy = wr.top - target_h - 8;
        let mut sw = target_w;
        let mut sh = target_h;
        if sx < mon.left {
            sx = mon.left;
        }
        if sx + sw > mon.right {
            sw = mon.right - sx;
        }
        if sy < mon.top {
            sy = mon.top;
        }
        if sy + sh > mon.bottom {
            sh = mon.bottom - sy;
        }
        if sw < 8 || sh < 8 {
            self.backdrop = None;
            return;
        }

        // 2. Side strips at the dock's own height give the glass its darker,
        //    colourful edges.
        let side_screen_w = (170.0 * scale).round().max(32.0) as i32;
        let side_y = wr.top + (l.panel_top - vertical_margin).round() as i32;
        let mut left_rect = CaptureRect {
            x: wr.left - side_screen_w - 6,
            y: side_y,
            w: side_screen_w as u32,
            h: target_h as u32,
        };
        if left_rect.x < mon.left {
            let cut = mon.left - left_rect.x;
            left_rect.x = mon.left;
            left_rect.w = left_rect.w.saturating_sub(cut.max(0) as u32);
        }
        let mut right_rect = CaptureRect {
            x: wr.right + 6,
            y: side_y,
            w: side_screen_w as u32,
            h: target_h as u32,
        };
        if right_rect.x + right_rect.w as i32 > mon.right {
            right_rect.w = (mon.right - right_rect.x).max(0) as u32;
        }
        if left_rect.w < 12 || left_rect.y < mon.top {
            left_rect.w = 0;
        }
        if right_rect.w < 12 || right_rect.y < mon.top {
            right_rect.w = 0;
        }

        let bd = capture_environment(
            &[self.hwnd],
            CaptureRect {
                x: sx,
                y: sy,
                w: sw as u32,
                h: sh as u32,
            },
            (left_rect.w > 0).then_some(left_rect),
            (right_rect.w > 0).then_some(right_rect),
            target_w as u32,
            target_h as u32,
        );
        if let Some(mut bd) = bd {
            bd.origin_x = l.panel_x;
            bd.origin_y = l.panel_top - vertical_margin;
            self.backdrop = Some(bd);
        } else {
            self.backdrop = None;
        }
    }

    // -----------------------------------------------------------------
    // Rendering
    // -----------------------------------------------------------------

    fn render(&mut self) {
        if self.fullscreen_hidden {
            return;
        }
        if self.surface.is_none() {
            self.surface = LayeredSurface::new(self.layout.win_w, self.layout.win_h);
        }
        let tooltip = if self.tooltip_alpha > 0.01
            && self.cfg.show_tooltips
            && self.toast_text.is_empty()
        {
            if let Some(i) = self.hover_app {
                Some((
                    self.apps.get(i).map(|a| a.name.as_str()).unwrap_or_default(),
                    self.tooltip_alpha,
                ))
            } else if self.hover_plus {
                Some(("添加应用", self.tooltip_alpha))
            } else {
                None
            }
        } else {
            None
        };
        let toast = if !self.toast_text.is_empty() && self.toast_alpha > 0.01 {
            Some((self.toast_text.as_str(), self.toast_alpha))
        } else {
            None
        };
        let app_usage = self.hover_app.and_then(|i| {
            let name = self.apps.get(i)?.match_name.as_str();
            self.app_usage
                .as_ref()
                .filter(|u| u.0 == name)
                .map(|(_, mem, cpu, pct)| (*mem, *cpu, *pct))
        });
        // Keep the last frosted sample while sliding; it is refreshed once the
        // dock settles again.
        let backdrop = self.backdrop.as_ref();
        let scene = Scene {
            layout: &self.layout,
            apps: &self.apps,
            mags: &self.mags,
            plus_mag: self.plus_mag,
            hover_app: self.hover_app,
            hover_plus: self.hover_plus,
            backdrop,
            tooltip,
            toast,
            app_usage,
            history: &self.sysmon.history,
            theme: &self.cfg.theme,
            pressed_app: self.pressed_app,
            pressed_plus: self.pressed_plus,
            show_running: self.cfg.show_running_indicators,
            backdrop_rev: self.backdrop.as_ref().map(|b| b.rev).unwrap_or(0),
            sys_cpu: self.sysmon.cpu(),
            sys_mem: self.sysmon.mem(),
        };
        self.renderer.render(&mut self.pixmap, &scene);
        if let Some(surface) = &mut self.surface {
            surface.present(self.hwnd, &self.pixmap);
        }
    }

    // -----------------------------------------------------------------
    // Interaction helpers
    // -----------------------------------------------------------------

    fn client_point(lparam: LPARAM) -> (f32, f32) {
        let x = (lparam & 0xFFFF) as u16 as i16 as i32;
        let y = ((lparam >> 16) & 0xFFFF) as u16 as i16 as i32;
        (x as f32, y as f32)
    }

    fn hit_app(&self, x: f32, y: f32) -> Option<usize> {
        let l = &self.layout;
        if y < l.panel_top - l.icon * 0.75 || y > l.panel_top + l.panel_h + 10.0 {
            return None;
        }
        let mut best: Option<usize> = None;
        let mut best_d = f32::MAX;
        for (i, c) in l.centers.iter().enumerate() {
            let d = (x - c).abs();
            if d <= l.icon * 0.62 && d < best_d {
                best_d = d;
                best = Some(i);
            }
        }
        best
    }

    fn hit_plus(&self, x: f32, y: f32) -> bool {
        let l = &self.layout;
        if y < l.panel_top - l.icon * 0.75 || y > l.panel_top + l.panel_h + 10.0 {
            return false;
        }
        (x - l.plus_center).abs() <= l.icon * 0.62
    }

    fn update_hover_state(&mut self) {
        let (x, y) = self.cursor;
        let l = &self.layout;
        let near_x = x >= l.panel_x - l.icon * 0.6 && x <= l.panel_x + l.panel_w + l.icon * 0.6;
        let near_y = y >= l.panel_top - l.icon * (l.max_mag - 1.0) - 12.0
            && y <= l.panel_top + l.panel_h + 12.0;
        if near_x && near_y {
            self.pointer_active = true;
            self.hover_app = self.hit_app(x, y);
            self.hover_plus = self.hover_app.is_none() && self.hit_plus(x, y);
        } else {
            self.pointer_active = false;
            self.hover_app = None;
            self.hover_plus = false;
        }
    }

    fn track_leave(&self, hwnd: HWND) {
        unsafe {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut tme);
        }
    }

    // -----------------------------------------------------------------
    // Animation
    // -----------------------------------------------------------------

    fn tick(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32().min(0.05);
        self.last_tick = now;
        if dt <= 0.0 {
            return;
        }
        let mut changed = false;

        let active = self.pointer_active && self.mouse_inside;
        let l = &self.layout;
        let sigma = (l.icon * 1.2).max(8.0);
        let max_mag = l.max_mag;
        let k = 1.0 - (-dt * 18.0).exp();
        let mut settled = true;

        let mut targets = vec![1.0f32; self.apps.len()];
        if active {
            for (i, c) in l.centers.iter().enumerate() {
                let d = self.cursor.0 - c;
                let w = (-(d * d) / (2.0 * sigma * sigma)).exp();
                targets[i] = 1.0 + (max_mag - 1.0) * w;
            }
        }
        for i in 0..self.mags.len() {
            let delta = targets[i] - self.mags[i];
            self.mags[i] += delta * k;
            if (self.mags[i] - targets[i]).abs() > 0.002 {
                settled = false;
                changed = true;
            }
        }
        let plus_target = if active { 1.28 } else { 1.0 };
        if (plus_target - self.plus_mag).abs() > 0.002 {
            self.plus_mag += (plus_target - self.plus_mag) * k;
            settled = false;
            changed = true;
        }

        let tooltip_target = if self.cfg.show_tooltips
            && (self.hover_app.is_some() || self.hover_plus)
            && active
            && !self.menu.is_open()
        {
            1.0
        } else {
            0.0
        };
        if (tooltip_target - self.tooltip_alpha).abs() > 0.01 {
            self.tooltip_alpha += (tooltip_target - self.tooltip_alpha) * (1.0 - (-dt * 12.0).exp());
            settled = false;
            changed = true;
        }

        if !self.toast_text.is_empty() {
            let elapsed = self.toast_born.elapsed().as_secs_f32();
            let target = if elapsed < 2.6 { 1.0 } else { 0.0 };
            let old = self.toast_alpha;
            let speed = if target > old { 9.0 } else { 3.2 };
            self.toast_alpha += (target - old) * (1.0 - (-dt * speed).exp());
            if target == 0.0 && self.toast_alpha < 0.01 {
                self.toast_alpha = 0.0;
                self.toast_text.clear();
                changed = true;
            } else if (self.toast_alpha - old).abs() > 0.002 {
                changed = true;
            }
            if !self.toast_text.is_empty() {
                settled = false;
            }
        }

        for app in &mut self.apps {
            if app.bounce < 1.0 {
                app.bounce = (app.bounce + dt / 0.75).min(1.0);
                settled = false;
                changed = true;
            }
        }

        // Auto-hide slide
        if (self.hide_t - self.hide_target).abs() > 0.001 {
            self.hide_t += (self.hide_target - self.hide_t) * (1.0 - (-dt * 14.0).exp());
            if (self.hide_t - self.hide_target).abs() < 0.001 {
                self.hide_t = self.hide_target;
                if self.hide_target == 0.0 {
                    self.refresh_backdrop();
                }
            }
            settled = false;
            changed = true;
        }

        if changed {
            self.position_now();
            self.render();
        }

        if settled {
            self.stop_frame_timer();
            if !self.menu.is_open() && self.last_trim.elapsed().as_secs() > 10 {
                crate::perf::trim_working_set();
                self.last_trim = Instant::now();
            }
        }
    }

    // -----------------------------------------------------------------
    // Actions
    // -----------------------------------------------------------------

    fn launch(&mut self, index: usize) {
        let Some(entry) = self.cfg.apps.get(index) else {
            return;
        };
        let name = entry.display_name();
        if self.apps.get(index).map(|a| a.running).unwrap_or(false) {
            let match_name = self.apps[index].match_name.clone();
            if activate_existing_app(&match_name) {
                self.show_toast(&format!("已切换到：{name}"));
                return;
            }
        }
        let cwd = util::parent_dir(&entry.path);
        util::shell_open(
            &entry.path,
            entry.args.as_deref(),
            cwd.as_deref(),
            self.hwnd,
        );
        if let Some(app) = self.apps.get_mut(index) {
            app.bounce = 0.0;
        }
        self.ensure_frame_timer();
    }

    fn add_app_dialog(&mut self) {
        self.modal = true;
        let temp = std::env::temp_dir().join(format!(
            "LiquidDock-pick-{}.txt",
            std::process::id()
        ));
        let _ = std::fs::write(&temp, b"");

        // The shell file dialog loads shell extensions into the calling
        // process.  Run it in a short-lived helper so the dock stays small.
        unsafe {
            SetWindowPos(
                self.hwnd,
                HWND_NOTOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        let mut spawned = false;
        if let Ok(exe) = std::env::current_exe() {
            match std::process::Command::new(exe)
                .arg(crate::picker::ARG)
                .arg(&temp)
                .status()
            {
                Ok(_) => spawned = true,
                Err(err) => util::log(&format!("picker spawn failed: {err}")),
            }
        }
        if !spawned {
            // Extremely unlikely: fall back to opening the picker in-process.
            crate::picker::run(&temp.to_string_lossy());
        }
        unsafe {
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        self.modal = false;

        let path = std::fs::read_to_string(&temp)
            .unwrap_or_default()
            .trim()
            .to_string();
        let _ = std::fs::remove_file(&temp);
        if !path.is_empty() {
            self.add_app_path(&path);
        }
        self.ensure_frame_timer();
    }

    fn add_app_path(&mut self, path: &str) -> bool {
        let entry = AppEntry::new(path);
        if self
            .cfg
            .apps
            .iter()
            .any(|a| a.path.eq_ignore_ascii_case(path))
        {
            let name = entry.display_name();
            self.show_toast(&format!("已在 Dock 中：{name}"));
            return false;
        }
        let name = entry.display_name();
        let icon = icons::load_icon(path, icon_source_size(&self.layout));
        let match_path = if path.to_lowercase().ends_with(".lnk") {
            icons::resolve_lnk(path).unwrap_or_else(|| path.to_string())
        } else {
            path.to_string()
        };
        self.cfg.apps.push(entry);
        self.apps.push(AppVisual {
            name: name.clone(),
            icon,
            running: false,
            bounce: 1.0,
            match_name: util::file_name(&match_path).to_lowercase(),
        });
        config::save(&self.cfg);
        self.rebuild(false);
        if let Some(app) = self.apps.last_mut() {
            app.bounce = 0.0;
        }
        self.position_now();
        self.refresh_backdrop();
        self.render();
        self.show_toast(&format!("已添加：{name}"));
        self.ensure_frame_timer();
        true
    }

    fn remove_app(&mut self, index: usize) {
        if index >= self.cfg.apps.len() || index >= self.apps.len() {
            return;
        }
        let removed = self.cfg.apps.remove(index);
        self.apps.remove(index);
        let name = removed.display_name();
        self.last_removed = Some((removed, index));
        config::save(&self.cfg);
        self.rebuild(false);
        self.position_now();
        self.refresh_backdrop();
        self.render();
        self.show_toast(&format!("已移除：{name}（菜单可撤销）"));
        self.ensure_frame_timer();
    }

    fn undo_remove(&mut self) {
        let Some((entry, index)) = self.last_removed.take() else {
            return;
        };
        if self
            .cfg
            .apps
            .iter()
            .any(|a| a.path.eq_ignore_ascii_case(&entry.path))
        {
            return;
        }
        let name = entry.display_name();
        let icon = icons::load_icon(&entry.path, icon_source_size(&self.layout));
        let match_path = if entry.path.to_lowercase().ends_with(".lnk") {
            icons::resolve_lnk(&entry.path).unwrap_or_else(|| entry.path.clone())
        } else {
            entry.path.clone()
        };
        let match_name = util::file_name(&match_path).to_lowercase();
        let pos = index.min(self.cfg.apps.len());
        self.cfg.apps.insert(pos, entry);
        self.apps.insert(
            pos,
            AppVisual {
                name: name.clone(),
                icon,
                running: false,
                bounce: 1.0,
                match_name,
            },
        );
        config::save(&self.cfg);
        self.rebuild(false);
        self.position_now();
        self.refresh_backdrop();
        self.render();
        self.show_toast(&format!("已恢复：{name}"));
        self.ensure_frame_timer();
    }

    fn sort_by_usage(&mut self) {
        let memory = sysmon::process_memory();
        let mut order: Vec<usize> = (0..self.apps.len()).collect();
        order.sort_by_key(|&i| {
            std::cmp::Reverse(
                memory
                    .get(&self.apps[i].match_name)
                    .copied()
                    .unwrap_or(0),
            )
        });
        if order.iter().copied().eq(0..self.apps.len()) {
            return;
        }
        let old_cfg = std::mem::take(&mut self.cfg.apps);
        let mut slots: Vec<Option<AppVisual>> = self.apps.drain(..).map(Some).collect();
        let mut new_cfg = Vec::with_capacity(order.len());
        let mut new_apps = Vec::with_capacity(order.len());
        for &i in &order {
            if let Some(item) = old_cfg.get(i) {
                new_cfg.push(item.clone());
            }
            if let Some(app) = slots.get_mut(i).and_then(|s| s.take()) {
                new_apps.push(app);
            }
        }
        if new_cfg.len() != new_apps.len() {
            // Defensive: never leave the config/app arrays misaligned.
            new_apps.truncate(new_cfg.len());
        }
        self.cfg.apps = new_cfg;
        self.apps = new_apps;
        config::save(&self.cfg);
        self.rebuild(false);
        self.position_now();
        self.refresh_backdrop();
        self.render();
    }

    fn reload_config(&mut self) {
        let mut cfg = config::load_or_create();
        cfg.normalize();
        self.cfg = cfg;
        self.apps = build_apps(&self.cfg);
        self.dpi = unsafe {
            let d = GetDpiForWindow(self.hwnd);
            if d == 0 { 96 } else { d }
        };
        self.rebuild(true);
        self.update_timers();
        self.position_now();
        self.refresh_backdrop();
        self.render();
    }

    fn open_settings(&mut self) {
        if self.settings.is_none() {
            self.settings = SettingsWindow::create();
        }
        let model = SettingsModel::from(&self.cfg);
        if let Some(sw) = &mut self.settings {
            sw.open(self.hwnd, model, self.layout.scale);
        }
        self.hover_app = None;
        self.hover_plus = false;
        self.tooltip_alpha = 0.0;
        self.ensure_frame_timer();
    }

    fn refresh_settings(&mut self) {
        let model = SettingsModel::from(&self.cfg);
        if let Some(sw) = &mut self.settings {
            sw.refresh(model);
        }
    }

    fn apply_settings(&mut self, action: u32) {
        use settings::*;
        match action {
            ACT_ICON_MINUS => self.cfg.icon_size = self.cfg.icon_size.saturating_sub(2).max(32),
            ACT_ICON_PLUS => self.cfg.icon_size = (self.cfg.icon_size + 2).min(72),
            ACT_MAG_MINUS => self.cfg.magnification = (self.cfg.magnification - 0.05).max(1.0),
            ACT_MAG_PLUS => self.cfg.magnification = (self.cfg.magnification + 0.05).min(2.2),
            ACT_THEME_PREV => {
                self.cfg.theme = match self.cfg.theme.as_str() {
                    "aurora" => "mono".to_string(),
                    "mono" => "emerald".to_string(),
                    "emerald" => "sunset".to_string(),
                    _ => "aurora".to_string(),
                };
            }
            ACT_THEME_NEXT => self.cfg.theme = next_theme(&self.cfg.theme).to_string(),
            ACT_AUTOHIDE => self.cfg.auto_hide = !self.cfg.auto_hide,
            ACT_FOLLOW_MONITOR => {
                self.cfg.follow_cursor_monitor = !self.cfg.follow_cursor_monitor
            }
            ACT_MONITOR => self.cfg.show_monitor = !self.cfg.show_monitor,
            ACT_TOOLTIPS => self.cfg.show_tooltips = !self.cfg.show_tooltips,
            ACT_RUNNING => {
                self.cfg.show_running_indicators = !self.cfg.show_running_indicators
            }
            ACT_STARTUP => {
                let want = !self.cfg.start_with_windows;
                let ok = config::set_autostart(want);
                self.cfg.start_with_windows = config::is_autostart_enabled();
                if ok {
                    self.show_toast(if self.cfg.start_with_windows {
                        "已开启开机启动"
                    } else {
                        "已关闭开机启动"
                    });
                } else {
                    self.show_toast("开机启动被系统策略阻止");
                }
            }
            ACT_BOTTOM_MINUS => {
                self.cfg.bottom_margin = self.cfg.bottom_margin.saturating_sub(2)
            }
            ACT_BOTTOM_PLUS => self.cfg.bottom_margin = (self.cfg.bottom_margin + 2).min(60),
            ACT_RESET => {
                self.cfg.icon_size = 46;
                self.cfg.magnification = 1.65;
                self.cfg.auto_hide = false;
                self.cfg.live_blur = true;
                self.cfg.theme = "aurora".to_string();
                self.cfg.show_tooltips = true;
                self.cfg.show_running_indicators = true;
                self.cfg.show_monitor = true;
                self.cfg.bottom_margin = 10;
                self.cfg.follow_cursor_monitor = true;
                self.show_toast("已恢复默认设置");
            }
            _ => {}
        }
        self.cfg.normalize();
        config::save(&self.cfg);
        self.rebuild(false);
        self.update_timers();
        self.position_now();
        self.refresh_backdrop();
        self.render();
        self.refresh_settings();
        self.ensure_frame_timer();
    }

    fn show_menu(&mut self, at: POINT, icon: Option<usize>) {
        let scale = self.layout.scale;
        let theme = self.cfg.theme.clone();
        self.perf.sample();
        let items: Vec<MenuItem> = if let Some(index) = icon {
            vec![
                MenuItem::action(menu::CMD_OPEN_APP, index, "打开"),
                MenuItem::action(menu::CMD_OPEN_LOCATION, index, "打开文件所在位置"),
                MenuItem::action(menu::CMD_REMOVE_APP, index, "从 Dock 移除").sep(),
            ]
        } else {
            let mut items = vec![
                MenuItem {
                    cmd: 0,
                    payload: 0,
                    label: self.perf.label(),
                    checked: false,
                    separator_before: false,
                    disabled: true,
                },
                MenuItem::action(menu::CMD_ADD_APP, 0, "添加应用…").sep(),
                MenuItem::action(
                    menu::CMD_TOGGLE_AUTOHIDE,
                    0,
                    "自动隐藏",
                )
                .checked(self.cfg.auto_hide)
                .sep(),
                MenuItem::action(
                    menu::CMD_TOGGLE_STARTUP,
                    0,
                    "开机启动",
                )
                .checked(self.cfg.start_with_windows),
                MenuItem::action(menu::CMD_TOGGLE_MONITOR, 0, "资源气泡")
                    .checked(self.cfg.show_monitor),
                MenuItem::action(
                    menu::CMD_CYCLE_THEME,
                    0,
                    &format!("切换主题（{}）", theme_label(&self.cfg.theme)),
                )
                .sep(),
                MenuItem::action(menu::CMD_SORT_BY_USAGE, 0, "按内存占用排序"),
                MenuItem::action(menu::CMD_OPEN_CONFIG, 0, "打开配置文件夹").sep(),
                MenuItem::action(menu::CMD_RELOAD, 0, "重新加载配置"),
                MenuItem::action(menu::CMD_OPEN_SETTINGS, 0, "设置…").sep(),
                MenuItem::action(menu::CMD_QUIT, 0, "退出 Dock").sep(),
            ];
            if let Some((entry, _)) = &self.last_removed {
                items.insert(
                    1,
                    MenuItem::action(
                        menu::CMD_UNDO_REMOVE,
                        0,
                        &format!("撤销移除：{}", entry.display_name()),
                    ),
                );
            }
            items
        };
        let hwnd = self.hwnd;
        self.menu.open(hwnd, items, at, scale, &theme, hwnd);
        self.hover_app = None;
        self.hover_plus = false;
        self.tooltip_alpha = 0.0;
        self.ensure_frame_timer();
    }

    fn command(&mut self, cmd: u32, payload: usize) {
        match cmd {
            menu::CMD_ADD_APP => self.add_app_dialog(),
            menu::CMD_REMOVE_APP => self.remove_app(payload),
            menu::CMD_OPEN_LOCATION => {
                if let Some(entry) = self.cfg.apps.get(payload) {
                    util::reveal_in_explorer(&entry.path);
                }
            }
            menu::CMD_TOGGLE_AUTOHIDE => {
                self.cfg.auto_hide = !self.cfg.auto_hide;
                if !self.cfg.auto_hide {
                    self.hide_target = 0.0;
                    self.hide_t = 0.0;
                    self.position_now();
                }
                config::save(&self.cfg);
                self.update_timers();
                self.ensure_frame_timer();
            }
            menu::CMD_TOGGLE_STARTUP => {
                let want = !self.cfg.start_with_windows;
                let ok = config::set_autostart(want);
                self.cfg.start_with_windows = config::is_autostart_enabled();
                config::save(&self.cfg);
                let msg = if ok {
                    if self.cfg.start_with_windows {
                        "已开启开机启动"
                    } else {
                        "已关闭开机启动"
                    }
                } else {
                    "开机启动被系统策略阻止"
                };
                if !ok {
                    util::log("autostart: change was blocked by policy");
                }
                self.show_toast(msg);
            }
            menu::CMD_UNDO_REMOVE => self.undo_remove(),
            menu::CMD_TOGGLE_MONITOR => {
                self.cfg.show_monitor = !self.cfg.show_monitor;
                config::save(&self.cfg);
                self.rebuild(false);
                self.position_now();
                self.refresh_backdrop();
                self.render();
                self.ensure_frame_timer();
            }
            menu::CMD_SORT_BY_USAGE => self.sort_by_usage(),
            menu::CMD_OPEN_SETTINGS => self.open_settings(),
            menu::CMD_OPEN_CONFIG => config::open_config_dir(),
            menu::CMD_RELOAD => self.reload_config(),
            menu::CMD_QUIT => unsafe {
                DestroyWindow(self.hwnd);
            },
            menu::CMD_OPEN_APP => self.launch(payload),
            menu::CMD_CYCLE_THEME => {
                self.cfg.theme = next_theme(&self.cfg.theme).to_string();
                config::save(&self.cfg);
                self.render();
            }
            _ => {}
        }
        self.update_hover_state();
        self.ensure_frame_timer();
    }

    // -----------------------------------------------------------------
    // Timers
    // -----------------------------------------------------------------

    fn maybe_follow_monitor(&mut self) {
        let settings_open = self.settings.as_ref().map(|s| s.open).unwrap_or(false);
        if !self.cfg.follow_cursor_monitor
            || self.mouse_inside
            || self.menu.is_open()
            || settings_open
            || self.dragging.is_some()
            || self.hide_t > 0.001
        {
            self.monitor_pending = None;
            return;
        }
        if self.last_monitor_check.elapsed().as_millis() < 350 {
            return;
        }
        self.last_monitor_check = Instant::now();
        let mut pt = POINT::default();
        unsafe {
            GetCursorPos(&mut pt);
        }
        let mon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
        if mon.is_null() || mon == self.monitor_handle {
            self.monitor_pending = None;
            return;
        }
        if self.monitor_pending == Some(mon) && self.monitor_pending_since.elapsed().as_millis() > 320 {
            self.monitor_pending = None;
            self.compute_positions();
            self.position_now();
            self.refresh_backdrop();
            self.render();
        } else if self.monitor_pending != Some(mon) {
            self.monitor_pending = Some(mon);
            self.monitor_pending_since = Instant::now();
        }
    }

    fn check_fullscreen(&mut self) {
        if self.last_fs_check.elapsed().as_millis() < 800 {
            return;
        }
        self.last_fs_check = Instant::now();
        let mut fullscreen = false;
        unsafe {
            let mut state = 0i32;
            if SHQueryUserNotificationState(&mut state) >= 0
                && (state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_PRESENTATION_MODE)
            {
                fullscreen = true;
            }
            if !fullscreen {
                let fg = GetForegroundWindow();
                if !fg.is_null() && fg != self.hwnd && fg != self.menu.hwnd {
                    let mut rect = RECT::default();
                    GetWindowRect(fg, &mut rect);
                    let mon = self.monitor_rect;
                    if rect.left <= mon.left
                        && rect.top <= mon.top
                        && rect.right >= mon.right
                        && rect.bottom >= mon.bottom
                    {
                        let mut class_buf = [0u16; 64];
                        let n = GetClassNameW(fg, class_buf.as_mut_ptr(), 64);
                        let class = util::from_wide_buf(&class_buf[..n.max(0) as usize]);
                        if class != "Progman"
                            && class != "WorkerW"
                            && class != "Shell_TrayWnd"
                        {
                            fullscreen = true;
                        }
                    }
                }
            }
        }

        if fullscreen == self.fullscreen_hidden {
            return;
        }
        if fullscreen {
            self.menu.hide();
            if let Some(sw) = &mut self.settings {
                sw.close();
            }
            self.fullscreen_hidden = true;
            unsafe {
                ShowWindow(self.hwnd, SW_HIDE);
            }
        } else {
            self.fullscreen_hidden = false;
            unsafe {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            self.position_now();
            self.refresh_backdrop();
            self.render();
        }
    }

    fn poll(&mut self) {
        self.check_fullscreen();
        if self.fullscreen_hidden {
            return;
        }
        self.maybe_follow_monitor();
        // The dock is a layered window, so drive hover from the cursor rather
        // than relying solely on WM_MOUSEMOVE (transparent pixels are click
        // through and never deliver messages).
        let mut spt = POINT::default();
        unsafe {
            GetCursorPos(&mut spt);
        }
        if self.pressed_app.is_none() && !self.pressed_plus && self.dragging.is_none() {
            let mut cpt = spt;
            unsafe {
                ScreenToClient(self.hwnd, &mut cpt);
            }
            let inside = cpt.x >= 0
                && cpt.x < self.layout.win_w as i32
                && cpt.y >= 0
                && cpt.y < self.layout.win_h as i32;
            let old_hover = self.hover_app;
            let old_plus = self.hover_plus;
            let old_active = self.pointer_active;
            self.mouse_inside = inside;
            if inside {
                self.cursor = (cpt.x as f32, cpt.y as f32);
                self.update_hover_state();
            } else {
                self.pointer_active = false;
                self.hover_app = None;
                self.hover_plus = false;
            }
            if old_hover != self.hover_app
                || old_plus != self.hover_plus
                || old_active != self.pointer_active
            {
                self.ensure_frame_timer();
            }
            // Freeze the glass for the whole pass: refresh the environment
            // once when the pointer enters, never while it moves across icons.
            if !old_active && self.pointer_active && self.hide_t < 0.02 {
                self.refresh_backdrop();
                self.render();
            }
        }

        // Per-app usage bubbles while hovering a running icon.
        if self.cfg.show_monitor {
            let hovered = self.hover_app.and_then(|i| {
                self.apps
                    .get(i)
                    .filter(|a| a.running)
                    .map(|a| a.match_name.clone())
            });
            if let Some(name) = hovered {
                if self.app_usage.as_ref().map(|u| u.0 != name).unwrap_or(true) {
                    self.app_usage = None;
                    self.last_app_sample =
                        Instant::now() - std::time::Duration::from_millis(1500);
                }
                if self.last_app_sample.elapsed().as_millis() >= 1100 {
                    if let Some(usage) = self.app_sampler.sample(&name) {
                        self.app_usage = Some((name, usage.mem, usage.cpu, usage.mem_pct));
                        self.last_app_sample = Instant::now();
                        self.render();
                    }
                }
            } else if self.app_usage.take().is_some() {
                self.render();
            }
        } else if self.app_usage.take().is_some() {
            self.render();
        }

        // CPU / RAM bubbles (one lightweight sample per second).
        if self.cfg.show_monitor && self.last_sys.elapsed().as_millis() >= 1200 {
            self.last_sys = Instant::now();
            let changed = self.sysmon.sample();
            if changed && !self.menu.is_open() && self.hide_t < 0.5 {
                self.render();
                if !self.mouse_inside && self.last_trim.elapsed().as_secs() > 8 {
                    // Keep the idle working set small without thrashing pages
                    // on every bubble refresh.
                    crate::perf::trim_working_set();
                    self.last_trim = Instant::now();
                }
            }
        }

        // Running indicators
        if self.running_at.elapsed().as_secs_f32() > 1.8 {            self.running_at = Instant::now();
            let running = scan_running();
            let mut changed = false;
            for app in self.apps.iter_mut() {
                let now = running.contains(&app.match_name);
                if now != app.running {
                    app.running = now;
                    changed = true;
                }
            }
            if changed {
                self.render();
            }
        }

        if !self.cfg.auto_hide {
            if self.hide_t != 0.0 || self.hide_target != 0.0 {
                self.hide_t = 0.0;
                self.hide_target = 0.0;
                self.position_now();
                self.refresh_backdrop();
                self.render();
            }
            return;
        }

        let mut pt = POINT::default();
        unsafe {
            GetCursorPos(&mut pt);
        }
        let near_bottom = pt.y >= self.monitor_rect.bottom - 6;
        let mut over = false;
        let mut wr = RECT::default();
        unsafe {
            GetWindowRect(self.hwnd, &mut wr);
        }
        if pt.x >= wr.left && pt.x < wr.right && pt.y >= wr.top && pt.y < wr.bottom {
            over = true;
        }
        // Keep the dock revealed while the pointer is anywhere in its usual
        // resting area, even if the window is currently slid away.
        let wx = self.normal_x;
        let wy = self.normal_y;
        let l = &self.layout;
        let over_rest = pt.x >= wx + (l.panel_x - 24.0) as i32
            && pt.x <= wx + (l.panel_x + l.panel_w + 24.0) as i32
            && pt.y >= wy + (l.panel_top - 28.0) as i32
            && pt.y <= wy + l.win_h as i32;
        let keep_open = self.mouse_inside
            || self.menu.is_open()
            || self.modal
            || near_bottom
            || over
            || over_rest;
        let target = if keep_open { 0.0 } else { 1.0 };
        if (target - self.hide_target).abs() > 0.001 {
            self.hide_target = target;
            self.ensure_frame_timer();
        }
    }

    // -----------------------------------------------------------------
    // Window procedure
    // -----------------------------------------------------------------

    fn handle(&mut self, hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_MOUSEACTIVATE => Some(MA_NOACTIVATE),
            WM_ERASEBKGND => Some(1),
            WM_NCHITTEST => Some(1),
            WM_SETCURSOR => {
                let hand = self.hover_app.is_some() || self.hover_plus;
                let cursor = unsafe {
                    LoadCursorW(
                        std::ptr::null_mut(),
                        if hand { IDC_HAND } else { IDC_ARROW },
                    )
                };
                unsafe {
                    SetCursor(cursor);
                }
                Some(1)
            }
            WM_MOUSEMOVE => {
                let (x, y) = Self::client_point(lparam);
                self.cursor = (x, y);
                self.mouse_inside = true;
                self.track_leave(hwnd);
                self.update_hover_state();
                if self.hide_target != 0.0 {
                    self.hide_target = 0.0;
                }
                if let Some(index) = self.dragging {
                    self.handle_drag(index);
                } else if (self.pressed_app.is_some() || self.pressed_plus) && !self.pressed_plus {
                    let mut pt = POINT::default();
                    unsafe {
                        GetCursorPos(&mut pt);
                    }
                    if (pt.x - self.pointer_down_x).abs() > 10 {
                        if let Some(i) = self.pressed_app {
                            self.dragging = Some(i);
                            self.handle_drag(i);
                        }
                    }
                }
                self.ensure_frame_timer();
                Some(0)
            }
            WM_MOUSELEAVE => {
                self.mouse_inside = false;
                self.pointer_active = false;
                self.hover_app = None;
                self.hover_plus = false;
                self.ensure_frame_timer();
                Some(0)
            }
            WM_LBUTTONDOWN => {
                let (x, y) = Self::client_point(lparam);
                self.cursor = (x, y);
                if let Some(index) = self.hit_app(x, y) {
                    self.pressed_app = Some(index);
                    self.pressed_plus = false;
                    self.pointer_down_x = unsafe {
                        let mut pt = POINT::default();
                        GetCursorPos(&mut pt);
                        pt.x
                    };
                    unsafe {
                        SetCapture(hwnd);
                    }
                } else if self.hit_plus(x, y) {
                    self.pressed_plus = true;
                    self.pressed_app = None;
                    unsafe {
                        SetCapture(hwnd);
                    }
                }
                self.render();
                self.ensure_frame_timer();
                Some(0)
            }
            WM_LBUTTONUP => {
                let (x, y) = Self::client_point(lparam);
                self.cursor = (x, y);
                let pressed = self.pressed_app.take();
                let pressed_plus = self.pressed_plus;
                self.pressed_plus = false;
                let dragging = self.dragging.take();
                unsafe {
                    ReleaseCapture();
                }
                if let Some(index) = pressed {
                    if dragging.is_some() {
                        config::save(&self.cfg);
                    } else if self.hit_app(x, y) == Some(index) {
                        self.launch(index);
                    }
                }
                if pressed_plus && self.hit_plus(x, y) {
                    self.add_app_dialog();
                }
                self.update_hover_state();
                self.render();
                self.ensure_frame_timer();
                Some(0)
            }
            WM_CAPTURECHANGED => {
                self.pressed_app = None;
                self.pressed_plus = false;
                if self.dragging.take().is_some() {
                    config::save(&self.cfg);
                }
                Some(0)
            }
            WM_RBUTTONUP => {
                let (x, y) = Self::client_point(lparam);
                self.cursor = (x, y);
                let mut pt = POINT::default();
                unsafe {
                    GetCursorPos(&mut pt);
                }
                let icon = self.hit_app(x, y);
                self.show_menu(pt, icon);
                Some(0)
            }
            WM_TIMER => {
                if wparam == TIMER_FRAME {
                    self.tick();
                } else if wparam == TIMER_POLL {
                    self.poll();
                }
                Some(0)
            }            WM_DPICHANGED => {
                let dpi = (wparam & 0xFFFF) as u32;
                if dpi > 0 {
                    self.dpi = dpi;
                    self.rebuild(true);
                    self.position_now();
                    self.refresh_backdrop();
                    self.render();
                }
                Some(0)
            }
            WM_DISPLAYCHANGE => {
                self.rebuild(true);
                self.position_now();
                self.refresh_backdrop();
                self.render();
                Some(0)
            }
            WM_SETTINGCHANGE => {
                self.compute_positions();
                self.position_now();
                self.refresh_backdrop();
                self.render();
                Some(0)
            }
            menu::WM_MENU_CMD => {
                self.command(wparam as u32, lparam as usize);
                Some(0)
            }
            settings::WM_SETTINGS_CMD => {
                self.apply_settings(wparam as u32);
                Some(0)
            }
            WM_DESTROY => {
                unsafe {
                    KillTimer(hwnd, TIMER_FRAME);
                    KillTimer(hwnd, TIMER_POLL);
                    PostQuitMessage(0);
                }
                Some(0)
            }
            WM_CLOSE => {
                unsafe {
                    DestroyWindow(hwnd);
                }
                Some(0)
            }
            _ => None,
        }
    }

    fn handle_drag(&mut self, index: usize) {
        let l = &self.layout;
        let x = self.cursor.0;
        let mut target = index;
        let mut best = f32::MAX;
        for (i, c) in l.centers.iter().enumerate() {
            let d = (x - c).abs();
            if d < best {
                best = d;
                target = i;
            }
        }
        if target != index && target < self.apps.len() {
            self.cfg.apps.swap(index, target);
            self.apps.swap(index, target);
            self.mags.swap(index, target);
            self.hover_app = Some(target);
            self.dragging = Some(target);
            if let Some(app) = self.apps.get_mut(target) {
                app.bounce = 0.0;
            }
        }
    }
}

unsafe extern "system" fn wndproc(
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
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Dock;
    if !ptr.is_null() {
        let dock = &mut *ptr;
        if dock.hwnd.is_null() {
            dock.hwnd = hwnd;
        }
        if let Some(result) = dock.handle(hwnd, msg, wparam, lparam) {
            return result;
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn scan_running() -> HashSet<String> {
    let mut set = HashSet::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return set;
        }
        let mut pe = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            cntUsage: 0,
            th32ProcessID: 0,
            th32DefaultHeapID: 0,
            th32ModuleID: 0,
            cntThreads: 0,
            th32ParentProcessID: 0,
            pcPriClassBase: 0,
            dwFlags: 0,
            szExeFile: [0u16; 260],
        };
        if Process32FirstW(snap, &mut pe) != 0 {
            loop {
                let name = util::from_wide_buf(&pe.szExeFile).to_lowercase();
                if !name.is_empty() {
                    set.insert(name);
                }
                pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
                if Process32NextW(snap, &mut pe) == 0 {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    set
}

struct ActivateCtx {
    pids: HashSet<u32>,
    found: bool,
}

unsafe extern "system" fn activate_window_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam as *mut ActivateCtx);
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == 0 || !ctx.pids.contains(&pid) {
        return 1;
    }
    if IsWindowVisible(hwnd) == 0 || GetWindowTextLengthW(hwnd) == 0 {
        return 1;
    }
    let exstyle = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
    if exstyle & WS_EX_TOOLWINDOW != 0 {
        return 1;
    }
    if IsIconic(hwnd) != 0 {
        let _ = ShowWindow(hwnd, SW_RESTORE);
    }
    let _ = SetForegroundWindow(hwnd);
    ctx.found = true;
    0
}

/// Bring an already-running app's top-level window to the foreground.
fn activate_existing_app(match_name: &str) -> bool {
    let mut pids = HashSet::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return false;
        }
        let mut pe = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            cntUsage: 0,
            th32ProcessID: 0,
            th32DefaultHeapID: 0,
            th32ModuleID: 0,
            cntThreads: 0,
            th32ParentProcessID: 0,
            pcPriClassBase: 0,
            dwFlags: 0,
            szExeFile: [0u16; 260],
        };
        if Process32FirstW(snap, &mut pe) != 0 {
            loop {
                let name = util::from_wide_buf(&pe.szExeFile).to_lowercase();
                if name == match_name {
                    pids.insert(pe.th32ProcessID);
                }
                pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
                if Process32NextW(snap, &mut pe) == 0 {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    if pids.is_empty() {
        return false;
    }
    let mut ctx = ActivateCtx { pids, found: false };
    unsafe {
        let _ = EnumWindows(activate_window_cb, &mut ctx as *mut ActivateCtx as LPARAM);
    }
    ctx.found
}

pub fn find_existing() -> bool {
    unsafe {
        let class = wide(CLASS_NAME);
        !FindWindowW(class.as_ptr(), std::ptr::null()).is_null()
    }
}
