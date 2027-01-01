//! Windows: the agent's process, started here rather than by `tokio::process` (o29j8t).
//!
//! Two things the standard start cannot be asked for:
//! - Only the agent's own three pipe ends go to it. The process is made with handle inheritance
//!   on, as its standard handles need, but limited to those three
//!   (`PROC_THREAD_ATTRIBUTE_HANDLE_LIST`): no other handle of the hub's that happens to be
//!   inheritable (its own standard handles, the pipe the window's key came on) reaches it. The
//!   standard start lets every inheritable handle through.
//! - Its job ([`Job`]): it is made suspended, put in the job, and only then let run, so
//!   everything it ever starts is in the job from its first instruction. The job allows no
//!   breakaway, so `CREATE_BREAKAWAY_FROM_JOB` fails for anything in it, and a detached process
//!   (`DETACHED_PROCESS`) or one whose parent ended stays in it. Where the job cannot take it
//!   (an older system that does not nest jobs, inside a job that forbids it), it runs without
//!   one, and says so ([`Spawned::job`]).
//!
//! faustian-term starts a terminal's program on its own as well (`faustian-term::win`), with
//! inheritance off altogether: its console is given by attribute, it inherits no handle.
//!
//! A batch file (`.cmd`, `.bat`) is not started: Windows would run it through `cmd.exe`, which
//! reads its arguments again by rules of its own.

use crate::spec::AgentSpec;
use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::sync::Arc;
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use windows_sys::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_READ_ATTRIBUTES, FILE_WRITE_ATTRIBUTES, OPEN_EXISTING,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob,
    JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JobObjectBasicAccountingInformation,
    QueryInformationJobObject, TerminateJobObject,
};
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessW,
    DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT, GetExitCodeProcess, INFINITE,
    InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST, OpenProcess,
    PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROCESS_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
    ResumeThread, STARTF_USESTDHANDLES, STARTUPINFOEXW, TerminateProcess,
    UpdateProcThreadAttribute, WaitForSingleObject,
};

/// A job object: the processes of one agent, and everything they start.
///
/// It has no limits: in particular no `JOB_OBJECT_LIMIT_BREAKAWAY_OK`, so no process in it can
/// start one outside it, and no `KILL_ON_JOB_CLOSE`, so letting it go ends nothing.
#[derive(Debug)]
pub struct Job(OwnedHandle);

/// The same job, not an equal one.
impl PartialEq for Job {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for Job {}

impl Job {
    pub fn new() -> io::Result<Job> {
        // SAFETY: no attributes, no name.
        let h = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if h.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: CreateJobObjectW gave this handle to this process; it is owned once.
        Ok(Job(unsafe { OwnedHandle::from_raw_handle(h as RawHandle) }))
    }

    /// Whether process `pid` is in this job (or a job under it). An error when it cannot be
    /// opened (it ended, or it is not this user's).
    pub fn holds(&self, pid: u32) -> io::Result<bool> {
        let process = open_process(pid)?;
        let mut is: windows_sys::core::BOOL = 0;
        // SAFETY: both handles are open; `is` is an out-pointer.
        if unsafe { IsProcessInJob(raw(&process), raw(&self.0), &mut is) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(is != 0)
    }

    /// How many of its processes are running.
    pub fn active(&self) -> u32 {
        // SAFETY: zeroed is a valid JOBOBJECT_BASIC_ACCOUNTING_INFORMATION.
        let mut info: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: the job handle is open; the buffer is the size given.
        let ok = unsafe {
            QueryInformationJobObject(
                raw(&self.0),
                JobObjectBasicAccountingInformation,
                (&raw mut info).cast(),
                std::mem::size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 { 0 } else { info.ActiveProcesses }
    }

    /// Ends every process in it.
    pub fn terminate(&self) {
        // SAFETY: the job handle is open.
        unsafe { TerminateJobObject(raw(&self.0), 1) };
    }
}

/// Process `pid`, opened to be asked about (not to be changed).
pub fn open_process(pid: u32) -> io::Result<OwnedHandle> {
    // SAFETY: no handle is inherited; checked.
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if h.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: OpenProcess gave this handle to this process; it is owned once.
    Ok(unsafe { OwnedHandle::from_raw_handle(h as RawHandle) })
}

fn raw(h: &OwnedHandle) -> HANDLE {
    h.as_raw_handle() as HANDLE
}

/// What [`spawn`] gives: the process and the hub's ends of its standard handles.
pub(crate) struct Spawned {
    pub pid: u32,
    pub process: Arc<OwnedHandle>,
    pub stdin: NamedPipeServer,
    pub stdout: NamedPipeServer,
    pub stderr: NamedPipeServer,
    /// The spec's job, when the process is in it.
    pub job: Option<Arc<Job>>,
}

/// Starts `spec`'s program with environment `env` (all of it: nothing of the hub's is added).
/// In a runtime (its pipes are the runtime's).
pub(crate) fn spawn(spec: &AgentSpec, env: &[(OsString, OsString)]) -> io::Result<Spawned> {
    let ext = spec.executable.extension().map(|e| e.to_ascii_lowercase());
    if ext.as_deref().is_some_and(|e| e == "cmd" || e == "bat") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "{} is a batch file, which Faustian does not start as an agent: Windows would \
                 run it through cmd.exe, which reads its arguments again by rules of its own. \
                 Point the agent at the program it wraps instead (node.exe and the script).",
                spec.executable.display()
            ),
        ));
    }
    let (stdin, child_in) = pipe(Way::ToChild)?;
    let (stdout, child_out) = pipe(Way::FromChild)?;
    let (stderr, child_err) = pipe(Way::FromChild)?;
    // The handle list holds pointers to this array: it lives until the process is made.
    let handles: [HANDLE; 3] = [raw(&child_in), raw(&child_out), raw(&child_err)];
    let mut attrs = Attributes::handle_list(&handles)?;

    let app = spec
        .executable
        .is_absolute()
        .then(|| wide(spec.executable.as_os_str()));
    let mut line = command_line(spec.executable.as_os_str(), &spec.args);
    let mut block = environment_block(env);
    let cwd = wide(spec.cwd.as_os_str());

    // SAFETY: zeroed is a valid STARTUPINFOEXW; the fields that matter are set below.
    let mut si: STARTUPINFOEXW = unsafe { std::mem::zeroed() };
    si.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
    si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    si.StartupInfo.hStdInput = handles[0];
    si.StartupInfo.hStdOutput = handles[1];
    si.StartupInfo.hStdError = handles[2];
    si.lpAttributeList = attrs.ptr();

    let mut flags = EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT | CREATE_NO_WINDOW;
    if spec.job.is_some() {
        flags |= CREATE_SUSPENDED;
    }
    // SAFETY: zeroed is a valid PROCESS_INFORMATION, filled in by CreateProcessW.
    let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: every buffer is NUL-terminated and lives across the call; the attribute list and
    // the handles it names are open. Inheritance is on, limited by the list to `handles`.
    let made = unsafe {
        CreateProcessW(
            app.as_ref().map_or(std::ptr::null(), |a| a.as_ptr()),
            line.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
            flags,
            block.as_mut_ptr() as *const _,
            cwd.as_ptr(),
            &si.StartupInfo,
            &mut pi,
        )
    };
    let made = if made == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    };
    // Its ends are its own now (or nobody's): the hub keeps none, so the hub's ends see the end
    // when the agent's go.
    drop(attrs);
    drop((child_in, child_out, child_err));
    made?;
    // SAFETY: CreateProcessW gave these two handles to this process; each is owned once.
    let (process, thread) = unsafe {
        (
            OwnedHandle::from_raw_handle(pi.hProcess as RawHandle),
            OwnedHandle::from_raw_handle(pi.hThread as RawHandle),
        )
    };
    let job = spec.job.clone().filter(|j| {
        // SAFETY: both handles are open.
        unsafe { AssignProcessToJobObject(raw(&j.0), raw(&process)) != 0 }
    });
    if flags & CREATE_SUSPENDED != 0 {
        // SAFETY: the thread handle is open; the thread was made suspended.
        if unsafe { ResumeThread(raw(&thread)) } == u32::MAX {
            let e = io::Error::last_os_error();
            // SAFETY: the process handle is open.
            unsafe { TerminateProcess(raw(&process), 1) };
            return Err(e);
        }
    }
    Ok(Spawned {
        pid: pi.dwProcessId,
        process: Arc::new(process),
        stdin,
        stdout,
        stderr,
        job,
    })
}

/// The process's exit code, once it ended. Waited for on a thread of its own: the runtime
/// does not wait on a process handle it did not make.
pub(crate) async fn wait(process: Arc<OwnedHandle>) -> Option<i32> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let spawned = std::thread::Builder::new()
        .name("agent-exit".into())
        .stack_size(64 * 1024)
        .spawn(move || {
            // SAFETY: the handle is open while `process` is held here.
            let code = unsafe {
                WaitForSingleObject(raw(&process), INFINITE);
                let mut code = 0u32;
                (GetExitCodeProcess(raw(&process), &mut code) != 0).then_some(code as i32)
            };
            let _ = tx.send(code);
        });
    if spawned.is_err() {
        return None;
    }
    rx.await.ok().flatten()
}

enum Way {
    /// The hub writes, the agent reads (its stdin).
    ToChild,
    /// The agent writes, the hub reads (its stdout, its stderr).
    FromChild,
}

/// A pipe of a name nobody can guess: the hub's end, and the agent's (inheritable, for the
/// handle list). Only one end can ever be opened to it (one instance, this machine's only),
/// and the hub opens it at once.
fn pipe(way: Way) -> io::Result<(NamedPipeServer, OwnedHandle)> {
    let name = format!(
        r"\\.\pipe\faustian-agent-{}-{:016x}",
        std::process::id(),
        random()
    );
    let to_child = matches!(way, Way::ToChild);
    let server = ServerOptions::new()
        .first_pipe_instance(true)
        .reject_remote_clients(true)
        .max_instances(1)
        .access_inbound(!to_child)
        .access_outbound(to_child)
        .create(&name)?;
    let access = if to_child {
        GENERIC_READ | FILE_WRITE_ATTRIBUTES
    } else {
        GENERIC_WRITE | FILE_READ_ATTRIBUTES
    };
    let sa = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: std::ptr::null_mut(),
        bInheritHandle: 1,
    };
    let path = wide(OsStr::new(&name));
    // SAFETY: the name is NUL-terminated; synchronous I/O on the agent's end (what a program's
    // standard handles are).
    let h = unsafe {
        CreateFileW(
            path.as_ptr(),
            access,
            0,
            &sa,
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    if h == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: CreateFileW gave this handle to this process; it is owned once.
    Ok((server, unsafe {
        OwnedHandle::from_raw_handle(h as RawHandle)
    }))
}

/// 64 random bits (the standard library's per-map keys, from the system's random source).
fn random() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64),
    );
    h.finish()
}

/// A process thread attribute list holding one attribute: the handles to inherit.
struct Attributes(Vec<usize>);

impl Attributes {
    fn handle_list(handles: &[HANDLE]) -> io::Result<Attributes> {
        let mut bytes = 0usize;
        // SAFETY: the size query, with no list (it fails and says the size).
        unsafe { InitializeProcThreadAttributeList(std::ptr::null_mut(), 1, 0, &mut bytes) };
        // usize words: the list is pointer-aligned.
        let mut words = vec![0usize; bytes.div_ceil(std::mem::size_of::<usize>())];
        // SAFETY: the buffer has the size asked for.
        if unsafe { InitializeProcThreadAttributeList(words.as_mut_ptr().cast(), 1, 0, &mut bytes) }
            == 0
        {
            return Err(io::Error::last_os_error());
        }
        let mut list = Attributes(words);
        // SAFETY: the value is the array of handles itself, which outlives the list's use (the
        // caller keeps it until the process is made).
        let set = unsafe {
            UpdateProcThreadAttribute(
                list.ptr(),
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                handles.as_ptr().cast(),
                std::mem::size_of_val(handles),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        if set == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(list)
    }

    fn ptr(&mut self) -> LPPROC_THREAD_ATTRIBUTE_LIST {
        self.0.as_mut_ptr().cast()
    }
}

impl Drop for Attributes {
    fn drop(&mut self) {
        // SAFETY: initialised in `handle_list` (a list is only made once it was).
        unsafe { DeleteProcThreadAttributeList(self.ptr()) };
    }
}

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// The program, quoted, then each argument as a program built with the usual C runtime reads
/// it back: an argument with a space, a tab or a quote (or none at all) is quoted; inside it, a
/// quote is escaped with a backslash, and the backslashes before a quote (or before the closing
/// one) are doubled.
fn command_line(program: &OsStr, args: &[impl AsRef<OsStr>]) -> Vec<u16> {
    let mut line: Vec<u16> = Vec::new();
    line.push(b'"' as u16);
    line.extend(program.encode_wide());
    line.push(b'"' as u16);
    for a in args {
        line.push(b' ' as u16);
        quote_into(a.as_ref(), &mut line);
    }
    line.push(0);
    line
}

fn quote_into(arg: &OsStr, line: &mut Vec<u16>) {
    let w: Vec<u16> = arg.encode_wide().collect();
    let special = |c: &u16| b" \t\n\x0b\"".iter().any(|s| *c == *s as u16);
    if !w.is_empty() && !w.iter().any(special) {
        line.extend(w);
        return;
    }
    line.push(b'"' as u16);
    let mut backslashes = 0usize;
    for c in w {
        if c == b'\\' as u16 {
            backslashes += 1;
        } else {
            if c == b'"' as u16 {
                // The ones before it doubled, and one for the quote itself.
                line.extend(std::iter::repeat_n(b'\\' as u16, backslashes + 1));
            }
            backslashes = 0;
        }
        line.push(c);
    }
    line.extend(std::iter::repeat_n(b'\\' as u16, backslashes));
    line.push(b'"' as u16);
}

/// `NAME=value` pairs, each NUL-ended, then one more NUL; sorted by name as Windows keeps its
/// own (case not told apart), a name given twice kept once (the last).
fn environment_block(env: &[(OsString, OsString)]) -> Vec<u16> {
    let mut kept: Vec<(String, &OsString, &OsString)> = Vec::new();
    for (k, v) in env {
        let key = k.to_string_lossy().to_uppercase();
        kept.retain(|(u, _, _)| *u != key);
        kept.push((key, k, v));
    }
    kept.sort_by(|a, b| a.0.cmp(&b.0));
    let mut block = Vec::new();
    for (_, k, v) in kept {
        block.extend(k.encode_wide());
        block.push(b'=' as u16);
        block.extend(v.encode_wide());
        block.push(0);
    }
    if block.is_empty() {
        block.push(0);
    }
    block.push(0);
    block
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(args: &[&str]) -> String {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        let w = command_line(OsStr::new(r"C:\a b\p.exe"), &args);
        String::from_utf16(&w[..w.len() - 1]).unwrap()
    }

    /// Quoted only where it must be, as the C runtime reads it back.
    #[test]
    fn arguments_are_quoted_as_the_c_runtime_reads_them() {
        assert_eq!(line(&["plain", "-x"]), r#""C:\a b\p.exe" plain -x"#);
        assert_eq!(line(&["", "a b"]), r#""C:\a b\p.exe" "" "a b""#);
        assert_eq!(line(&[r#"say "hi""#]), r#""C:\a b\p.exe" "say \"hi\"""#);
        assert_eq!(line(&[r"C:\dir\ x\"]), r#""C:\a b\p.exe" "C:\dir\ x\\""#);
        assert_eq!(line(&[r#"a\"b"#]), r#""C:\a b\p.exe" "a\\\"b""#);
        assert_eq!(line(&[r"no\space"]), r#""C:\a b\p.exe" no\space"#);
    }

    /// Sorted by name, case not told apart, the last of a name kept.
    #[test]
    fn the_environment_is_sorted_and_each_name_kept_once() {
        let env: Vec<(OsString, OsString)> = [("b", "1"), ("A", "2"), ("B", "3")]
            .iter()
            .map(|(k, v)| (k.into(), v.into()))
            .collect();
        let block = environment_block(&env);
        let text = String::from_utf16(&block).unwrap();
        assert_eq!(text, "A=2\0B=3\0\0");
        assert_eq!(environment_block(&[]), vec![0, 0]);
    }
}
