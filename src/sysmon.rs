//! System-wide CPU/RAM monitor and per-process memory aggregation.

use std::collections::{HashMap, VecDeque};
use std::time::Instant;

use crate::win::*;

#[derive(Clone, Copy, Default)]
pub struct SystemStats {
    pub cpu: f32,
    pub mem: f32,
}

pub struct SysMon {
    last_idle: u64,
    last_kernel: u64,
    last_user: u64,
    primed: bool,
    last: Instant,
    pub stats: SystemStats,
    pub history: VecDeque<(f32, f32)>,
}

impl SysMon {
    pub fn new() -> Self {
        let mut me = Self {
            last_idle: 0,
            last_kernel: 0,
            last_user: 0,
            primed: false,
            last: Instant::now(),
            stats: SystemStats::default(),
            history: VecDeque::new(),
        };
        me.sample();
        me
    }

    /// Returns true when the displayed percentages changed by at least 1%.
    pub fn sample(&mut self) -> bool {
        unsafe {
            let mut idle = FILETIME::default();
            let mut kernel = FILETIME::default();
            let mut user = FILETIME::default();
            if GetSystemTimes(&mut idle, &mut kernel, &mut user) == 0 {
                return false;
            }
            let idle = idle.ticks();
            let kernel = kernel.ticks();
            let user = user.ticks();

            let mut changed = false;
            if self.primed {
                let di = idle.saturating_sub(self.last_idle);
                let dk = kernel.saturating_sub(self.last_kernel);
                let du = user.saturating_sub(self.last_user);
                let total = dk + du;
                if total > 0 {
                    let busy = total.saturating_sub(di);
                    let cpu = (busy as f64 / total as f64 * 100.0) as f32;
                    changed |= (cpu - self.stats.cpu).abs() >= 1.0;
                    self.stats.cpu = cpu;
                }
            }
            self.last_idle = idle;
            self.last_kernel = kernel;
            self.last_user = user;
            self.primed = true;

            let mut mem = MEMORYSTATUSEX {
                dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
                ..Default::default()
            };
            if GlobalMemoryStatusEx(&mut mem) != 0 {
                let pct = mem.dwMemoryLoad as f32;
                changed |= (pct - self.stats.mem).abs() >= 1.0;
                self.stats.mem = pct;
            }
            self.last = Instant::now();
            self.history.push_back((self.stats.cpu, self.stats.mem));
            while self.history.len() > 40 {
                self.history.pop_front();
            }
            changed
        }
    }

    pub fn cpu(&self) -> f32 {
        self.stats.cpu
    }

    pub fn mem(&self) -> f32 {
        self.stats.mem
    }
}

/// Per-application usage shown when hovering a Dock icon.
#[derive(Clone, Copy, Default)]
pub struct AppUsage {
    pub mem: u64,
    pub mem_pct: f32,
    pub cpu: f32,
}

/// Samples CPU deltas for the process(es) of one application.
#[derive(Default)]
pub struct AppSampler {
    prev: HashMap<u32, (u64, Instant)>,
}

impl AppSampler {
    pub fn sample(&mut self, match_name: &str) -> Option<AppUsage> {
        let cores = std::thread::available_parallelism()
            .map(|n| n.get() as f64)
            .unwrap_or(1.0);
        let mut current: HashMap<u32, (u64, Instant)> = HashMap::new();
        let mut mem = 0u64;
        let mut found = false;
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE || snap.is_null() {
                return None;
            }
            let mut pe = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..std::mem::zeroed()
            };
            if Process32FirstW(snap, &mut pe) != 0 {
                loop {
                    let name = crate::util::from_wide_buf(&pe.szExeFile).to_lowercase();
                    if name == match_name {
                        found = true;
                        let process = OpenProcess(
                            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
                            0,
                            pe.th32ProcessID,
                        );
                        if !process.is_null() {
                            let mut counters: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
                            counters.cb =
                                std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
                            if K32GetProcessMemoryInfo(process, &mut counters, counters.cb) != 0 {
                                mem = mem.saturating_add(counters.WorkingSetSize as u64);
                            }
                            let mut created = FILETIME::default();
                            let mut exited = FILETIME::default();
                            let mut kernel = FILETIME::default();
                            let mut user = FILETIME::default();
                            if GetProcessTimes(
                                process,
                                &mut created,
                                &mut exited,
                                &mut kernel,
                                &mut user,
                            ) != 0
                            {
                                current.insert(
                                    pe.th32ProcessID,
                                    (kernel.ticks().saturating_add(user.ticks()), Instant::now()),
                                );
                            }
                            let _ = CloseHandle(process);
                        }
                    }
                    pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
                    if Process32NextW(snap, &mut pe) == 0 {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }
        if !found {
            self.prev.clear();
            return None;
        }
        let mut cpu = 0.0f32;
        for (pid, (ticks, when)) in &current {
            if let Some((prev_ticks, prev_when)) = self.prev.get(pid) {
                let dt = when.duration_since(*prev_when).as_secs_f64();
                if dt > 0.0 && ticks >= prev_ticks {
                    let delta = ticks - prev_ticks;
                    cpu += (delta as f64 / 10_000_000.0 / dt * 100.0 / cores) as f32;
                }
            }
        }
        self.prev = current;

        let mut mem_pct = 0.0f32;
        let mut status = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        unsafe {
            if GlobalMemoryStatusEx(&mut status) != 0 && status.ullTotalPhys > 0 {
                mem_pct = (mem as f64 / status.ullTotalPhys as f64 * 100.0) as f32;
            }
        }
        Some(AppUsage {
            mem,
            mem_pct,
            cpu: cpu.clamp(0.0, 999.0),
        })
    }
}

/// Sum of working-set bytes for every process whose exe name matches.
pub fn process_memory() -> HashMap<String, u64> {
    let mut out: HashMap<String, u64> = HashMap::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return out;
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
                let name = crate::util::from_wide_buf(&pe.szExeFile).to_lowercase();
                if !name.is_empty() {
                    let process = OpenProcess(
                        PROCESS_QUERY_INFORMATION | PROCESS_VM_READ,
                        0,
                        pe.th32ProcessID,
                    );
                    if !process.is_null() {
                        let mut counters: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
                        counters.cb =
                            std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
                        if K32GetProcessMemoryInfo(
                            process,
                            &mut counters,
                            counters.cb,
                        ) != 0
                        {
                            *out.entry(name).or_insert(0) +=
                                counters.WorkingSetSize as u64;
                        }
                        let _ = CloseHandle(process);
                    }
                }
                pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
                if Process32NextW(snap, &mut pe) == 0 {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    out
}
