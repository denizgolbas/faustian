//! The Windows named pipe, with the owner check of plan/11 §6.1: before writing anything, the
//! client asks for the pipe server's process (`GetNamedPipeServerProcessId`), reads that process
//! token's user SID and compares it with its own. Another user who created the pipe name first (a
//! squatter) is refused as `wrong-owner` and learns nothing. The check fails closed: a server
//! process that cannot be opened or read counts as someone else's. (Ported from
//! `spikes/nf7db4/cli/src/win.rs`, where a second local user squatting the name was refused on
//! x64 and arm64 runners.)

use crate::LinkError;
use std::ffi::c_void;
use std::os::windows::io::AsRawHandle;
use std::ptr::null_mut;
use std::time::Duration;
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_PIPE_BUSY, FALSE, HANDLE, LocalFree};
use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows_sys::Win32::Security::{
    EqualSid, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows_sys::Win32::System::Pipes::GetNamedPipeServerProcessId;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};

/// How long to wait for a free instance when every instance of the pipe is busy.
const BUSY_FOR: Duration = Duration::from_secs(5);

/// Opens the pipe and checks its owner.
pub async fn connect(name: &str) -> Result<NamedPipeClient, LinkError> {
    let deadline = tokio::time::Instant::now() + BUSY_FOR;
    let pipe = loop {
        match ClientOptions::new().open(name) {
            Ok(p) => break p,
            Err(e)
                if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32)
                    && tokio::time::Instant::now() < deadline =>
            {
                // Every instance is taken; the hub makes a new one as it accepts. A short wait is
                // what WaitNamedPipe would do, without blocking the runtime.
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(LinkError::NotRunning(format!("no hub at {name}: {e}")));
            }
            Err(e) => return Err(LinkError::Io(e)),
        }
    };
    check_owner(&pipe)?;
    Ok(pipe)
}

/// Refuses a pipe whose server process does not run as this process's user.
pub fn check_owner(pipe: &impl AsRawHandle) -> Result<(), LinkError> {
    let pipe = pipe.as_raw_handle() as HANDLE;
    let refuse = |why: String| LinkError::WrongOwner(format!("the hub's pipe is not ours ({why})"));
    let mut pid = 0u32;
    // SAFETY: `pipe` is a live pipe client handle.
    if unsafe { GetNamedPipeServerProcessId(pipe, &mut pid) } == 0 {
        return Err(refuse(format!(
            "no server process id, error {}",
            last_error()
        )));
    }
    // SAFETY: a plain handle query; the handle is closed below.
    let server = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid) };
    if server.is_null() {
        return Err(refuse(format!(
            "cannot open server process {pid}, error {}",
            last_error()
        )));
    }
    let theirs = token_user(server);
    // SAFETY: closing the handle opened above.
    unsafe { CloseHandle(server) };
    let theirs = theirs.map_err(refuse)?;
    // SAFETY: GetCurrentProcess returns a pseudo handle that needs no closing.
    let ours = token_user(unsafe { GetCurrentProcess() })
        .map_err(|e| LinkError::Io(std::io::Error::other(e)))?;
    // SAFETY: both buffers hold TOKEN_USER structures written by GetTokenInformation.
    let same = unsafe {
        let a = &*(theirs.as_ptr().cast::<TOKEN_USER>());
        let b = &*(ours.as_ptr().cast::<TOKEN_USER>());
        EqualSid(a.User.Sid, b.User.Sid) != 0
    };
    if same {
        Ok(())
    } else {
        Err(refuse(format!(
            "server process {pid} runs as {}, we run as {}",
            sid_text(&theirs),
            sid_text(&ours)
        )))
    }
}

/// The TOKEN_USER of a process's token, in a u64 buffer (so it is aligned for TOKEN_USER).
fn token_user(process: HANDLE) -> Result<Vec<u64>, String> {
    let mut token: HANDLE = null_mut();
    // SAFETY: `process` is a live handle; `token` receives a new handle, closed below.
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
        return Err(format!("OpenProcessToken failed, error {}", last_error()));
    }
    let mut len = 0u32;
    // SAFETY: the first call only reports the size.
    unsafe { GetTokenInformation(token, TokenUser, null_mut(), 0, &mut len) };
    let mut buf = vec![0u64; (len as usize).max(64).div_ceil(8)];
    let size = (buf.len() * 8) as u32;
    // SAFETY: `buf` has `size` writable bytes.
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            buf.as_mut_ptr().cast::<c_void>(),
            size,
            &mut len,
        )
    };
    let err = last_error();
    // SAFETY: closing the token handle opened above.
    unsafe { CloseHandle(token) };
    if ok == 0 {
        return Err(format!("GetTokenInformation failed, error {err}"));
    }
    Ok(buf)
}

fn sid_text(user: &[u64]) -> String {
    // SAFETY: `user` holds a TOKEN_USER written by GetTokenInformation.
    let tu = unsafe { &*(user.as_ptr().cast::<TOKEN_USER>()) };
    let mut p: *mut u16 = null_mut();
    // SAFETY: the SID lives as long as `user`; the string is freed with LocalFree below.
    if unsafe { ConvertSidToStringSidW(tu.User.Sid, &mut p) } == 0 || p.is_null() {
        return "?".into();
    }
    let mut n = 0;
    // SAFETY: the API returns a NUL-terminated wide string.
    let text = unsafe {
        while *p.add(n) != 0 {
            n += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
    };
    // SAFETY: `p` was allocated by ConvertSidToStringSidW with LocalAlloc.
    unsafe { LocalFree(p.cast()) };
    text
}

fn last_error() -> i32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}
