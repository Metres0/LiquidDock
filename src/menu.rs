//! Custom liquid-glass context menu (separate layered popup window).

use tiny_skia::Pixmap;

use crate::render::{Backdrop, MenuItemRect, MenuItemVisual, MenuScene, Renderer};
use crate::surface::LayeredSurface;
use crate::util::{self, wide};
use crate::win::*;

pub const CMD_ADD_APP: u32 = 1;
pub const CMD_REMOVE_APP: u32 = 2;
pub const CMD_OPEN_LOCATION: u32 = 3;
pub const CMD_TOGGLE_AUTOHIDE: u32 = 4;
pub const CMD_TOGGLE_STARTUP: u32 = 5;
pub const CMD_OPEN_CONFIG: u32 = 6;
pub const CMD_RELOAD: u32 = 7;
pub const CMD_QUIT: u32 = 8;
pub const CMD_OPEN_APP: u32 = 9;
pub const CMD_CYCLE_THEME: u32 = 10;
pub const CMD_TOGGLE_MONITOR: u32 = 11;
pub const CMD_SORT_BY_USAGE: u32 = 12;
pub const CMD_UNDO_REMOVE: u32 = 13;
pub const CMD_OPEN_SETTINGS: u32 = 14;
/// Posted to the owner window: wparam = command, lparam = payload.
pub const WM_MENU_CMD: u32 = WM_APP + 2;

const CLASS_NAME: &str = "LiquidDockMenuWnd";

#[derive(Clone)]
pub struct MenuItem {
    pub cmd: u32,
    pub payload: usize,
    pub label: String,
    pub checked: bool,
    pub separator_before: bool,
    pub disabled: bool,
}

impl MenuItem {
    pub fn action(cmd: u32, payload: usize, label: &str) -> Self {
        Self {
            cmd,
            payload,
            label: label.to_string(),
            checked: false,
            separator_before: false,
            disabled: false,
        }
    }

    pub fn checked(mut self, on: bool) -> Self {
        self.checked = on;
        self
    }

    pub fn sep(mut self) -> Self {
        self.separator_before = true;
        self
    }

}

pub struct MenuWindow {
    pub hwnd: HWND,
    owner: HWND,
    items: Vec<MenuItem>,
    vis: Vec<MenuItemVisual>,
    rects: Vec<MenuItemRect>,
    body: (f32, f32, f32, f32),
    scale: f32,
    hover: Option<usize>,
    pixmap: Pixmap,
    surface: Option<LayeredSurface>,
    backdrop: Option<Backdrop>,
    renderer: Renderer,
    theme: String,
    closing: bool,
    open: bool,
}

impl MenuWindow {
    pub fn create() -> Option<Box<Self>> {
        unsafe {
            let hinstance = GetModuleHandleW(std::ptr::null());
            let class = wide(CLASS_NAME);
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(menu_wndproc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: std::ptr::null_mut(),
                hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: class.as_ptr(),
            };
            let atom = RegisterClassW(&wc);
            if atom == 0 && GetLastError() != 1410 {
                return None;
            }
            let title = wide("LiquidDockMenu");
            let state = Box::new(Self {
                hwnd: std::ptr::null_mut(),
                owner: std::ptr::null_mut(),
                items: Vec::new(),
                vis: Vec::new(),
                rects: Vec::new(),
                body: (0.0, 0.0, 1.0, 1.0),
                scale: 1.0,
                hover: None,
                pixmap: Pixmap::new(1, 1)?,
                surface: None,
                backdrop: None,
                renderer: Renderer::new(),
                theme: "aurora".to_string(),
                closing: false,
                open: false,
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

    pub fn is_open(&self) -> bool {
        self.open
    }

    #[allow(clippy::too_many_arguments)]
    pub fn open(
        &mut self,
        owner: HWND,
        items: Vec<MenuItem>,
        at: POINT,
        scale: f32,
        theme: &str,
        dock: HWND,
    ) {
        self.owner = owner;
        self.scale = scale.max(0.75);
        self.theme = theme.to_string();
        self.hover = None;
        self.closing = false;

        let font = 13.5 * self.scale;
        let mut max_text = 0u32;
        for item in &items {
            if item.separator_before {
                continue;
            }
            let (w, _) = self.renderer.text.measure(&item.label, font, 500);
            max_text = max_text.max(w);
        }
        let pad_x = 18.0 * self.scale;
        let body_w = (max_text as f32 + pad_x * 2.0 + 34.0 * self.scale)
            .max(228.0 * self.scale);
        let item_h = 35.0 * self.scale;
        let sep_h = 10.0 * self.scale;
        let vpad = 8.0 * self.scale;
        let mut content = 0.0;
        let mut rects = Vec::with_capacity(items.len());
        for item in &items {
            if item.separator_before {
                content += sep_h;
            }
            rects.push(MenuItemRect {
                y: vpad + content,
                h: item_h,
                sep_before: item.separator_before,
            });
            content += item_h;
        }
        let body_h = content + vpad * 2.0;
        let margin = 22.0 * self.scale;
        let win_w = (body_w + margin * 2.0).ceil() as i32;
        let win_h = (body_h + margin * 2.0).ceil() as i32;

        let mon = unsafe { MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST) };
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            GetMonitorInfoW(mon, &mut mi);
        }
        let work = mi.rcWork;

        let mut body_left = at.x - 24;
        if body_left + body_w as i32 > work.right {
            body_left = work.right - body_w as i32;
        }
        if body_left < work.left {
            body_left = work.left;
        }
        let mut body_top = at.y - (body_h as i32) - 10;
        if body_top < work.top {
            body_top = at.y + 12;
        }
        if body_top + body_h as i32 > work.bottom {
            body_top = work.bottom - body_h as i32;
        }
        if body_top < work.top {
            body_top = work.top;
        }
        let win_x = body_left - margin as i32;
        let win_y = body_top - margin as i32;

        self.body = (margin, margin, body_w, body_h);

        // Recreate the drawing surfaces for the new size.
        if self.pixmap.width() != win_w as u32 || self.pixmap.height() != win_h as u32 {
            if let Some(pm) = Pixmap::new(win_w as u32, win_h as u32) {
                self.pixmap = pm;
            }
            self.surface = LayeredSurface::new(win_w as u32, win_h as u32);
        }
        if self.surface.is_none() {
            self.surface = LayeredSurface::new(win_w as u32, win_h as u32);
        }

        unsafe {
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                win_x,
                win_y,
                win_w,
                win_h,
                SWP_NOACTIVATE,
            );
            // The dock is topmost as well; drop it from the topmost band while
            // the menu is open so the menu is never covered by the dock.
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

        self.vis = items
            .iter()
            .map(|it| MenuItemVisual {
                label: it.label.clone(),
                checked: it.checked,
                disabled: it.disabled,
            })
            .collect();
        self.items = items;
        self.rects = rects;

        // Menu glass uses the theme gradient (it is too small to sample).
        self.backdrop = None;
        let _ = dock;

        self.redraw();
        unsafe {
            ShowWindow(self.hwnd, SW_SHOWNA);
            SetForegroundWindow(self.hwnd);
            SetCapture(self.hwnd);
        }
        self.open = true;
    }

    fn redraw(&mut self) {
        let scene = MenuScene {
            items: &self.vis,
            rects: &self.rects,
            body_x: self.body.0,
            body_y: self.body.1,
            body_w: self.body.2,
            body_h: self.body.3,
            hover: self.hover,
            backdrop: self.backdrop.as_ref(),
            scale: self.scale,
            theme: &self.theme,
        };
        self.renderer.render_menu(&mut self.pixmap, &scene);
        if let Some(surface) = &mut self.surface {
            surface.present(self.hwnd, &self.pixmap);
        }
    }

    pub fn hide(&mut self) {
        if self.closing {
            return;
        }
        self.closing = true;
        self.open = false;
        unsafe {
            ReleaseCapture();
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
        self.closing = false;
        // Menus are opened rarely: release the big popup surface/bitmap and
        // label caches again so the idle process stays tiny.
        self.surface = None;
        self.backdrop = None;
        if let Some(pm) = Pixmap::new(1, 1) {
            self.pixmap = pm;
        }
        self.renderer.text = crate::text::TextEngine::default();
        crate::perf::trim_working_set();
    }

    fn hit(&self, x: f32, y: f32) -> Option<usize> {
        let bx = self.body.0;
        let by = self.body.1;
        let bw = self.body.2;
        if x < bx || x > bx + bw {
            return None;
        }
        for (i, rect) in self.rects.iter().enumerate() {
            let top = by + rect.y;
            if y >= top && y <= top + rect.h {
                if self.items.get(i).map(|it| it.disabled).unwrap_or(true) {
                    return None;
                }
                return Some(i);
            }
        }
        None
    }

    fn step_selection(&mut self, delta: isize) {
        let n = self.items.len() as isize;
        if n == 0 {
            return;
        }
        let mut idx = self
            .hover
            .map(|i| i as isize)
            .unwrap_or(if delta > 0 { -1 } else { n });
        for _ in 0..n {
            idx += delta;
            if idx < 0 {
                idx = n - 1;
            } else if idx >= n {
                idx = 0;
            }
            if let Some(item) = self.items.get(idx as usize) {
                if !item.disabled {
                    self.hover = Some(idx as usize);
                    self.redraw();
                    return;
                }
            }
        }
    }

    fn activate_selected(&mut self) {
        let idx = match self.hover {
            Some(i) => i,
            None => {
                self.step_selection(1);
                match self.hover {
                    Some(i) => i,
                    None => return,
                }
            }
        };
        if let Some(item) = self.items.get(idx) {
            if item.disabled {
                return;
            }
            util::post(
                self.owner,
                WM_MENU_CMD,
                item.cmd as WPARAM,
                item.payload as LPARAM,
            );
        }
        self.hide();
    }

    fn client_cursor(&self) -> (f32, f32) {
        unsafe {
            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            ScreenToClient(self.hwnd, &mut pt);
            (pt.x as f32, pt.y as f32)
        }
    }

    fn handle(&mut self, msg: u32, wparam: WPARAM, _lparam: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_MOUSEMOVE => {
                let (x, y) = self.client_cursor();
                let hit = self.hit(x, y);
                if hit != self.hover {
                    self.hover = hit;
                    self.redraw();
                }
                Some(0)
            }
            WM_LBUTTONUP | WM_RBUTTONUP => {
                let (x, y) = self.client_cursor();
                let hit = self.hit(x, y);
                if msg == WM_LBUTTONUP {
                    if let Some(idx) = hit {
                        if let Some(item) = self.items.get(idx) {
                            util::post(
                                self.owner,
                                WM_MENU_CMD,
                                item.cmd as WPARAM,
                                item.payload as LPARAM,
                            );
                        }
                    }
                }
                self.hide();
                Some(0)
            }
            WM_KEYDOWN => {
                match wparam as u32 {
                    0x1B => self.hide(),
                    0x26 => self.step_selection(-1),
                    0x28 => self.step_selection(1),
                    0x24 => {
                        self.hover = None;
                        self.step_selection(1);
                    }
                    0x23 => {
                        self.hover = None;
                        self.step_selection(-1);
                    }
                    0x0D | 0x20 => self.activate_selected(),
                    _ => {}
                }
                Some(0)
            }
            WM_KILLFOCUS => {
                self.hide();
                Some(0)
            }
            WM_ACTIVATE => {
                if (wparam & 0xFFFF) == 0 {
                    self.hide();
                }
                Some(0)
            }
            WM_CAPTURECHANGED => {
                if !self.closing {
                    self.hide();
                }
                Some(0)
            }
            _ => None,
        }
    }
}

unsafe extern "system" fn menu_wndproc(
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
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut MenuWindow;
    if !ptr.is_null() {
        let menu = &mut *ptr;
        if menu.hwnd.is_null() {
            menu.hwnd = hwnd;
        }
        if let Some(result) = menu.handle(msg, wparam, lparam) {
            return result;
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}
