//! The Windows side of the S9 spike.
//!
//! One exe plays every role of the v3 design (plan/08-platforms-release-deep.md §3.6):
//!
//! ```text
//! s9 launch <policy> <transport> <tag> <out> [hold]   "Faustian.exe": started through the package's alias,
//!                                                      starts the hub with the desktop-app policy
//! s9 hub <transport> <tag> <out> [hold]               "faustiand": runs the check commands as children
//!        transport: direct | conpty | attr-<policy>     (attr-…: each command is created with that policy)
//! s9 term <log>                                       "faustian-term": runs %S9_TERM_CMD% under ConPTY
//! s9 probe <who> <tag> <out>                          says who it is, writes a file and a registry value
//! s9 beat <file>                                      a long-running child for the update check
//! ```
//!
//! Nothing here judges a result. Every process writes what it saw under `<out>`, and
//! `scripts/checks.ps1` (outside the package) looks at the real profile.

use crate::text::{json_str, policy_value};
use std::ffi::c_void;
use std::fs;
use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::ptr::{null, null_mut};

type Handle = *mut c_void;

const PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY: usize = 0x0002_0012;
const PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE: usize = 0x0002_0016;
const EXTENDED_STARTUPINFO_PRESENT: u32 = 0x0008_0000;
const STARTF_USESTDHANDLES: u32 = 0x0000_0100;
const INFINITE: u32 = 0xFFFF_FFFF;
const ERROR_INSUFFICIENT_BUFFER: i32 = 122;
const KEY_WRITE: u32 = 0x0002_0006;
const REG_SZ: u32 = 1;
const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[repr(C)]
struct StartupInfoW {
    cb: u32,
    reserved: *mut u16,
    desktop: *mut u16,
    title: *mut u16,
    x: u32,
    y: u32,
    x_size: u32,
    y_size: u32,
    x_count_chars: u32,
    y_count_chars: u32,
    fill_attribute: u32,
    flags: u32,
    show_window: u16,
    cb_reserved2: u16,
    reserved2: *mut u8,
    std_input: Handle,
    std_output: Handle,
    std_error: Handle,
}

#[repr(C)]
struct StartupInfoExW {
    startup_info: StartupInfoW,
    attribute_list: *mut c_void,
}

#[repr(C)]
struct ProcessInformation {
    process: Handle,
    thread: Handle,
    process_id: u32,
    thread_id: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Coord {
    x: i16,
    y: i16,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentPackageFullName(len: *mut u32, name: *mut u16) -> i32;
    fn InitializeProcThreadAttributeList(
        list: *mut c_void,
        count: u32,
        flags: u32,
        size: *mut usize,
    ) -> i32;
    fn UpdateProcThreadAttribute(
        list: *mut c_void,
        flags: u32,
        attribute: usize,
        value: *const c_void,
        size: usize,
        previous: *mut c_void,
        return_size: *mut usize,
    ) -> i32;
    fn DeleteProcThreadAttributeList(list: *mut c_void);
    fn CreateProcessW(
        application: *const u16,
        command_line: *mut u16,
        process_attributes: *const c_void,
        thread_attributes: *const c_void,
        inherit_handles: i32,
        flags: u32,
        environment: *const c_void,
        current_directory: *const u16,
        startup_info: *const StartupInfoW,
        process_information: *mut ProcessInformation,
    ) -> i32;
    fn WaitForSingleObject(handle: Handle, ms: u32) -> u32;
    fn GetExitCodeProcess(handle: Handle, code: *mut u32) -> i32;
    fn CloseHandle(handle: Handle) -> i32;
    fn GetLastError() -> u32;
    fn CreatePipe(read: *mut Handle, write: *mut Handle, sa: *const c_void, size: u32) -> i32;
    fn CreatePseudoConsole(
        size: Coord,
        input: Handle,
        output: Handle,
        flags: u32,
        hpc: *mut Handle,
    ) -> i32;
    fn ClosePseudoConsole(hpc: Handle);
    fn ReadFile(
        handle: Handle,
        buffer: *mut u8,
        len: u32,
        read: *mut u32,
        overlapped: *mut c_void,
    ) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegCreateKeyExW(
        key: isize,
        sub_key: *const u16,
        reserved: u32,
        class: *const u16,
        options: u32,
        sam: u32,
        security: *const c_void,
        result: *mut isize,
        disposition: *mut u32,
    ) -> i32;
    fn RegSetValueExW(
        key: isize,
        name: *const u16,
        reserved: u32,
        kind: u32,
        data: *const u8,
        len: u32,
    ) -> i32;
    fn RegCloseKey(key: isize) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// The package full name of this process, or None when it has no package identity.
fn package_full_name() -> Option<String> {
    let mut len: u32 = 0;
    // SAFETY: a null buffer with length 0 is the documented way to ask for the length.
    let rc = unsafe { GetCurrentPackageFullName(&mut len, null_mut()) };
    if rc != ERROR_INSUFFICIENT_BUFFER {
        return None;
    }
    let mut buf = vec![0u16; len as usize];
    // SAFETY: `buf` holds `len` UTF-16 units.
    let rc = unsafe { GetCurrentPackageFullName(&mut len, buf.as_mut_ptr()) };
    if rc != 0 {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..end]))
}

fn self_exe() -> String {
    std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_default()
}

struct Attribute {
    id: usize,
    value: *const c_void,
    size: usize,
}

/// CreateProcessW with at most one extended attribute. Returns the process handle and id.
fn create_process(
    command_line: &str,
    attribute: Option<Attribute>,
    startup_flags: u32,
) -> Result<(Handle, u32), String> {
    let mut list_buf: Vec<u8> = Vec::new();
    let mut list: *mut c_void = null_mut();
    if let Some(a) = &attribute {
        let mut size: usize = 0;
        // SAFETY: the first call only reports the needed size.
        unsafe { InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut size) };
        list_buf = vec![0u8; size];
        list = list_buf.as_mut_ptr().cast();
        // SAFETY: `list` points at `size` writable bytes; the attribute value outlives the call below.
        unsafe {
            if InitializeProcThreadAttributeList(list, 1, 0, &mut size) == 0 {
                return Err(format!(
                    "InitializeProcThreadAttributeList: {}",
                    GetLastError()
                ));
            }
            if UpdateProcThreadAttribute(list, 0, a.id, a.value, a.size, null_mut(), null_mut())
                == 0
            {
                return Err(format!("UpdateProcThreadAttribute: {}", GetLastError()));
            }
        }
    }
    // SAFETY: all-zero is a valid STARTUPINFOEXW.
    let mut si: StartupInfoExW = unsafe { std::mem::zeroed() };
    si.startup_info.cb = if attribute.is_some() {
        std::mem::size_of::<StartupInfoExW>() as u32
    } else {
        std::mem::size_of::<StartupInfoW>() as u32
    };
    si.startup_info.flags = startup_flags;
    si.attribute_list = list;
    // SAFETY: all-zero is a valid PROCESS_INFORMATION.
    let mut pi: ProcessInformation = unsafe { std::mem::zeroed() };
    let mut cmd = wide(command_line);
    let flags = if attribute.is_some() {
        EXTENDED_STARTUPINFO_PRESENT
    } else {
        0
    };
    // SAFETY: every pointer is valid for the call; `cmd` is a writable, NUL-terminated buffer.
    let ok = unsafe {
        CreateProcessW(
            null(),
            cmd.as_mut_ptr(),
            null(),
            null(),
            0,
            flags,
            null(),
            null(),
            &si.startup_info,
            &mut pi,
        )
    };
    // SAFETY: GetLastError has no preconditions; the list was initialised above when non-null.
    let err = unsafe { GetLastError() };
    if !list.is_null() {
        unsafe { DeleteProcThreadAttributeList(list) };
    }
    drop(list_buf);
    if ok == 0 {
        return Err(format!("CreateProcessW: {err}"));
    }
    // SAFETY: the thread handle is ours and no longer needed.
    unsafe { CloseHandle(pi.thread) };
    Ok((pi.process, pi.process_id))
}

fn wait(process: Handle) -> u32 {
    let mut code: u32 = 0xFFFF_FFFF;
    // SAFETY: `process` is a live process handle that we own.
    unsafe {
        WaitForSingleObject(process, INFINITE);
        GetExitCodeProcess(process, &mut code);
        CloseHandle(process);
    }
    code
}

fn write_reg_marker(name: &str) -> i32 {
    let mut key: isize = 0;
    let sub = wide("Software\\S9Probe");
    // SAFETY: valid NUL-terminated strings and out pointer.
    let rc = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            sub.as_ptr(),
            0,
            null(),
            0,
            KEY_WRITE,
            null(),
            &mut key,
            null_mut(),
        )
    };
    if rc != 0 {
        return rc;
    }
    let value_name = wide(name);
    let data = wide("1");
    // SAFETY: `key` is open; `data` is `len` bytes long.
    unsafe {
        let rc = RegSetValueExW(
            key,
            value_name.as_ptr(),
            0,
            REG_SZ,
            data.as_ptr().cast(),
            (data.len() * 2) as u32,
        );
        RegCloseKey(key);
        rc
    }
}

/// Writes `<out>/id-<who>.json`, a marker file under %APPDATA%\S9Probe and a value under
/// HKCU\Software\S9Probe. Where the two markers really land is for the script to find out.
fn report_identity(who: &str, tag: &str, out: &Path) {
    let appdata = std::env::var("APPDATA").unwrap_or_default();
    let dir = PathBuf::from(&appdata).join("S9Probe");
    let marker = dir.join(format!("{tag}-{who}.txt"));
    let file_result = fs::create_dir_all(&dir)
        .and_then(|_| fs::write(&marker, who))
        .map(|_| "ok".to_string())
        .unwrap_or_else(|e| e.to_string());
    let reg_rc = write_reg_marker(&format!("{tag}-{who}"));
    let package = package_full_name();
    let json = format!(
        "{{\"who\":{},\"pid\":{},\"exe\":{},\"package\":{},\"appdata\":{},\"markerFile\":{},\"markerFileResult\":{},\"markerRegResult\":{}}}\n",
        json_str(who),
        std::process::id(),
        json_str(&self_exe()),
        package.as_deref().map(json_str).unwrap_or_else(|| "null".into()),
        json_str(&appdata),
        json_str(&marker.display().to_string()),
        json_str(&file_result),
        reg_rc
    );
    let _ = fs::write(out.join(format!("id-{who}.json")), json);
}

fn beat_forever(file: &Path, spawn_self: bool) -> ! {
    let mut n = 0u64;
    loop {
        n += 1;
        let mut line = format!("{n}");
        if spawn_self {
            // Can this process still start the exe it was started from (the old package folder)?
            let r = Command::new(self_exe())
                .arg("noop")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW)
                .status();
            line.push_str(&match r {
                Ok(s) => format!(" spawn=ok:{}", s.code().unwrap_or(-1)),
                Err(e) => format!(" spawn=err:{}", e.raw_os_error().unwrap_or(-1)),
            });
        }
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(file) {
            let _ = writeln!(f, "{line}");
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

fn launch(args: &[String]) -> i32 {
    let (policy, transport, tag, out) = (&args[0], &args[1], &args[2], PathBuf::from(&args[3]));
    let hold = args.get(4).map(|s| s == "hold").unwrap_or(false);
    let _ = fs::create_dir_all(&out);
    report_identity("launch", tag, &out);
    let Some(policy_value) = policy_value(policy) else {
        eprintln!("s9: unknown policy {policy}");
        return 2;
    };
    let command_line = format!(
        "\"{}\" hub {} {} \"{}\"{}",
        self_exe(),
        transport,
        tag,
        out.display(),
        if hold { " hold" } else { "" }
    );
    let attribute = policy_value.as_ref().map(|v| Attribute {
        id: PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY,
        value: (v as *const u32).cast(),
        size: std::mem::size_of::<u32>(),
    });
    match create_process(&command_line, attribute, 0) {
        Ok((process, pid)) => {
            let _ = fs::write(
                out.join("launch.txt"),
                format!("policy={policy} hub_pid={pid}\n"),
            );
            if hold {
                let file = out.join("beat-launch.txt");
                std::thread::spawn(move || beat_forever(&file, false));
            }
            wait(process) as i32
        }
        Err(e) => {
            let _ = fs::write(
                out.join("launch.txt"),
                format!("policy={policy} error={e}\n"),
            );
            eprintln!("s9: {e}");
            3
        }
    }
}

/// Runs one check command and returns its exit code.
/// - `direct`: a plain child with its output in a file.
/// - `conpty`: through `term_exe term` (the package's exe by its path in the install folder).
/// - `attr-<policy>`: `cmd.exe` created with that desktop-app policy, running the command.
fn run_check(transport: &str, name: &str, command_line: &str, out: &Path) -> (i64, String) {
    let log = out.join(format!("{name}.log"));
    std::env::set_var("NPM_CONFIG_PREFIX", npm_prefix());
    std::env::set_var("NPM_CONFIG_UPDATE_NOTIFIER", "false");
    std::env::set_var("PIP_DISABLE_PIP_VERSION_CHECK", "1");
    std::env::set_var("GH_NO_UPDATE_NOTIFIER", "1");
    std::env::remove_var("GH_TOKEN");
    std::env::remove_var("GITHUB_TOKEN");
    if let Some(policy) = transport.strip_prefix("attr-") {
        let Some(Some(value)) = policy_value(policy) else {
            return (-1, format!("unknown policy {policy}"));
        };
        let line = format!(
            "cmd.exe /d /s /c \"{command_line} > \"{}\" 2>&1\"",
            log.display()
        );
        let attribute = Attribute {
            id: PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY,
            value: (&value as *const u32).cast(),
            size: std::mem::size_of::<u32>(),
        };
        return match create_process(&line, Some(attribute), 0) {
            Ok((process, _)) => (i64::from(wait(process) as i32), String::new()),
            Err(e) => (-1, e),
        };
    }
    let mut cmd;
    if transport == "conpty" {
        cmd = Command::new(self_exe());
        cmd.arg("term").arg(&log).env("S9_TERM_CMD", command_line);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
    } else {
        let Ok(file) = fs::File::create(&log) else {
            return (-1, "cannot create the log".into());
        };
        let Ok(file2) = file.try_clone() else {
            return (-1, "cannot clone the log handle".into());
        };
        // Split "exe rest": every check line starts with an unquoted exe name or a quoted path.
        let (exe, rest) = split_exe(command_line);
        cmd = Command::new(exe);
        cmd.raw_arg(rest);
        cmd.stdin(Stdio::null()).stdout(file).stderr(file2);
    }
    cmd.creation_flags(CREATE_NO_WINDOW);
    match cmd.status() {
        Ok(s) => (i64::from(s.code().unwrap_or(-1)), String::new()),
        Err(e) => (-1, e.to_string()),
    }
}

fn npm_prefix() -> String {
    format!("{}\\npm", std::env::var("APPDATA").unwrap_or_default())
}

fn split_exe(line: &str) -> (&str, &str) {
    if let Some(rest) = line.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            return (&rest[..end], rest[end + 1..].trim_start());
        }
    }
    match line.find(' ') {
        Some(i) => (&line[..i], line[i + 1..].trim_start()),
        None => (line, ""),
    }
}

fn hub(args: &[String]) -> i32 {
    let (transport, tag, out) = (&args[0], &args[1], PathBuf::from(&args[2]));
    let hold = args.get(3).map(|s| s == "hold").unwrap_or(false);
    report_identity("hub", tag, &out);
    let me = self_exe();
    let o = out.display().to_string();

    // A copy of this exe that the script put outside the package (next to the run folders).
    let outside = out
        .parent()
        .map(|p| p.join("s9-outside.exe").display().to_string())
        .unwrap_or_default();

    if hold {
        // Check 7: children that should outlive an update of the package.
        let quiet = |c: &mut Command| {
            let _ = c
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        };
        let cmd_loop = |file: &str| {
            format!(
                "cmd.exe /d /c for /L %i in (1,1,100000) do @(echo %i>>\"{o}\\{file}\" & ping -n 2 127.0.0.1 >nul)"
            )
        };
        // An exe of the package, an exe outside it, and a plain cmd.exe.
        quiet(
            Command::new(&me)
                .arg("beat")
                .arg(out.join("beat-pkgimage.txt")),
        );
        quiet(
            Command::new(&outside)
                .arg("beat")
                .arg(out.join("beat-outimage.txt")),
        );
        let line = cmd_loop("beat-cmd.txt");
        let (exe, rest) = split_exe(&line);
        quiet(Command::new(exe).raw_arg(rest));
        // A shell under ConPTY, hosted by the package's exe and by the copy outside it.
        quiet(
            Command::new(&me)
                .arg("term")
                .arg(out.join("term-pkg.log"))
                .env("S9_TERM_CMD", cmd_loop("beat-ptycmd.txt")),
        );
        quiet(
            Command::new(&outside)
                .arg("term")
                .arg(out.join("term-out.log"))
                .env("S9_TERM_CMD", cmd_loop("beat-outptycmd.txt")),
        );
        beat_forever(&out.join("beat-hub.txt"), false);
    }

    let upper = tag.to_uppercase();
    let checks: Vec<(&str, String)> = vec![
        ("echo", format!("cmd.exe /d /c echo S9-ECHO-{tag}")),
        ("probe-pkg", format!("\"{me}\" probe pkg {tag} \"{o}\"")),
        (
            "probe-out",
            format!("\"{outside}\" probe out {tag} \"{o}\""),
        ),
        (
            "probe-cmdout",
            format!("cmd.exe /d /s /c \"\"{outside}\" probe cmdout {tag} \"{o}\"\""),
        ),
        (
            "npm",
            "cmd.exe /d /c npm install -g cowsay@1.6.0 --no-fund --no-audit".to_string(),
        ),
        (
            "pip",
            "cmd.exe /d /c python -m pip install --user --no-input --no-deps --force-reinstall cowsay==6.1"
                .to_string(),
        ),
        ("setx", format!("cmd.exe /d /c setx S9_SETX_{upper} 1")),
        ("gh-read", "cmd.exe /d /c gh auth status".to_string()),
        (
            "gh-write",
            format!("cmd.exe /d /c gh config set pager s9-{tag}"),
        ),
    ];
    let mut rows = Vec::new();
    // The same outside exe, created by the hub with each policy on the child itself.
    for policy in ["enable", "disable", "override", "inside"] {
        let line = format!("\"{outside}\" probe out-{policy} {tag} \"{o}\"");
        let value = policy_value(policy).flatten().unwrap_or(0);
        let attribute = Attribute {
            id: PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY,
            value: (&value as *const u32).cast(),
            size: std::mem::size_of::<u32>(),
        };
        let result = match create_process(&line, Some(attribute), 0) {
            Ok((process, _)) => format!("exit {}", wait(process)),
            Err(e) => e,
        };
        rows.push(format!(
            "{{\"name\":{},\"command\":{},\"exit\":0,\"error\":{},\"ms\":0}}",
            json_str(&format!("probe-out-{policy}")),
            json_str(&line),
            json_str(&result)
        ));
    }
    for (name, line) in &checks {
        let started = std::time::Instant::now();
        let (code, error) = run_check(transport, name, line, &out);
        rows.push(format!(
            "{{\"name\":{},\"command\":{},\"exit\":{},\"error\":{},\"ms\":{}}}",
            json_str(name),
            json_str(line),
            code,
            json_str(&error),
            started.elapsed().as_millis()
        ));
    }
    let json = format!(
        "{{\"transport\":{},\"tag\":{},\"checks\":[\n{}\n]}}\n",
        json_str(transport),
        json_str(tag),
        rows.join(",\n")
    );
    let _ = fs::write(out.join("hub.json"), json);
    0
}

fn probe(args: &[String]) -> i32 {
    let (who, tag, out) = (&args[0], &args[1], PathBuf::from(&args[2]));
    report_identity(who, tag, &out);
    println!("S9-PROBE-{who}-{tag}");
    if !who.starts_with("grand-") {
        // One level further down: is the policy inherited?
        let _ = Command::new(self_exe())
            .args(["probe", &format!("grand-{who}"), tag])
            .arg(&out)
            .stdin(Stdio::null())
            .status();
    }
    0
}

/// "faustian-term": runs %S9_TERM_CMD% under a pseudoconsole and copies its output to `log`.
fn term(args: &[String]) -> i32 {
    let log = PathBuf::from(&args[0]);
    let command_line = std::env::var("S9_TERM_CMD").unwrap_or_default();
    let (mut in_read, mut in_write, mut out_read, mut out_write): (Handle, Handle, Handle, Handle) =
        (null_mut(), null_mut(), null_mut(), null_mut());
    let mut hpc: Handle = null_mut();
    // SAFETY: plain Win32 calls with valid out pointers; handles are closed below.
    unsafe {
        if CreatePipe(&mut in_read, &mut in_write, null(), 0) == 0
            || CreatePipe(&mut out_read, &mut out_write, null(), 0) == 0
        {
            let _ = fs::write(&log, format!("s9 term: CreatePipe: {}\n", GetLastError()));
            return 90;
        }
        let hr = CreatePseudoConsole(Coord { x: 200, y: 50 }, in_read, out_write, 0, &mut hpc);
        if hr != 0 {
            let _ = fs::write(&log, format!("s9 term: CreatePseudoConsole: {hr:#x}\n"));
            return 91;
        }
        // The pseudoconsole holds its own copies of these two ends.
        CloseHandle(in_read);
        CloseHandle(out_write);
    }

    let out_read_addr = out_read as usize;
    let log_for_reader = log.clone();
    let reader = std::thread::spawn(move || {
        let handle = out_read_addr as Handle;
        let mut all = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            let mut n: u32 = 0;
            // SAFETY: `buf` is writable for its length; `handle` stays open until this thread ends.
            let ok = unsafe {
                ReadFile(
                    handle,
                    buf.as_mut_ptr(),
                    buf.len() as u32,
                    &mut n,
                    null_mut(),
                )
            };
            if ok == 0 || n == 0 {
                break;
            }
            all.extend_from_slice(&buf[..n as usize]);
        }
        let _ = fs::write(&log_for_reader, &all);
    });

    let attribute = Attribute {
        id: PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE,
        value: hpc.cast_const(),
        size: std::mem::size_of::<Handle>(),
    };
    let code = match create_process(&command_line, Some(attribute), STARTF_USESTDHANDLES) {
        Ok((process, _)) => wait(process) as i32,
        Err(e) => {
            eprintln!("s9 term: {e}");
            92
        }
    };
    // SAFETY: the handles are ours. Closing the pseudoconsole ends the output pipe, which ends the reader.
    unsafe {
        ClosePseudoConsole(hpc);
        CloseHandle(in_write);
    }
    let _ = reader.join();
    unsafe { CloseHandle(out_read) };
    if code == 92 {
        let _ = fs::write(&log, "s9 term: CreateProcessW failed\n");
    }
    code
}

pub fn main() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest = args.get(1..).unwrap_or(&[]);
    match (args.first().map(String::as_str), rest.len()) {
        (Some("launch"), 4..) => launch(rest),
        (Some("hub"), 3..) => hub(rest),
        (Some("probe"), 3..) => probe(rest),
        (Some("term"), 1..) => term(rest),
        (Some("beat"), 1..) => beat_forever(Path::new(&rest[0]), true),
        (Some("noop"), _) => 0,
        (Some("version"), _) => {
            println!(
                "s9 {} package={}",
                env!("CARGO_PKG_VERSION"),
                package_full_name().unwrap_or_else(|| "none".into())
            );
            0
        }
        (None, _) => {
            // Started from the Start menu or by the certification kit: a hello-world that stays a moment.
            println!("Faustian Preview (S9 hello-world)");
            std::thread::sleep(std::time::Duration::from_secs(20));
            0
        }
        _ => {
            eprintln!("s9: bad arguments");
            2
        }
    }
}
