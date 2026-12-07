//! Self-monitoring: current memory footprint and average CPU since launch.

use std::time::Instant;

use crate::win::*;

pub struct Perf {
    start_wall: Instant,
    start_cpu: u64,
    pub working_mb: f32,
    pub private_mb: f32,
    pub cpu_pct: f32,
}

impl Perf {
    pub fn new() -> Self {
        let start_wall = Instant::now();
        let start_cpu = process_cpu_ticks();
        let mut me = Self {
            start_wall,
            start_cpu,
            working_mb: 0.0,
            private_mb: 0.0,
            cpu_pct: 0.0,
        };
        me.sample();
        me
    }

    pub fn sample(&mut self) {
        let wall = self.start_wall.elapsed().as_secs_f64();
        let cpu = process_cpu_ticks().saturating_sub(self.start_cpu) as f64;
        self.cpu_pct = if wall > 0.05 {
            (cpu / (wall * 10_000_000.0) * 100.0) as f32
        } else {
            0.0
        };

        unsafe {
            let mut counters: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
            counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
            let ok = K32GetProcessMemoryInfo(
                GetCurrentProcess(),
                &mut counters,
                counters.cb,
            );
            if ok != 0 {
                self.working_mb = counters.WorkingSetSize as f32 / (1024.0 * 1024.0);
                self.private_mb = counters.PrivateUsage as f32 / (1024.0 * 1024.0);
            }
        }
    }

    pub fn label(&self) -> String {
        format!(
            "运行占用：内存 {:.1} MB · CPU {:.1}%",
            self.working_mb, self.cpu_pct
        )
    }
}

fn process_cpu_ticks() -> u64 {
    unsafe {
        let mut creation = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        if GetProcessTimes(
            GetCurrentProcess(),
            &mut creation,
            &mut exit,
            &mut kernel,
            &mut user,
        ) != 0
        {
            kernel.ticks() + user.ticks()
        } else {
            0
        }
    }
}

/// Ask Windows to trim the process working set.  Pages that are not needed
/// while the dock is idle leave the resident set; the code/data still exists
/// and faults back in on the next interaction.
pub fn trim_working_set() {
    unsafe {
        let heap = GetProcessHeap();
        if !heap.is_null() {
            let _ = HeapCompact(heap, 0);
        }
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}
