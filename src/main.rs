#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod icons;
mod menu;
mod perf;
mod picker;
mod render;
mod settings;
mod surface;
mod sysmon;
mod text;
mod util;
mod win;
mod window;

use win::*;

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED);
    }
    let args: Vec<String> = std::env::args().collect();
    if let Some(path) = picker::requested_path(&args) {
        picker::run(path);
        unsafe {
            CoUninitialize();
        }
        return;
    }

    util::log("--- LiquidDock start ---");

    if window::find_existing() {
        util::log("already running, exiting");
        return;
    }

    let cfg = config::load_or_create();
    let Some(dock) = window::Dock::create(cfg) else {
        util::log("failed to create dock window");
        return;
    };

    unsafe {
        let mut msg = MSG::default();
        loop {
            let ret = GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0);
            if ret == 0 || ret == -1 {
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    drop(dock);
    unsafe {
        CoUninitialize();
    }
    util::log("--- LiquidDock exit ---");
}
