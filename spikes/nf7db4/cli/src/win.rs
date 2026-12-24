//! Windows parts: the pipe-server owner check (CLI-0.5), Ctrl+C (CLI-0.4), UTF-8 output, the MSIX
//! alias breakaway probe and a ConPTY runner so cmd.exe and PowerShell can be tested as a person
//! sees them. Not part of a release CLI; the test hooks only.

use crate::codes::WORD_WRONG_OWNER;
use crate::link::{LinkError, Wire};
use faustian_proto::ErrorCode;
use std::ffi::c_void;
use std::fs::File;
use std::os::windows::io::AsRawHandle;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{CloseHandle, FALSE, HANDLE, TRUE};
use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows_sys::Win32::Security::{
    EqualSid, GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER,
};
use windows_sys::Win32::System::Console::{
    GetConsoleOutputCP, SetConsoleCtrlHandler, SetConsoleOutputCP,
};
use windows_sys::Win32::System::Pipes::{GetNamedPipeServerProcessId, PeekNamedPipe};
use windows_sys::Win32::System::Threading::{
    ExitProcess, GetCurrentProcess, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION,
};

/// The user SID (as a TOKEN_USER buffer) of a process token.
fn token_user_of(process: HANDLE) -> Result<Vec<u8>, String> {
    let mut token: HANDLE = null_mut();
    // SAFETY: `process` is a live handle; `token` receives a new handle that is closed below.
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
        return Err(format!("OpenProcessToken failed ({})", last_error()));
    }
    let mut len = 0u32;
    // SAFETY: the first call only reports the size.
    unsafe { GetTokenInformation(token, TokenUser, null_mut(), 0, &mut len) };
    let mut buf = vec![0u8; len.max(64) as usize];
    // SAFETY: `buf` has `len` writable bytes.
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            buf.as_mut_ptr().cast::<c_void>(),
            len,
            &mut len,
        )
    };
    let err = last_error();
    // SAFETY: closing the token handle opened above.
    unsafe { CloseHandle(token) };
    if ok == 0 {
        return Err(format!("GetTokenInformation failed ({err})"));
    }
    Ok(buf)
}

fn last_error() -> u32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32
}

fn sid_text(user: &[u8]) -> String {
    // SAFETY: `user` holds a TOKEN_USER written by GetTokenInformation.
    let tu = unsafe { &*(user.as_ptr().cast::<TOKEN_USER>()) };
    let mut p: *mut u16 = null_mut();
    // SAFETY: Sid is valid for the lifetime of `user`; the string is freed by LocalFree in a real build.
    if unsafe { ConvertSidToStringSidW(tu.User.Sid, &mut p) } == 0 || p.is_null() {
        return "?".into();
    }
    let mut n = 0;
    // SAFETY: the API returns a NUL-terminated wide string.
    unsafe {
        while *p.add(n) != 0 {
            n += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
    }
}

/// Refuses a pipe whose server process does not run as the same user (plan/11 §6.1, F3).
/// Nothing has been written to the pipe when this runs.
pub fn check_pipe_owner(pipe: &File) -> Result<(), LinkError> {
    if crate::hooks::var("FAUSTIAN_TEST_SKIP_OWNER_CHECK").is_some() {
        return Ok(());
    }
    let refuse = |why: String| {
        LinkError::new(
            crate::codes::exit(ErrorCode::Refused),
            WORD_WRONG_OWNER,
            format!("not connecting: the pipe's server is not ours ({why})"),
        )
    };
    let mut pid = 0u32;
    // SAFETY: the handle is a live pipe client handle.
    if unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle() as HANDLE, &mut pid) } == 0 {
        return Err(refuse(format!("no server pid ({})", last_error())));
    }
    // SAFETY: plain handle query; the handle is closed below.
    let server = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid) };
    if server.is_null() {
        // Another user's process cannot be opened: fail closed.
        return Err(refuse(format!(
            "cannot open server pid {pid}, error {}",
            last_error()
        )));
    }
    let theirs = token_user_of(server);
    // SAFETY: closing the handle opened above.
    unsafe { CloseHandle(server) };
    let theirs = theirs.map_err(refuse)?;
    // SAFETY: GetCurrentProcess returns a pseudo handle that needs no closing.
    let ours = token_user_of(unsafe { GetCurrentProcess() })
        .map_err(|e| LinkError::coded(ErrorCode::Failed, e))?;
    // SAFETY: both buffers hold TOKEN_USER structures.
    let same = unsafe {
        let a = &*(theirs.as_ptr().cast::<TOKEN_USER>());
        let b = &*(ours.as_ptr().cast::<TOKEN_USER>());
        EqualSid(a.User.Sid, b.User.Sid) != 0
    };
    if same {
        Ok(())
    } else {
        Err(refuse(format!(
            "server pid {pid} runs as {}, we run as {}",
            sid_text(&theirs),
            sid_text(&ours)
        )))
    }
}

unsafe extern "system" fn on_ctrl(kind: u32) -> i32 {
    // CTRL_C_EVENT = 0, CTRL_BREAK_EVENT = 1
    if kind == 0 || kind == 1 {
        // Test hook: leave a note of the exit code, since a parent shell may hide it.
        if let Some(f) = crate::hooks::var("FAUSTIAN_TEST_EXITFILE") {
            let _ = std::fs::write(f, "130");
        }
        // SAFETY: ExitProcess ends the process; it is what a console app is allowed to do here.
        unsafe { ExitProcess(130) };
    }
    FALSE
}

pub fn install_ctrl_c() {
    // SAFETY: registering a handler routine that lives for the whole process.
    unsafe { SetConsoleCtrlHandler(Some(on_ctrl), TRUE) };
}

/// Prints Turkish text after setting the console output code page to UTF-8, restoring it after.
pub fn tr_with_utf8_code_page() -> i32 {
    // SAFETY: plain console calls.
    let before = unsafe { GetConsoleOutputCP() };
    unsafe { SetConsoleOutputCP(65001) };
    println!("Çalışıyor: şğüöıİ — Türkçe sohbet, öğleden sonra");
    use std::io::Write;
    let _ = std::io::stdout().flush();
    unsafe { SetConsoleOutputCP(before) };
    0
}

pub fn whoami() -> i32 {
    // SAFETY: pseudo handle.
    match token_user_of(unsafe { GetCurrentProcess() }) {
        Ok(t) => {
            println!("{}", sid_text(&t));
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

// ---------------------------------------------------------------------------------------------
// MSIX alias breakaway probe (CLI-0.4)

/// The package full name of this process, empty when it has no package identity.
fn package_full_name() -> String {
    use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
    let mut len = 0u32;
    // SAFETY: a null buffer with length 0 asks for the size.
    let rc = unsafe { GetCurrentPackageFullName(&mut len, null_mut()) };
    if rc != 122 {
        return String::new();
    }
    let mut buf = vec![0u16; len as usize];
    // SAFETY: `buf` holds `len` units.
    let rc = unsafe { GetCurrentPackageFullName(&mut len, buf.as_mut_ptr()) };
    if rc != 0 {
        return String::new();
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// `__probe-child <dir> <tag>`: writes where it runs, whether it has a package identity, and a file
/// under %APPDATA% (virtualised when the process is still inside the package).
pub fn probe_child(args: &[String]) -> i32 {
    let dir = std::path::PathBuf::from(args.first().cloned().unwrap_or_default());
    let tag = args.get(1).cloned().unwrap_or_else(|| "x".into());
    let appdata = std::env::var("APPDATA").unwrap_or_default();
    let real = std::path::Path::new(&appdata).join("NF7Probe");
    let _ = std::fs::create_dir_all(&real);
    let marker = real.join(format!("{tag}.txt"));
    let _ = std::fs::write(&marker, "written by the probe child\n");
    let _ = std::fs::create_dir_all(&dir);
    let report = format!(
        "tag={tag}\npackage={}\nexe={}\nmarker={}\n",
        package_full_name(),
        std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_default(),
        marker.display()
    );
    let _ = std::fs::write(dir.join(format!("{tag}.child.txt")), report);
    0
}

/// `__spawn-probe <dir>`: what the alias-started exe sees, and whether a child it starts (the way a
/// future `faustian daemon start` would start the hub) stays inside the package. Two children: a plain
/// one, and one started with the desktop-app breakaway policy that 2n1p85 measured.
pub fn spawn_probe(args: &[String]) -> i32 {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    let dir = args.first().cloned().unwrap_or_else(|| ".".into());
    let exe = std::env::current_exe().unwrap_or_default();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(
        std::path::Path::new(&dir).join("parent.txt"),
        format!("package={}\nexe={}\n", package_full_name(), exe.display()),
    );
    // 1. plain child: inherits whatever the parent has.
    let plain = Command::new(&exe)
        .args(["__probe-child", &dir, "plain"])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .status();
    // 2. child with PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY = ENABLE_PROCESS_TREE breakaway.
    let broke = create_breakaway(&format!(
        "\"{}\" __probe-child \"{}\" breakaway",
        exe.display(),
        dir
    ));
    // 3. what a hub is: an exe from OUTSIDE the package (node), started plain and with the policy. It writes a
    // folder that is new to the real profile, so a virtualised write is told from a real one.
    let node = args.get(1).cloned().unwrap_or_default();
    let js = "const p=require('path').join(process.env.APPDATA,'NF7Probe');require('fs').mkdirSync(p,{recursive:true});require('fs').writeFileSync(p+'/TAG.txt','node')";
    let mut node_note = String::new();
    if !node.is_empty() {
        let plain_node = Command::new(&node)
            .args(["-e", &js.replace("TAG", "node-plain")])
            .creation_flags(0x0800_0000)
            .status();
        let enable_node = create_breakaway(&format!(
            "\"{}\" -e \"{}\"",
            node,
            js.replace("TAG", "node-enable").replace('"', "\\\"")
        ));
        node_note = format!(
            "; node plain {:?}, node enable {:?}",
            plain_node.map(|s| s.code()),
            enable_node
        );
    }
    println!(
        "plain child exit {:?}; breakaway child {}{node_note}",
        plain.map(|s| s.code()),
        match broke {
            Ok(code) => format!("exit {code}"),
            Err(e) => format!("not started: {e}"),
        }
    );
    0
}

fn create_breakaway(command_line: &str) -> Result<u32, String> {
    use windows_sys::Win32::System::Threading::{
        CreateProcessW, DeleteProcThreadAttributeList, GetExitCodeProcess,
        InitializeProcThreadAttributeList, UpdateProcThreadAttribute, WaitForSingleObject,
        EXTENDED_STARTUPINFO_PRESENT, LPPROC_THREAD_ATTRIBUTE_LIST, PROCESS_INFORMATION,
        STARTUPINFOEXW,
    };
    const PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY: usize = 0x0002_0012;
    const BREAKAWAY_ENABLE_PROCESS_TREE: u32 = 0x1; // 0x2 is DISABLE_PROCESS_TREE
    let mut policy: u32 = BREAKAWAY_ENABLE_PROCESS_TREE;
    let mut size = 0usize;
    // SAFETY: the first call reports the needed size.
    unsafe { InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut size) };
    let mut list_buf = vec![0u8; size];
    let list = list_buf.as_mut_ptr().cast::<c_void>() as LPPROC_THREAD_ATTRIBUTE_LIST;
    // SAFETY: `list` points at `size` writable bytes; `policy` outlives the process creation below.
    unsafe {
        if InitializeProcThreadAttributeList(list, 1, 0, &mut size) == 0 {
            return Err(format!(
                "InitializeProcThreadAttributeList {}",
                last_error()
            ));
        }
        if UpdateProcThreadAttribute(
            list,
            0,
            PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY,
            (&mut policy as *mut u32).cast::<c_void>(),
            std::mem::size_of::<u32>(),
            null_mut(),
            null(),
        ) == 0
        {
            return Err(format!("UpdateProcThreadAttribute {}", last_error()));
        }
    }
    // SAFETY: all-zero is valid for these plain structs.
    let mut si: STARTUPINFOEXW = unsafe { std::mem::zeroed() };
    si.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
    si.lpAttributeList = list;
    let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
    let mut cmd: Vec<u16> = command_line
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: every pointer is valid for the call; `cmd` is writable and NUL terminated.
    let ok = unsafe {
        CreateProcessW(
            null(),
            cmd.as_mut_ptr(),
            null(),
            null(),
            FALSE,
            EXTENDED_STARTUPINFO_PRESENT | 0x0800_0000,
            null(),
            null(),
            &si.StartupInfo,
            &mut pi,
        )
    };
    let err = last_error();
    // SAFETY: the list was initialised above.
    unsafe { DeleteProcThreadAttributeList(list) };
    if ok == 0 {
        return Err(format!("CreateProcessW {err}"));
    }
    let mut code = 0u32;
    // SAFETY: handles from CreateProcessW, closed after use.
    unsafe {
        WaitForSingleObject(pi.hProcess, 30_000);
        GetExitCodeProcess(pi.hProcess, &mut code);
        CloseHandle(pi.hThread);
        CloseHandle(pi.hProcess);
    }
    Ok(code)
}

// ---------------------------------------------------------------------------------------------
// ConPTY runner

/// `__conpty --out FILE [--ctrlc-after MS] [--timeout S] -- <command line>`: runs the command line
/// under a pseudo console (what cmd.exe or PowerShell show a person), optionally types Ctrl+C
/// (byte 0x03) after some milliseconds, writes the raw output bytes to FILE and prints the exit code.
pub fn conpty(args: &[String]) -> i32 {
    use std::io::{Read, Write};
    use windows_sys::Win32::System::Console::{
        ClosePseudoConsole, CreatePseudoConsole, COORD, HPCON,
    };
    use windows_sys::Win32::System::Pipes::CreatePipe;
    use windows_sys::Win32::System::Threading::{
        CreateProcessW, DeleteProcThreadAttributeList, GetExitCodeProcess,
        InitializeProcThreadAttributeList, UpdateProcThreadAttribute, WaitForSingleObject,
        EXTENDED_STARTUPINFO_PRESENT, LPPROC_THREAD_ATTRIBUTE_LIST, PROCESS_INFORMATION,
        STARTUPINFOEXW,
    };
    const PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE: usize = 0x0002_0016;
    let mut out = String::new();
    let mut ctrlc_after: Option<u64> = None;
    let mut timeout = 30u32;
    let mut i = 0;
    let mut cmdline = String::new();
    while i < args.len() {
        match args[i].as_str() {
            "--out" => {
                i += 1;
                out = args.get(i).cloned().unwrap_or_default();
            }
            "--ctrlc-after" => {
                i += 1;
                ctrlc_after = args.get(i).and_then(|s| s.parse().ok());
            }
            "--timeout" => {
                i += 1;
                timeout = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(30);
            }
            "--" => {
                cmdline = args[i + 1..].join(" ");
                break;
            }
            _ => {}
        }
        i += 1;
    }
    let (mut in_read, mut in_write, mut out_read, mut out_write): (HANDLE, HANDLE, HANDLE, HANDLE) =
        (null_mut(), null_mut(), null_mut(), null_mut());
    // SAFETY: the four handles are written by CreatePipe and closed below.
    unsafe {
        if CreatePipe(&mut in_read, &mut in_write, null(), 0) == 0
            || CreatePipe(&mut out_read, &mut out_write, null(), 0) == 0
        {
            eprintln!("CreatePipe {}", last_error());
            return 1;
        }
    }
    let mut hpc: HPCON = Default::default();
    // SAFETY: valid pipe ends; the pseudo console is closed below.
    let hr =
        unsafe { CreatePseudoConsole(COORD { X: 120, Y: 30 }, in_read, out_write, 0, &mut hpc) };
    if hr != 0 {
        eprintln!("CreatePseudoConsole {hr:#x}");
        return 1;
    }
    // SAFETY: the pseudo console holds its own copies of these two ends.
    unsafe {
        CloseHandle(in_read);
        CloseHandle(out_write);
    }
    let mut size = 0usize;
    // SAFETY: size query, then the list is built in a buffer of that size.
    unsafe { InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut size) };
    let mut list_buf = vec![0u8; size];
    let list = list_buf.as_mut_ptr().cast::<c_void>() as LPPROC_THREAD_ATTRIBUTE_LIST;
    // SAFETY: `list` has `size` bytes; `hpc` outlives the process creation.
    unsafe {
        InitializeProcThreadAttributeList(list, 1, 0, &mut size);
        UpdateProcThreadAttribute(
            list,
            0,
            PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE,
            hpc as *const c_void,
            std::mem::size_of::<HPCON>(),
            null_mut(),
            null(),
        );
    }
    // SAFETY: all-zero is valid for these structs.
    let mut si: STARTUPINFOEXW = unsafe { std::mem::zeroed() };
    si.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
    // Without this flag (and no handles) the child would inherit OUR redirected standard handles and
    // print to them instead of to the pseudo console.
    si.StartupInfo.dwFlags = 0x0000_0100; // STARTF_USESTDHANDLES
    si.lpAttributeList = list;
    let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
    let mut cmd: Vec<u16> = cmdline.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: valid pointers; `cmd` is writable.
    let ok = unsafe {
        CreateProcessW(
            null(),
            cmd.as_mut_ptr(),
            null(),
            null(),
            FALSE,
            EXTENDED_STARTUPINFO_PRESENT,
            null(),
            null(),
            &si.StartupInfo,
            &mut pi,
        )
    };
    if ok == 0 {
        eprintln!("CreateProcessW {} for: {cmdline}", last_error());
        return 1;
    }
    // The reader copies the pseudo console's output until the pipe ends.
    let reader = {
        use std::os::windows::io::FromRawHandle;
        // SAFETY: `out_read` is an owned pipe handle; File takes it over.
        let mut f = unsafe { File::from_raw_handle(out_read) };
        std::thread::spawn(move || {
            let mut all = Vec::new();
            let mut buf = [0u8; 4096];
            while let Ok(n) = f.read(&mut buf) {
                if n == 0 {
                    break;
                }
                all.extend_from_slice(&buf[..n]);
            }
            all
        })
    };
    if let Some(ms) = ctrlc_after {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        use std::os::windows::io::FromRawHandle;
        // SAFETY: `in_write` is owned; File takes it over (the pipe closes with it).
        let mut f = unsafe { File::from_raw_handle(in_write) };
        let _ = f.write_all(&[0x03]);
        let _ = f.flush();
        std::mem::forget(f);
    }
    let mut code = 0u32;
    // SAFETY: process handle from CreateProcessW.
    let waited = unsafe {
        let w = WaitForSingleObject(pi.hProcess, timeout * 1000);
        GetExitCodeProcess(pi.hProcess, &mut code);
        w
    };
    // ConPTY paints its screen asynchronously: closing at once loses what the program printed.
    std::thread::sleep(std::time::Duration::from_millis(1500));
    // Closing the pseudo console ends the output pipe; do it from a thread, it can block on draining.
    let closer = std::thread::spawn(move || {
        // SAFETY: closing the pseudo console once.
        unsafe { ClosePseudoConsole(hpc) };
    });
    let bytes = reader.join().unwrap_or_default();
    let _ = closer.join();
    // SAFETY: freeing what was allocated above.
    unsafe {
        DeleteProcThreadAttributeList(list);
        CloseHandle(pi.hThread);
        CloseHandle(pi.hProcess);
    }
    if !out.is_empty() {
        let _ = std::fs::write(&out, &bytes);
    }
    println!("exit={code} timed_out={}", waited != 0);
    0
}

/// A named pipe as a `Wire`: reads wait by polling PeekNamedPipe, so no thread is ever blocked in ReadFile.
pub struct PipeWire(pub File);

impl Wire for PipeWire {
    fn write_all(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        std::io::Write::write_all(&mut self.0, bytes)
    }

    fn read_some(
        &mut self,
        buf: &mut [u8],
        timeout: std::time::Duration,
    ) -> std::io::Result<Option<usize>> {
        let until = std::time::Instant::now() + timeout;
        let mut spins = 0u32;
        loop {
            let mut avail = 0u32;
            // SAFETY: the handle is a live pipe handle; only the available-bytes count is asked for.
            let ok = unsafe {
                PeekNamedPipe(
                    self.0.as_raw_handle() as HANDLE,
                    null_mut(),
                    0,
                    null_mut(),
                    &mut avail,
                    null_mut(),
                )
            };
            if ok == 0 {
                return Ok(Some(0)); // broken pipe: the server closed
            }
            if avail > 0 {
                let n = (avail as usize).min(buf.len());
                return std::io::Read::read(&mut self.0, &mut buf[..n]).map(Some);
            }
            if std::time::Instant::now() >= until {
                return Ok(None);
            }
            spins += 1;
            if spins < 200 {
                std::thread::yield_now();
            } else {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
    }
}
