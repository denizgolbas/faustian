//! Reading other processes from the outside: the process tree, memory, CPU time and wakeups.
//!
//! The plan (09 §4) wants memory read from outside the app, by the OS's own count:
//! - macOS: `phys_footprint` (what Activity Monitor and `footprint` show), from `proc_pid_rusage`;
//! - Linux: PSS from `/proc/<pid>/smaps_rollup`;
//! - Windows: the private working set (here `PrivateUsage` from `GetProcessMemoryInfo`).
//!
//! CPU time and wakeups are for B16 (idle CPU): macOS reports package-idle and interrupt
//! wakeups per process; Linux has no such counter, so context switches stand in for them.

use std::collections::{BTreeMap, BTreeSet};

/// One process as seen from outside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Proc {
    pub pid: u32,
    pub ppid: u32,
}

/// Point-in-time counters of one process.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Usage {
    /// Memory in bytes: footprint (macOS), PSS (Linux), private bytes (Windows).
    pub mem: u64,
    /// User + system CPU time in nanoseconds.
    pub cpu_ns: u64,
    /// Wakeups so far (macOS: idle + interrupt wakeups; Linux: context switches; Windows: 0).
    pub wakeups: u64,
}

/// Every process the OS will list for us.
pub fn all_procs() -> Vec<Proc> {
    imp::all_procs()
}

/// `root` and all its descendants, by parent links.
pub fn tree(root: u32) -> Vec<u32> {
    tree_of(&all_procs(), root)
}

/// `root` and its descendants within `procs`.
pub fn tree_of(procs: &[Proc], root: u32) -> Vec<u32> {
    let mut kids: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for p in procs {
        if p.pid != p.ppid {
            kids.entry(p.ppid).or_default().push(p.pid);
        }
    }
    let mut seen = BTreeSet::new();
    let mut stack = vec![root];
    while let Some(pid) = stack.pop() {
        if seen.insert(pid)
            && let Some(k) = kids.get(&pid)
        {
            stack.extend(k);
        }
    }
    seen.into_iter().collect()
}

/// Counters of one process, or `None` when it is gone or not ours to read.
pub fn usage(pid: u32) -> Option<Usage> {
    imp::usage(pid)
}

/// Summed counters over a list of processes; gone processes count as zero.
pub fn usage_sum(pids: &[u32]) -> Usage {
    pids.iter()
        .filter_map(|&p| usage(p))
        .fold(Usage::default(), |a, u| Usage {
            mem: a.mem + u.mem,
            cpu_ns: a.cpu_ns + u.cpu_ns,
            wakeups: a.wakeups + u.wakeups,
        })
}

/// Process start time as Unix time in microseconds (macOS and Linux), for spawn → frame timing
/// when another program (`open`) spawned the process.
pub fn start_time_us(pid: u32) -> Option<u64> {
    imp::start_time_us(pid)
}

#[cfg(target_os = "macos")]
mod imp {
    use super::{Proc, Usage};
    use std::mem::{MaybeUninit, size_of};
    use std::sync::OnceLock;

    fn bsdinfo(pid: u32) -> Option<libc::proc_bsdinfo> {
        let mut info = MaybeUninit::<libc::proc_bsdinfo>::zeroed();
        let size = size_of::<libc::proc_bsdinfo>() as libc::c_int;
        // SAFETY: the buffer is exactly one proc_bsdinfo, as PROC_PIDTBSDINFO expects.
        let n = unsafe {
            libc::proc_pidinfo(
                pid as libc::c_int,
                libc::PROC_PIDTBSDINFO,
                0,
                info.as_mut_ptr().cast(),
                size,
            )
        };
        // SAFETY: the kernel filled the whole struct when it returned its size.
        (n == size).then(|| unsafe { info.assume_init() })
    }

    pub fn all_procs() -> Vec<Proc> {
        let mut pids = vec![0 as libc::pid_t; 8192];
        loop {
            let bytes = (pids.len() * size_of::<libc::pid_t>()) as libc::c_int;
            // SAFETY: the buffer holds `bytes` bytes of pid_t.
            let n = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), bytes) };
            if n < 0 {
                return Vec::new();
            }
            if (n as usize) < pids.len() {
                pids.truncate(n as usize);
                break;
            }
            pids.resize(pids.len() * 2, 0);
        }
        pids.into_iter()
            .filter(|&p| p > 0)
            .filter_map(|p| {
                bsdinfo(p as u32).map(|i| Proc {
                    pid: p as u32,
                    ppid: i.pbi_ppid,
                })
            })
            .collect()
    }

    /// Mach absolute time units → nanoseconds (1:1 on Intel, 125:3 on Apple silicon).
    fn timebase() -> (u64, u64) {
        static TB: OnceLock<(u64, u64)> = OnceLock::new();
        *TB.get_or_init(|| {
            #[repr(C)]
            struct Timebase {
                numer: u32,
                denom: u32,
            }
            unsafe extern "C" {
                fn mach_timebase_info(info: *mut Timebase) -> libc::c_int;
            }
            let mut tb = Timebase { numer: 0, denom: 0 };
            // SAFETY: plain out-parameter of the documented layout.
            unsafe { mach_timebase_info(&mut tb) };
            if tb.denom == 0 {
                (1, 1)
            } else {
                (tb.numer as u64, tb.denom as u64)
            }
        })
    }

    pub fn usage(pid: u32) -> Option<Usage> {
        let mut ri = MaybeUninit::<libc::rusage_info_v4>::zeroed();
        // SAFETY: RUSAGE_INFO_V4 fills one rusage_info_v4.
        let rc = unsafe {
            libc::proc_pid_rusage(
                pid as libc::c_int,
                libc::RUSAGE_INFO_V4,
                ri.as_mut_ptr().cast(),
            )
        };
        if rc != 0 {
            return None;
        }
        // SAFETY: filled on success.
        let ri = unsafe { ri.assume_init() };
        let (n, d) = timebase();
        Some(Usage {
            mem: ri.ri_phys_footprint,
            cpu_ns: (ri.ri_user_time + ri.ri_system_time) * n / d,
            wakeups: ri.ri_pkg_idle_wkups + ri.ri_interrupt_wkups,
        })
    }

    pub fn start_time_us(pid: u32) -> Option<u64> {
        bsdinfo(pid).map(|i| i.pbi_start_tvsec * 1_000_000 + i.pbi_start_tvusec)
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::{Proc, Usage};
    use std::fs;

    pub fn all_procs() -> Vec<Proc> {
        let Ok(dir) = fs::read_dir("/proc") else {
            return Vec::new();
        };
        dir.filter_map(|e| e.ok()?.file_name().to_str()?.parse::<u32>().ok())
            .filter_map(|pid| {
                Some(Proc {
                    pid,
                    ppid: stat_field(pid, 4)?.parse().ok()?,
                })
            })
            .collect()
    }

    /// Field `n` (1-based, as in proc(5)) of /proc/<pid>/stat; the command name may hold spaces.
    fn stat_field(pid: u32, n: usize) -> Option<String> {
        let s = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let rest = &s[s.rfind(')')? + 2..];
        rest.split_whitespace().nth(n - 3).map(str::to_owned)
    }

    fn ticks() -> u64 {
        // SAFETY: sysconf has no preconditions.
        let t = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
        if t > 0 { t as u64 } else { 100 }
    }

    pub fn usage(pid: u32) -> Option<Usage> {
        let utime: u64 = stat_field(pid, 14)?.parse().ok()?;
        let stime: u64 = stat_field(pid, 15)?.parse().ok()?;
        let pss_kb = fs::read_to_string(format!("/proc/{pid}/smaps_rollup"))
            .ok()
            .and_then(|s| {
                s.lines()
                    .find(|l| l.starts_with("Pss:"))?
                    .split_whitespace()
                    .nth(1)?
                    .parse::<u64>()
                    .ok()
            })
            .unwrap_or(0);
        let status = fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
        let ctx: u64 = status
            .lines()
            .filter(|l| {
                l.starts_with("voluntary_ctxt_switches")
                    || l.starts_with("nonvoluntary_ctxt_switches")
            })
            .filter_map(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
            .sum();
        Some(Usage {
            mem: pss_kb * 1024,
            cpu_ns: (utime + stime) * 1_000_000_000 / ticks(),
            wakeups: ctx,
        })
    }

    pub fn start_time_us(pid: u32) -> Option<u64> {
        let since_boot: u64 = stat_field(pid, 22)?.parse().ok()?;
        let btime: u64 = fs::read_to_string("/proc/stat")
            .ok()?
            .lines()
            .find(|l| l.starts_with("btime "))?
            .split_whitespace()
            .nth(1)?
            .parse()
            .ok()?;
        Some(btime * 1_000_000 + since_boot * 1_000_000 / ticks())
    }
}

#[cfg(windows)]
mod imp {
    //! For Windows. Never compiled or run so far (no Windows toolchain run; bench-smoke on free hosted
    //! CI will be its first build). See spikes/7sveb0/RAPOR.md.
    use super::{Proc, Usage};
    use std::mem::{size_of, zeroed};
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    pub fn all_procs() -> Vec<Proc> {
        let mut out = Vec::new();
        // SAFETY: standard Toolhelp walk; the handle is closed below.
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE {
                return out;
            }
            let mut e: PROCESSENTRY32W = zeroed();
            e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(snap, &mut e);
            while ok != 0 {
                out.push(Proc {
                    pid: e.th32ProcessID,
                    ppid: e.th32ParentProcessID,
                });
                ok = Process32NextW(snap, &mut e);
            }
            CloseHandle(snap);
        }
        out
    }

    fn ft(f: FILETIME) -> u64 {
        ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
    }

    fn times(pid: u32) -> Option<(u64, u64)> {
        // SAFETY: the handle is checked and closed.
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return None;
            }
            let (mut c, mut e, mut k, mut u): (FILETIME, FILETIME, FILETIME, FILETIME) =
                (zeroed(), zeroed(), zeroed(), zeroed());
            let ok = GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u);
            CloseHandle(h);
            (ok != 0).then(|| (ft(c), ft(k) + ft(u)))
        }
    }

    pub fn usage(pid: u32) -> Option<Usage> {
        let (_, cpu100ns) = times(pid)?;
        // SAFETY: the handle is checked and closed; the counters struct is sized.
        let mem = unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return None;
            }
            let mut pmc: PROCESS_MEMORY_COUNTERS_EX = zeroed();
            let ok = GetProcessMemoryInfo(
                h,
                (&mut pmc as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
                size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            );
            CloseHandle(h);
            if ok == 0 { 0 } else { pmc.PrivateUsage as u64 }
        };
        Some(Usage {
            mem,
            cpu_ns: cpu100ns * 100,
            wakeups: 0,
        })
    }

    pub fn start_time_us(pid: u32) -> Option<u64> {
        // FILETIME counts 100 ns since 1601-01-01.
        times(pid).map(|(c, _)| (c / 10).saturating_sub(11_644_473_600 * 1_000_000))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_follows_parents() {
        let p = |pid, ppid| Proc { pid, ppid };
        let procs = [p(1, 0), p(10, 1), p(11, 10), p(12, 11), p(20, 1), p(30, 30)];
        assert_eq!(tree_of(&procs, 10), vec![10, 11, 12]);
        assert_eq!(tree_of(&procs, 30), vec![30]);
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn reads_own_process() {
        let me = std::process::id();
        // Difference test: touch 8 MiB of private memory and require the reading to grow by about that
        // much. A sampler that scales wrongly (x1024, a constant, a different size) fails the band.
        // Why the lower bound is safe under stress: Linux reports PSS, which splits pages shared with
        // other processes (the test binary's code, with many copies running at once) among them. That
        // only moves the baseline, the same before and after. Anonymous pages that only this process
        // maps count in full, so the growth is the full 8 MiB however many tests run beside us.
        // The upper bound leaves room for allocator slack and the harness's own small allocations.
        const MIB: u64 = 1 << 20;
        let before = usage(me).expect("own usage").mem;
        let mut held = vec![0u8; (8 * MIB) as usize];
        for page in held.chunks_mut(4096) {
            page[0] = 1;
        }
        let held = std::hint::black_box(held);
        let after = usage(me).expect("own usage").mem;
        drop(held);
        let grew = after.saturating_sub(before);
        assert!(
            (7 * MIB..=16 * MIB).contains(&grew),
            "memory grew {grew} bytes (before {before}, after {after}) for 8 MiB held"
        );
        assert!(all_procs().iter().any(|p| p.pid == me));
        let start = start_time_us(me).expect("start time");
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_micros() as u64;
        assert!(start <= now && now - start < 3_600_000_000);
    }
}
