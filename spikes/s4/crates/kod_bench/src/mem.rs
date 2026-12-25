//! Process memory per OS (the same probe as `kod_bigfile`'s 1 GB example): macOS
//! `phys_footprint` and Linux PSS, as plan/09 measures them; on Windows **private bytes**
//! (`PrivateUsage`, the commit charge), which is an upper bound of the private working set plan/09
//! names: committed pages that are not resident count here too.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

#[cfg(target_os = "macos")]
pub fn bytes() -> u64 {
    let mut info: libc::rusage_info_v2 = unsafe { std::mem::zeroed() };
    // SAFETY: `info` is a valid, writable rusage_info_v2 for the flavor passed.
    let rc = unsafe {
        libc::proc_pid_rusage(
            libc::getpid(),
            libc::RUSAGE_INFO_V2,
            (&mut info as *mut libc::rusage_info_v2).cast(),
        )
    };
    if rc == 0 { info.ri_phys_footprint } else { 0 }
}

#[cfg(target_os = "linux")]
pub fn bytes() -> u64 {
    let s = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap_or_default();
    s.lines()
        .find_map(|l| l.strip_prefix("Pss:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<u64>().ok())
        .map_or(0, |kb| kb * 1024)
}

#[cfg(windows)]
pub fn bytes() -> u64 {
    #[repr(C)]
    #[derive(Default)]
    struct Pmc {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
        private_usage: usize,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32GetProcessMemoryInfo(process: isize, pmc: *mut Pmc, cb: u32) -> i32;
    }
    let mut pmc = Pmc {
        cb: std::mem::size_of::<Pmc>() as u32,
        ..Default::default()
    };
    // SAFETY: `pmc` is a valid PROCESS_MEMORY_COUNTERS_EX of `cb` bytes.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb) };
    if ok != 0 { pmc.private_usage as u64 } else { 0 }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
pub fn bytes() -> u64 {
    0
}

pub fn metric() -> &'static str {
    if cfg!(target_os = "macos") {
        "phys_footprint"
    } else if cfg!(target_os = "linux") {
        "pss"
    } else if cfg!(windows) {
        "private_bytes"
    } else {
        "none"
    }
}

/// Samples [`bytes`] every 5 ms on its own thread and keeps the peak.
pub struct Sampler {
    peak: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl Sampler {
    pub fn start() -> Self {
        let peak = Arc::new(AtomicU64::new(bytes()));
        let stop = Arc::new(AtomicBool::new(false));
        let (p, s) = (peak.clone(), stop.clone());
        let join = std::thread::spawn(move || {
            while !s.load(Ordering::Relaxed) {
                p.fetch_max(bytes(), Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        Sampler {
            peak,
            stop,
            join: Some(join),
        }
    }

    /// Stops sampling; the peak seen, including one last sample now.
    pub fn finish(mut self) -> u64 {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
        self.peak.fetch_max(bytes(), Ordering::Relaxed);
        self.peak.load(Ordering::Relaxed)
    }
}
