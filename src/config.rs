//! Configuration file handling and first-run defaults.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::util;

pub const APP_NAME: &str = "LiquidDock";
pub const RUN_VALUE: &str = "LiquidDock";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppEntry {
    pub path: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub args: Option<String>,
}

impl AppEntry {
    pub fn new(path: &str) -> Self {
        Self {
            path: path.to_string(),
            name: known_name(path),
            args: None,
        }
    }

    pub fn display_name(&self) -> String {
        self.name
            .clone()
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| known_name(&self.path).unwrap_or_else(|| util::file_stem(&self.path)))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub apps: Vec<AppEntry>,
    /// Base icon size in logical pixels (96 dpi).
    pub icon_size: u32,
    /// Hover magnification factor.
    pub magnification: f32,
    /// Slide the dock away when the pointer leaves the bottom edge.
    pub auto_hide: bool,
    /// Frost the desktop behind the dock using a screen sample.
    pub live_blur: bool,
    /// Overall glass tint: aurora | sunset | emerald | mono.
    pub theme: String,
    pub show_tooltips: bool,
    pub show_running_indicators: bool,
    /// Floating CPU / RAM bubbles above the dock.
    pub show_monitor: bool,
    pub start_with_windows: bool,
    /// Distance from the work-area bottom, logical pixels.
    pub bottom_margin: u32,
    /// Move the dock to the monitor that currently has the mouse.
    pub follow_cursor_monitor: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            apps: Vec::new(),
            icon_size: 46,
            magnification: 1.65,
            auto_hide: false,
            live_blur: true,
            theme: "aurora".to_string(),
            show_tooltips: true,
            show_running_indicators: true,
            show_monitor: true,
            start_with_windows: false,
            bottom_margin: 10,
            follow_cursor_monitor: true,
        }
    }
}

impl Config {
    pub fn normalize(&mut self) {
        self.icon_size = self.icon_size.clamp(32, 72);
        self.magnification = self.magnification.clamp(1.0, 2.2);
        self.bottom_margin = self.bottom_margin.clamp(0, 120);
        if self.theme.is_empty() {
            self.theme = "aurora".to_string();
        }
    }
}

pub fn data_dir() -> PathBuf {
    util::dirs_appdata()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_NAME)
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn load_or_create() -> Config {
    let path = config_path();
    if path.exists() {
        match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Config>(&text) {
                Ok(mut cfg) => {
                    cfg.normalize();
                    cfg.start_with_windows = is_autostart_enabled();
                    if cfg.start_with_windows {
                        ensure_autostart_current();
                    }
                    return cfg;
                }
                Err(err) => {
                    util::log(&format!("config parse error: {err}"));
                    let backup = path.with_extension("json.broken");
                    let _ = std::fs::copy(&path, &backup);
                }
            },
            Err(err) => util::log(&format!("config read error: {err}")),
        }
    }

    let mut cfg = Config::default();
    cfg.apps = seed_apps();
    cfg.start_with_windows = is_autostart_enabled();
    if cfg.start_with_windows {
        ensure_autostart_current();
    }
    cfg.normalize();
    save(&cfg);
    cfg
}

pub fn save(cfg: &Config) {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let path = config_path();
    let tmp = path.with_extension("json.tmp");
    if let Ok(text) = serde_json::to_string_pretty(cfg) {
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

pub fn known_name(path: &str) -> Option<String> {
    let lower = path.to_lowercase();
    let base = util::file_name(path).to_lowercase();
    let name = match base.as_str() {
        "explorer.exe" => "资源管理器",
        "msedge.exe" => "Edge 浏览器",
        "chrome.exe" => "Chrome",
        "firefox.exe" => "Firefox",
        "code.exe" => "VS Code",
        "notepad.exe" => "记事本",
        "notepad++.exe" => "Notepad++",
        "cmd.exe" => "命令提示符",
        "powershell.exe" => "PowerShell",
        "pwsh.exe" => "PowerShell 7",
        "windowsterminal.exe" | "wt.exe" => "Windows Terminal",
        "mspaint.exe" => "画图",
        "taskmgr.exe" => "任务管理器",
        "calc.exe" => "计算器",
        "wechat.exe" => "微信",
        "weixin.exe" => "微信",
        "qq.exe" => "QQ",
        "steam.exe" => "Steam",
        "spotify.exe" => "Spotify",
        "discord.exe" => "Discord",
        "telegram.exe" => "Telegram",
        "vlc.exe" => "VLC",
        "typora.exe" => "Typora",
        "obsidian.exe" => "Obsidian",
        "devenv.exe" => "Visual Studio",
        "_" => "",
        _ => {
            // Some well-known apps live in unusual folders; fall back to the file stem.
            if lower.contains("wechat") {
                "微信"
            } else if lower.contains("weixin") {
                "微信"
            } else {
                return None;
            }
        }
    };
    Some(name.to_string())
}

fn push_if_exists(out: &mut Vec<AppEntry>, path: PathBuf) {
    if path.is_file() {
        let p = path.to_string_lossy().to_string();
        if !out.iter().any(|a| a.path.eq_ignore_ascii_case(&p)) {
            out.push(AppEntry::new(&p));
        }
    }
}

fn seed_apps() -> Vec<AppEntry> {
    let mut out: Vec<AppEntry> = Vec::new();
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
    let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".to_string());
    let pf86 =
        std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| "C:\\Program Files (x86)".to_string());
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();

    push_if_exists(&mut out, Path::new(&windir).join("explorer.exe"));
    push_if_exists(
        &mut out,
        Path::new(&windir).join("System32").join("notepad.exe"),
    );
    push_if_exists(&mut out, Path::new(&windir).join("System32").join("mspaint.exe"));

    for p in [
        Path::new(&pf86).join("Microsoft\\Edge\\Application\\msedge.exe"),
        Path::new(&pf).join("Microsoft\\Edge\\Application\\msedge.exe"),
        Path::new(&pf).join("Google\\Chrome\\Application\\chrome.exe"),
        Path::new(&pf86).join("Google\\Chrome\\Application\\chrome.exe"),
        Path::new(&local).join("Google\\Chrome\\Application\\chrome.exe"),
        Path::new(&pf).join("Mozilla Firefox\\firefox.exe"),
        Path::new(&local).join("Programs\\Microsoft VS Code\\Code.exe"),
        Path::new(&pf).join("Microsoft VS Code\\Code.exe"),
        Path::new(&pf).join("Tencent\\WeChat\\WeChat.exe"),
        Path::new(&pf).join("Tencent\\Weixin\\Weixin.exe"),
        Path::new(&pf86).join("Tencent\\WeChat\\WeChat.exe"),
    ] {
        push_if_exists(&mut out, p);
    }

    push_if_exists(
        &mut out,
        Path::new(&windir).join("System32").join("Taskmgr.exe"),
    );
    push_if_exists(
        &mut out,
        Path::new(&windir).join("System32").join("cmd.exe"),
    );

    if out.is_empty() {
        out.push(AppEntry::new("explorer.exe"));
        out.push(AppEntry::new("notepad.exe"));
    }
    out
}

// ---------------------------------------------------------------------------
// Auto start (HKCU\Software\Microsoft\Windows\CurrentVersion\Run)
// ---------------------------------------------------------------------------

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

use crate::win::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
};

fn reg_key() -> Option<HKEY> {
    let sub = util::wide(RUN_KEY);
    let mut key: HKEY = std::ptr::null_mut();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            util::pcwstr(&sub),
            0,
            KEY_QUERY_VALUE | KEY_SET_VALUE,
            &mut key,
        )
    };
    if status == 0 && !key.is_null() {
        Some(key)
    } else {
        None
    }
}

fn startup_cmd_path() -> Option<PathBuf> {
    util::dirs_appdata().map(|base| {
        base.join("Microsoft\\Windows\\Start Menu\\Programs\\Startup")
            .join("LiquidDock.cmd")
    })
}

fn write_startup_cmd(enable: bool) {
    let Some(path) = startup_cmd_path() else {
        return;
    };
    if enable {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let exe = std::env::current_exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| "LiquidDock.exe".to_string());
        let body = format!("@echo off\r\nstart \"\" \"{exe}\"\r\n");
        let _ = std::fs::write(&path, body);
    } else {
        let _ = std::fs::remove_file(&path);
    }
}

fn autostart_value() -> Option<String> {
    let key = reg_key()?;
    let name = util::wide(RUN_VALUE);
    let mut size = 0u32;
    let ok = unsafe {
        RegQueryValueExW(
            key,
            util::pcwstr(&name),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        ) == 0
            && size >= 2
    };
    if !ok {
        unsafe {
            let _ = RegCloseKey(key);
        }
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    let mut got = size;
    let ok = unsafe {
        RegQueryValueExW(
            key,
            util::pcwstr(&name),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            buf.as_mut_ptr(),
            &mut got,
        ) == 0
    };
    unsafe {
        let _ = RegCloseKey(key);
    }
    if !ok {
        return None;
    }
    let words: Vec<u16> = buf
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    Some(util::from_wide_buf(&words))
}

pub fn is_autostart_enabled() -> bool {
    let registry = autostart_value().map(|v| !v.is_empty()).unwrap_or(false);
    let fallback = startup_cmd_path().map(|p| p.is_file()).unwrap_or(false);
    registry || fallback
}

/// Enables/disables per-user startup.  Writes HKCU only (no administrator
/// rights needed) and falls back to a Startup-folder launcher if the Run key is
/// blocked by policy.
pub fn set_autostart(enable: bool) -> bool {
    if !enable {
        if let Some(key) = reg_key() {
            let name = util::wide(RUN_VALUE);
            unsafe {
                let _ = RegDeleteValueW(key, util::pcwstr(&name));
                let _ = RegCloseKey(key);
            }
        }
        write_startup_cmd(false);
        return !is_autostart_enabled();
    }

    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| "LiquidDock.exe".to_string());
    let expected = format!("\"{exe}\"");
    if let Some(key) = reg_key() {
        let name = util::wide(RUN_VALUE);
        let data = util::wide(&expected);
        let rc = unsafe {
            RegSetValueExW(
                key,
                util::pcwstr(&name),
                0,
                REG_SZ,
                data.as_ptr() as *const u8,
                (data.len() * 2) as u32,
            )
        };
        unsafe {
            let _ = RegCloseKey(key);
        }
        if rc != 0 {
            util::log(&format!("autostart: RegSetValueEx failed ({rc}); trying Startup folder"));
        }
    } else {
        util::log("autostart: cannot open HKCU Run key; trying Startup folder");
    }

    if autostart_value().as_deref() == Some(expected.as_str()) {
        write_startup_cmd(false);
        true
    } else {
        write_startup_cmd(true);
        is_autostart_enabled()
    }
}

/// Re-point the startup entry if the executable has been moved since last run.
pub fn ensure_autostart_current() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let expected = format!("\"{}\"", exe.to_string_lossy());
    if autostart_value().as_deref() == Some(expected.as_str()) {
        return;
    }
    if !set_autostart(true) {
        util::log("autostart: could not repair startup entry");
    }
}

pub fn open_config_dir() {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    util::open_folder(&dir.to_string_lossy());
}
