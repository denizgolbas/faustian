//! Memory of the app and of every process it started: the engine's helper processes are its
//! descendants on Linux (WebKitGTK) and on Windows (WebView2).
//!
//! One number per process, the one the OS's own tools show as "what this process costs":
//! - Linux: PSS from `/proc/<pid>/smaps_rollup` (shared pages divided among their users);
//!   RSS when that file cannot be read;
//! - Windows: the private working set (`PROCESS_MEMORY_COUNTERS_EX2`); the working set when
//!   the system does not fill that field;
//! - macOS: `phys_footprint` (`proc_pid_rusage`), Activity Monitor's "Memory". There the
//!   engine's processes are not descendants; see the macOS part below for which ones count.
//!
//! Which island a web process belongs to is found by sampling before and after each island
//! is created ([`new_since`]): no engine here gives "the pid of this web view" through wry.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// This process: GPUI, the host, the fake hub.
    App,
    /// WebView2's browser process.
    Browser,
    /// A process that runs page content (WebKitWebProcess, a Chromium renderer).
    Web,
    Gpu,
    Network,
    /// Chromium utility processes other than the network service, crashpad, bwrap and so on.
    Helper,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Proc {
    pub pid: u32,
    pub ppid: u32,
    pub name: String,
    pub role: Role,
    /// The number this module reports, in KiB.
    pub kb: u64,
    /// `pss`, `private_ws`, `rss` or `working_set`.
    pub metric: &'static str,
    pub rss_kb: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct Sample {
    pub procs: Vec<Proc>,
}

impl Sample {
    pub fn total_kb(&self) -> u64 {
        self.procs.iter().map(|p| p.kb).sum()
    }

    pub fn role_kb(&self, role: Role) -> u64 {
        self.procs
            .iter()
            .filter(|p| p.role == role)
            .map(|p| p.kb)
            .sum()
    }

    pub fn count(&self, role: Role) -> usize {
        self.procs.iter().filter(|p| p.role == role).count()
    }

    /// Everything but this process: what the islands cost.
    pub fn engine_kb(&self) -> u64 {
        self.total_kb() - self.role_kb(Role::App)
    }

    /// The summary the reports print.
    pub fn summary(&self) -> serde_json::Value {
        let mb = |kb: u64| (kb as f64 / 102.4).round() / 10.0;
        let mut metrics: Vec<&str> = self.procs.iter().map(|p| p.metric).collect();
        metrics.sort_unstable();
        metrics.dedup();
        serde_json::json!({
            "total_mb": mb(self.total_kb()),
            "app_mb": mb(self.role_kb(Role::App)),
            "engine_mb": mb(self.engine_kb()),
            "web_mb": mb(self.role_kb(Role::Web)),
            "web_processes": self.count(Role::Web),
            "browser_mb": mb(self.role_kb(Role::Browser)),
            "gpu_mb": mb(self.role_kb(Role::Gpu)),
            "network_mb": mb(self.role_kb(Role::Network)),
            "helper_mb": mb(self.role_kb(Role::Helper)),
            "processes": self.procs.len(),
            "metrics": metrics,
        })
    }
}

/// The web processes in `after` that `before` did not have: the island created in between
/// runs in them. Empty means the island went into a process that already existed.
pub fn new_since(before: &Sample, after: &Sample) -> Vec<u32> {
    let had: HashSet<u32> = before.procs.iter().map(|p| p.pid).collect();
    after
        .procs
        .iter()
        .filter(|p| p.role == Role::Web && !had.contains(&p.pid))
        .map(|p| p.pid)
        .collect()
}

/// `root` and all its descendants, from `(pid, ppid)` pairs. A pid that is its own ancestor
/// (a stale pair) cannot loop this.
pub fn descendants(root: u32, pairs: &[(u32, u32)]) -> Vec<u32> {
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for &(pid, ppid) in pairs {
        children.entry(ppid).or_default().push(pid);
    }
    let mut seen = HashSet::from([root]);
    let mut out = vec![root];
    let mut i = 0;
    while i < out.len() {
        for &child in children.get(&out[i]).map_or(&[][..], Vec::as_slice) {
            if seen.insert(child) {
                out.push(child);
            }
        }
        i += 1;
    }
    out
}

/// What a descendant is, from its executable name and command line.
pub fn classify(name: &str, cmdline: &str) -> Role {
    let name = name.to_ascii_lowercase();
    if name.contains("webkitwebprocess") {
        return Role::Web;
    }
    if name.contains("webkitnetworkprocess") {
        return Role::Network;
    }
    if name.contains("webkitgpuprocess") {
        return Role::Gpu;
    }
    // macOS: WebKit's XPC services.
    if let Some(service) = name.strip_prefix("com.apple.webkit.") {
        return match service {
            s if s.starts_with("webcontent") => Role::Web,
            s if s.starts_with("networking") => Role::Network,
            s if s.starts_with("gpu") => Role::Gpu,
            _ => Role::Helper,
        };
    }
    if name.contains("msedgewebview2") {
        let kind = cmdline
            .split_whitespace()
            .find_map(|a| a.trim_matches('"').strip_prefix("--type="));
        return match kind {
            None => Role::Browser,
            Some("renderer") => Role::Web,
            Some("gpu-process") => Role::Gpu,
            Some("utility") if cmdline.contains("network.mojom.NetworkService") => Role::Network,
            Some(_) => Role::Helper,
        };
    }
    Role::Helper
}

/// macOS only: remembers which WebKit processes already exist (other apps'), so that
/// [`sample`] does not count them. Call before the first island; a no-op elsewhere.
pub fn baseline() {
    #[cfg(target_os = "macos")]
    os::baseline();
}

/// The metric the reports' numbers are in on this platform. A process measured with the
/// fallback (`rss`, `working_set`) counts shared pages again and makes a sum too large; the
/// memory scenario checks that none was.
pub const METRIC: &str = if cfg!(target_os = "linux") {
    "pss"
} else if cfg!(windows) {
    "private_ws"
} else if cfg!(target_os = "macos") {
    "phys_footprint"
} else {
    "none"
};

impl Sample {
    /// Every process was measured with [`METRIC`].
    pub fn in_the_platforms_metric(&self) -> bool {
        !self.procs.is_empty() && self.procs.iter().all(|p| p.metric == METRIC)
    }
}

/// This process and the engine's processes that belong to it, now.
pub fn sample() -> Sample {
    let me = std::process::id();
    let mut procs = os::sample(me);
    for p in &mut procs {
        if p.pid == me {
            p.role = Role::App;
        }
    }
    procs.sort_by_key(|p| (p.role, p.pid));
    Sample { procs }
}

#[cfg(target_os = "linux")]
mod os {
    use super::{Proc, classify, descendants};
    use std::fs;

    /// `pid (comm) state ppid …`: comm may hold spaces and parentheses.
    pub(super) fn parse_stat(stat: &str) -> Option<(String, u32)> {
        let open = stat.find('(')?;
        let close = stat.rfind(')')?;
        let name = stat.get(open + 1..close)?.to_string();
        let ppid = stat
            .get(close + 1..)?
            .split_whitespace()
            .nth(1)?
            .parse()
            .ok()?;
        Some((name, ppid))
    }

    /// The value of `key` in kB from a `/proc` status-style file.
    pub(super) fn field_kb(text: &str, key: &str) -> Option<u64> {
        text.lines().find_map(|l| {
            l.strip_prefix(key)?
                .strip_prefix(':')?
                .split_whitespace()
                .next()?
                .parse()
                .ok()
        })
    }

    pub(super) fn sample(root: u32) -> Vec<Proc> {
        let mut all: Vec<(u32, u32, String)> = Vec::new();
        for entry in fs::read_dir("/proc").into_iter().flatten().flatten() {
            let Some(pid) = entry
                .file_name()
                .to_str()
                .and_then(|n| n.parse::<u32>().ok())
            else {
                continue;
            };
            let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else {
                continue;
            };
            if let Some((name, ppid)) = parse_stat(&stat) {
                all.push((pid, ppid, name));
            }
        }
        let pairs: Vec<(u32, u32)> = all.iter().map(|(pid, ppid, _)| (*pid, *ppid)).collect();
        let mut out = Vec::new();
        for pid in descendants(root, &pairs) {
            let Some((_, ppid, name)) = all.iter().find(|(p, _, _)| *p == pid) else {
                continue;
            };
            let cmdline = fs::read(format!("/proc/{pid}/cmdline"))
                .map(|b| String::from_utf8_lossy(&b).replace('\0', " "))
                .unwrap_or_default();
            // The kernel cuts comm at 15 bytes ("WebKitWebProces"); the command line has it all.
            let exe = cmdline.split_whitespace().next().unwrap_or(name);
            let exe = exe.rsplit('/').next().unwrap_or(exe).to_string();
            let status = fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
            let rss_kb = field_kb(&status, "VmRSS").unwrap_or(0);
            let pss = fs::read_to_string(format!("/proc/{pid}/smaps_rollup"))
                .ok()
                .and_then(|t| field_kb(&t, "Pss"));
            let (kb, metric) = match pss {
                Some(kb) => (kb, "pss"),
                None => (rss_kb, "rss"),
            };
            out.push(Proc {
                pid,
                ppid: *ppid,
                role: classify(&exe, &cmdline),
                name: exe,
                kb,
                metric,
                rss_kb,
            });
        }
        out
    }
}

#[cfg(windows)]
mod os {
    use super::{Proc, classify, descendants};
    use std::mem::{size_of, zeroed};
    use windows_sys::{
        Wdk::System::Threading::{NtQueryInformationProcess, ProcessCommandLineInformation},
        Win32::{
            Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, UNICODE_STRING},
            System::{
                Diagnostics::ToolHelp::{
                    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                    TH32CS_SNAPPROCESS,
                },
                ProcessStatus::{
                    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2,
                },
                Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ},
            },
        },
    };

    fn all() -> Vec<(u32, u32, String)> {
        let mut out = Vec::new();
        // SAFETY: plain Win32 calls with a zeroed, correctly sized entry; the snapshot handle
        // is closed before returning.
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE {
                return out;
            }
            let mut entry: PROCESSENTRY32W = zeroed();
            entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            let mut more = Process32FirstW(snap, &mut entry);
            while more != 0 {
                let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(0);
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                out.push((entry.th32ProcessID, entry.th32ParentProcessID, name));
                more = Process32NextW(snap, &mut entry);
            }
            CloseHandle(snap);
        }
        out
    }

    /// The process's command line, or empty when it cannot be read.
    unsafe fn command_line(process: HANDLE) -> String {
        // UNICODE_STRING followed by the characters; 32 KiB is the longest command line.
        let mut buf = vec![0u64; 9000];
        let bytes = (buf.len() * 8) as u32;
        let mut needed = 0u32;
        // SAFETY: the buffer is 8-aligned (UNICODE_STRING holds a pointer) and `bytes` long.
        let status = unsafe {
            NtQueryInformationProcess(
                process,
                ProcessCommandLineInformation,
                buf.as_mut_ptr().cast(),
                bytes,
                &mut needed,
            )
        };
        if status < 0 {
            return String::new();
        }
        // SAFETY: on success the buffer starts with a UNICODE_STRING whose Buffer points
        // into the same allocation and holds Length bytes.
        unsafe {
            let s = &*(buf.as_ptr().cast::<UNICODE_STRING>());
            if s.Buffer.is_null() {
                return String::new();
            }
            let chars = std::slice::from_raw_parts(s.Buffer, s.Length as usize / 2);
            String::from_utf16_lossy(chars)
        }
    }

    pub(super) fn sample(root: u32) -> Vec<Proc> {
        let all = all();
        let pairs: Vec<(u32, u32)> = all.iter().map(|(pid, ppid, _)| (*pid, *ppid)).collect();
        let mut out = Vec::new();
        for pid in descendants(root, &pairs) {
            let Some((_, ppid, name)) = all.iter().find(|(p, _, _)| *p == pid) else {
                continue;
            };
            // SAFETY: the handle is checked and closed; the counters struct is zeroed and
            // its size is passed with it.
            unsafe {
                // The documentation asks for VM_READ as well; a process that refuses it still
                // answers the limited query on current Windows.
                let mut process =
                    OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid);
                if process.is_null() {
                    process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                }
                if process.is_null() {
                    continue;
                }
                let mut counters: PROCESS_MEMORY_COUNTERS_EX2 = zeroed();
                counters.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
                let mut ok = GetProcessMemoryInfo(
                    process,
                    (&raw mut counters).cast::<PROCESS_MEMORY_COUNTERS>(),
                    counters.cb,
                );
                if ok == 0 {
                    // A system older than the EX2 structure: ask for the first one.
                    counters = zeroed();
                    counters.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
                    ok = GetProcessMemoryInfo(
                        process,
                        (&raw mut counters).cast::<PROCESS_MEMORY_COUNTERS>(),
                        counters.cb,
                    );
                }
                let cmdline = command_line(process);
                CloseHandle(process);
                if ok == 0 {
                    continue;
                }
                let rss_kb = (counters.WorkingSetSize / 1024) as u64;
                let (kb, metric) = if counters.PrivateWorkingSetSize > 0 {
                    ((counters.PrivateWorkingSetSize / 1024) as u64, "private_ws")
                } else {
                    (rss_kb, "working_set")
                };
                out.push(Proc {
                    pid,
                    ppid: *ppid,
                    role: classify(name, &cmdline),
                    name: name.clone(),
                    kb,
                    metric,
                    rss_kb,
                });
            }
        }
        out
    }
}

#[cfg(target_os = "macos")]
mod os {
    //! macOS: WebKit's processes (`com.apple.WebKit.WebContent`, `.Networking`, `.GPU`) are
    //! XPC services started by launchd, not descendants of the app. A WebKit process counts
    //! as this app's when it did not exist when the app started ([`baseline`]) and, where
    //! the system tells who a process is run on behalf of, when that is who this app is run
    //! on behalf of. The number is `phys_footprint`, what Activity Monitor shows as "Memory".

    use super::{Proc, classify, descendants};
    use std::{collections::HashSet, ffi::CStr, mem, sync::OnceLock};

    static BASELINE: OnceLock<HashSet<u32>> = OnceLock::new();

    fn pids() -> Vec<u32> {
        // SAFETY: the first call asks how many pids there are; the second fills a buffer of
        // the size passed with it and returns how many it wrote.
        unsafe {
            let count = libc::proc_listallpids(std::ptr::null_mut(), 0);
            if count <= 0 {
                return Vec::new();
            }
            let mut buf = vec![0i32; count as usize + 64];
            let bytes = (buf.len() * mem::size_of::<i32>()) as libc::c_int;
            let got = libc::proc_listallpids(buf.as_mut_ptr().cast(), bytes);
            buf.truncate(got.max(0) as usize);
            buf.into_iter()
                .filter(|p| *p > 0)
                .map(|p| p as u32)
                .collect()
        }
    }

    /// The parent and the name of `pid`, if it may be asked.
    fn info(pid: u32) -> Option<(u32, String)> {
        // SAFETY: a zeroed struct of the size passed; the call writes at most that much.
        unsafe {
            let mut bsd: libc::proc_bsdinfo = mem::zeroed();
            let size = mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
            let got = libc::proc_pidinfo(
                pid as libc::c_int,
                libc::PROC_PIDTBSDINFO,
                0,
                (&raw mut bsd).cast(),
                size,
            );
            if got != size {
                return None;
            }
            let mut path = [0u8; 4096];
            let n = libc::proc_pidpath(
                pid as libc::c_int,
                path.as_mut_ptr().cast(),
                path.len() as u32,
            );
            let name = if n > 0 {
                let full = String::from_utf8_lossy(&path[..n as usize]).into_owned();
                full.rsplit('/').next().unwrap_or(&full).to_string()
            } else {
                CStr::from_ptr(bsd.pbi_name.as_ptr())
                    .to_string_lossy()
                    .into_owned()
            };
            Some((bsd.pbi_ppid, name))
        }
    }

    /// `(phys_footprint, resident size)` of `pid` in KiB.
    fn footprint(pid: u32) -> Option<(u64, u64)> {
        // SAFETY: a zeroed rusage_info_v2 for the flavor asked.
        unsafe {
            let mut usage: libc::rusage_info_v2 = mem::zeroed();
            let got = libc::proc_pid_rusage(
                pid as libc::c_int,
                libc::RUSAGE_INFO_V2,
                (&raw mut usage).cast(),
            );
            (got == 0).then_some((
                usage.ri_phys_footprint / 1024,
                usage.ri_resident_size / 1024,
            ))
        }
    }

    /// Who `pid` runs on behalf of, where libSystem says (`responsibility_get_pid_responsible_for_pid`,
    /// not a public header; looked up at run time so that its absence only loses precision).
    fn responsible(pid: u32) -> Option<u32> {
        type Get = unsafe extern "C" fn(libc::pid_t) -> libc::pid_t;
        static GET: OnceLock<Option<Get>> = OnceLock::new();
        let get = GET.get_or_init(|| {
            // SAFETY: dlsym with a NUL-terminated name; a non-null result is that function.
            unsafe {
                let sym = libc::dlsym(
                    libc::RTLD_DEFAULT,
                    c"responsibility_get_pid_responsible_for_pid".as_ptr(),
                );
                (!sym.is_null()).then(|| mem::transmute::<*mut libc::c_void, Get>(sym))
            }
        });
        // SAFETY: the function takes a pid and returns a pid, or a value below 1.
        let who = unsafe { (*get)?(pid as libc::pid_t) };
        (who > 0).then_some(who as u32)
    }

    fn is_webkit(name: &str) -> bool {
        name.starts_with("com.apple.WebKit.")
    }

    /// Remembers the WebKit processes that exist now: they belong to somebody else. Call
    /// once, before the first island.
    pub(super) fn baseline() {
        BASELINE.get_or_init(|| {
            pids()
                .into_iter()
                .filter(|p| info(*p).is_some_and(|(_, n)| is_webkit(&n)))
                .collect()
        });
    }

    pub(super) fn sample(root: u32) -> Vec<Proc> {
        baseline();
        let before = BASELINE.get().expect("baseline was just taken");
        let all: Vec<(u32, u32, String)> = pids()
            .into_iter()
            .filter_map(|p| info(p).map(|(ppid, name)| (p, ppid, name)))
            .collect();
        let pairs: Vec<(u32, u32)> = all.iter().map(|(pid, ppid, _)| (*pid, *ppid)).collect();
        let tree: HashSet<u32> = descendants(root, &pairs).into_iter().collect();
        let mine = responsible(root);
        let mut out = Vec::new();
        for (pid, ppid, name) in &all {
            let ours = tree.contains(pid)
                || (is_webkit(name)
                    && !before.contains(pid)
                    && match (mine, responsible(*pid)) {
                        (Some(a), Some(b)) => a == b,
                        _ => true,
                    });
            if !ours {
                continue;
            }
            let Some((kb, rss_kb)) = footprint(*pid) else {
                continue;
            };
            out.push(Proc {
                pid: *pid,
                ppid: *ppid,
                role: classify(name, ""),
                name: name.clone(),
                kb,
                metric: "phys_footprint",
                rss_kb,
            });
        }
        out
    }
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
mod os {
    use super::Proc;

    /// No host on this OS, so nothing to sample.
    pub(super) fn sample(_root: u32) -> Vec<Proc> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, role: Role, kb: u64) -> Proc {
        Proc {
            pid,
            ppid: 1,
            name: "x".into(),
            role,
            kb,
            metric: "pss",
            rss_kb: kb,
        }
    }

    #[test]
    fn a_fallback_metric_is_noticed() {
        // The reports' memory numbers are PSS on Linux and the private working set on
        // Windows; the names are pinned here because the reports quote them.
        #[cfg(target_os = "linux")]
        assert_eq!(METRIC, "pss");
        #[cfg(windows)]
        assert_eq!(METRIC, "private_ws");
        let mut one = p(1, Role::App, 10);
        one.metric = METRIC;
        let mut other = p(2, Role::Web, 10);
        other.metric = "rss";
        assert!(
            Sample {
                procs: vec![one.clone()]
            }
            .in_the_platforms_metric()
        );
        assert!(
            !Sample {
                procs: vec![one, other]
            }
            .in_the_platforms_metric()
        );
        assert!(!Sample::default().in_the_platforms_metric());
    }

    /// On Linux this process itself must be readable as PSS (`/proc/<pid>/smaps_rollup`).
    #[cfg(target_os = "linux")]
    #[test]
    fn this_process_is_measured_as_pss() {
        let sample = sample();
        assert!(sample.in_the_platforms_metric(), "{:?}", sample.summary());
        assert!(sample.total_kb() > 0);
    }

    #[test]
    fn the_tree_below_the_app() {
        let pairs = [
            (10, 1),
            (11, 10),
            (12, 11),
            (13, 10),
            (20, 1),
            (21, 20),
            (30, 30),
        ];
        let mut got = descendants(10, &pairs);
        got.sort_unstable();
        assert_eq!(got, [10, 11, 12, 13]);
        // A loop in the pairs ends.
        assert_eq!(descendants(1, &[(1, 2), (2, 1)]), [1, 2]);
    }

    #[test]
    fn roles() {
        assert_eq!(
            classify("WebKitWebProcess", "/usr/lib/WebKitWebProcess 12 34"),
            Role::Web
        );
        assert_eq!(classify("WebKitNetworkProcess", ""), Role::Network);
        assert_eq!(classify("bwrap", "bwrap --args 3"), Role::Helper);
        assert_eq!(classify("com.apple.WebKit.WebContent", ""), Role::Web);
        assert_eq!(classify("com.apple.WebKit.Networking", ""), Role::Network);
        assert_eq!(classify("com.apple.WebKit.GPU", ""), Role::Gpu);
        let exe = "msedgewebview2.exe";
        assert_eq!(
            classify(
                exe,
                r#""C:\x\msedgewebview2.exe" --embedded-browser-webview=1"#
            ),
            Role::Browser
        );
        assert_eq!(
            classify(
                exe,
                r#""C:\x\msedgewebview2.exe" --type=renderer --lang=en"#
            ),
            Role::Web
        );
        assert_eq!(
            classify(exe, "msedgewebview2.exe --type=gpu-process"),
            Role::Gpu
        );
        assert_eq!(
            classify(
                exe,
                "x --type=utility --utility-sub-type=network.mojom.NetworkService"
            ),
            Role::Network
        );
        assert_eq!(
            classify(
                exe,
                "x --type=utility --utility-sub-type=storage.mojom.StorageService"
            ),
            Role::Helper
        );
        assert_eq!(classify(exe, "x --type=crashpad-handler"), Role::Helper);
    }

    #[test]
    fn totals_and_new_web_processes() {
        let before = Sample {
            procs: vec![
                p(1, Role::App, 100),
                p(2, Role::Web, 30),
                p(3, Role::Network, 5),
            ],
        };
        let after = Sample {
            procs: vec![
                p(1, Role::App, 110),
                p(2, Role::Web, 31),
                p(3, Role::Network, 5),
                p(4, Role::Web, 28),
                p(5, Role::Helper, 2),
            ],
        };
        assert_eq!(after.total_kb(), 176);
        assert_eq!(after.engine_kb(), 66);
        assert_eq!(after.count(Role::Web), 2);
        assert_eq!(new_since(&before, &after), [4]);
        assert!(new_since(&after, &after).is_empty());
        assert_eq!(after.summary()["web_processes"], 2);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn this_process_has_a_footprint() {
        baseline();
        let me = sample();
        assert_eq!(me.procs[0].role, Role::App);
        assert_eq!(me.procs[0].metric, "phys_footprint");
        assert!(me.procs[0].kb > 1000, "{:?}", me.procs[0]);
        // Nobody else's WebKit processes are counted: none of them is new since the baseline.
        assert_eq!(me.count(Role::Web), 0);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn proc_files() {
        assert_eq!(
            os::parse_stat("42 (Web (x) y) S 7 42 42"),
            Some(("Web (x) y".into(), 7))
        );
        assert_eq!(os::parse_stat("nonsense"), None);
        let text = "Rss:   100 kB\nPss:    64 kB\nPss_Dirty: 9 kB\n";
        assert_eq!(os::field_kb(text, "Pss"), Some(64));
        assert_eq!(os::field_kb(text, "Swap"), None);
        let me = sample();
        assert_eq!(me.procs[0].role, Role::App);
        assert!(me.procs[0].kb > 0);
    }
}
