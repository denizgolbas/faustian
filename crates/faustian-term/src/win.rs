//! Windows: a terminal's program on a pseudo console (ConPTY), started inside a job object of its
//! own.
//!
//! The program is created suspended, put in its job, and only then let run, so everything it
//! starts is in the job from its first instruction: `TerminateJobObject` ends the whole tree, and
//! `KILL_ON_JOB_CLOSE` does so when the hub goes away. (Put in the job after it started, a child
//! it started at once could be outside it and outlive the terminal.)
//!
//! portable-pty's own Windows start cannot be asked for that, so the pseudo console, the command
//! line and the environment block are made here; the result is handed back as portable-pty's
//! [`MasterPty`] and [`Child`], so the rest of the crate is the same on every system.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use portable_pty::{Child, ChildKiller, CommandBuilder, ExitStatus, MasterPty, PtySize};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_MORE_DATA, HANDLE, INVALID_HANDLE_VALUE, S_OK, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Console::{
    COORD, ClosePseudoConsole, CreatePseudoConsole, HPCON, ResizePseudoConsole,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectBasicProcessIdList,
    JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
    TerminateJobObject,
};
use windows_sys::Win32::System::Pipes::CreatePipe;
use windows_sys::Win32::System::Threading::{
    CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DeleteProcThreadAttributeList,
    EXTENDED_STARTUPINFO_PRESENT, GetExitCodeProcess, INFINITE, InitializeProcThreadAttributeList,
    LPPROC_THREAD_ATTRIBUTE_LIST, OpenProcess, PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE,
    PROCESS_INFORMATION, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW, ResumeThread, STARTF_USESTDHANDLES, STARTUPINFOEXW,
    TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject,
};

/// The pseudo console's flags, as portable-pty has always opened it here: the cursor where the
/// hub's screen says (it answers the console's position query), the resize behaviour newer
/// consoles expect, and keys as win32-input-mode sequences when the program asks for them.
const CONSOLE_FLAGS: u32 = 0x1 | 0x2 | 0x4;

/// The job object a terminal's program runs in.
pub struct Job(HANDLE);

// SAFETY: a job handle may be used from any thread.
unsafe impl Send for Job {}
unsafe impl Sync for Job {}

impl Job {
    /// A new job that ends its processes once its last handle closes; `None` when the system
    /// refuses.
    fn new() -> Option<Job> {
        // SAFETY: plain Win32 calls on a handle this function owns; each is checked.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return None;
            }
            let job = Job(job);
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let set = SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const _,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            (set != 0).then_some(job)
        }
    }

    /// Ends every process in the job.
    pub fn terminate(&self) {
        // SAFETY: the handle is open while self lives.
        unsafe { TerminateJobObject(self.0, 1) };
    }

    /// The ids of the processes in the job now (the program and all it started that still
    /// runs), at most [`LISTED`] of them, in the order the system lists them; `None` when it
    /// does not say. The pseudo console's own host is the hub's child, not in the job.
    pub fn processes(&self) -> Option<Vec<u32>> {
        // JOBOBJECT_BASIC_PROCESS_ID_LIST with room for LISTED ids.
        #[repr(C)]
        struct List {
            assigned: u32,
            listed: u32,
            ids: [usize; LISTED],
        }
        let mut list = List {
            assigned: 0,
            listed: 0,
            ids: [0; LISTED],
        };
        // SAFETY: the handle is open while self lives; the buffer is as large as said.
        let ok = unsafe {
            QueryInformationJobObject(
                self.0,
                JobObjectBasicProcessIdList,
                &mut list as *mut List as *mut _,
                std::mem::size_of::<List>() as u32,
                std::ptr::null_mut(),
            )
        };
        // More than fit: the first LISTED are there.
        if ok == 0 && io::Error::last_os_error().raw_os_error() != Some(ERROR_MORE_DATA as i32) {
            return None;
        }
        let n = (list.listed as usize).min(LISTED);
        Some(
            list.ids[..n]
                .iter()
                .filter_map(|id| u32::try_from(*id).ok())
                .collect(),
        )
    }
}

/// How many of a job's processes [`Job::processes`] reads.
const LISTED: usize = 64;

/// A process's name: its program file's, without the extension (`vim` for `vim.exe`); `None`
/// when the system does not give it (the process ended, or is not this user's).
pub fn process_name(pid: u32) -> Option<String> {
    // SAFETY: the handle is checked and owned (closed on drop); the buffer's size is said.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let process = OwnedHandle::from_raw_handle(process as RawHandle);
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            process.as_raw_handle() as HANDLE,
            PROCESS_NAME_WIN32,
            buf.as_mut_ptr(),
            &mut len,
        );
        if ok == 0 {
            return None;
        }
        let path = PathBuf::from(OsString::from_wide(&buf[..(len as usize).min(buf.len())]));
        Some(path.file_stem()?.to_string_lossy().into_owned())
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: closed once, here.
        unsafe { CloseHandle(self.0) };
    }
}

/// What [`spawn`] gives: the console's side, the program, its job.
pub type Started = (
    Box<dyn MasterPty + Send>,
    Box<dyn Child + Send + Sync>,
    Option<Job>,
);

/// The program `cmd` on a new pseudo console of `size`, in a job of its own: the console's side
/// (resize, output, input), the program, and its job (`None` when the system gives none; the
/// program then runs without one, and close ends it alone).
pub fn spawn(cmd: CommandBuilder, size: PtySize) -> io::Result<Started> {
    let (in_read, in_write) = pipe()?;
    let (out_read, out_write) = pipe()?;
    let mut hpc: HPCON = 0;
    // SAFETY: the pipe handles are open; the console duplicates them, so ours may close after.
    let hr = unsafe {
        CreatePseudoConsole(
            coord(size),
            in_read.as_raw_handle() as HANDLE,
            out_write.as_raw_handle() as HANDLE,
            CONSOLE_FLAGS,
            &mut hpc,
        )
    };
    if hr != S_OK {
        return Err(io::Error::other(format!(
            "the pseudo console could not be made (HRESULT {hr:#x})"
        )));
    }
    let console = Console(hpc);
    drop((in_read, out_write));

    let (app, mut line) = command_line(&cmd)?;
    let mut env = environment_block(&cmd);
    let cwd = current_dir(&cmd);
    let mut attrs = Attributes::with_console(hpc)?;
    // SAFETY: zeroed is a valid STARTUPINFOEXW; the fields that matter are set below.
    let mut si: STARTUPINFOEXW = unsafe { std::mem::zeroed() };
    si.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
    // No standard handles of the hub's (they may be its log): the program's are the console's.
    si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    si.StartupInfo.hStdInput = INVALID_HANDLE_VALUE;
    si.StartupInfo.hStdOutput = INVALID_HANDLE_VALUE;
    si.StartupInfo.hStdError = INVALID_HANDLE_VALUE;
    si.lpAttributeList = attrs.ptr();

    let job = Job::new();
    let mut flags = EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT;
    if job.is_some() {
        flags |= CREATE_SUSPENDED;
    }
    // SAFETY: zeroed is a valid PROCESS_INFORMATION, filled in by CreateProcessW.
    let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: every buffer is NUL-terminated and lives across the call; the attribute list holds
    // the open console.
    let made = unsafe {
        CreateProcessW(
            app.as_ref().map_or(std::ptr::null(), |a| a.as_ptr()),
            line.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            flags,
            env.as_mut_ptr() as *const _,
            cwd.as_ref().map_or(std::ptr::null(), |c| c.as_ptr()),
            &si.StartupInfo,
            &mut pi,
        )
    };
    if made == 0 {
        return Err(io::Error::last_os_error());
    }
    drop(attrs);
    // SAFETY: CreateProcessW gave these two handles to this process; each is owned once.
    let (process, thread) = unsafe {
        (
            OwnedHandle::from_raw_handle(pi.hProcess as RawHandle),
            OwnedHandle::from_raw_handle(pi.hThread as RawHandle),
        )
    };
    let job = job.filter(|j| {
        // SAFETY: both handles are open.
        unsafe { AssignProcessToJobObject(j.0, process.as_raw_handle() as HANDLE) != 0 }
    });
    if flags & CREATE_SUSPENDED != 0 {
        // SAFETY: the thread handle is open; the thread was created suspended.
        if unsafe { ResumeThread(thread.as_raw_handle() as HANDLE) } == u32::MAX {
            let e = io::Error::last_os_error();
            // SAFETY: the process handle is open.
            unsafe { TerminateProcess(process.as_raw_handle() as HANDLE, 1) };
            return Err(e);
        }
    }
    drop(thread);

    let master = Master {
        console: Mutex::new(console),
        size: Mutex::new(size),
        reader: File::from(out_read),
        writer: Mutex::new(Some(File::from(in_write))),
    };
    let child = Process {
        handle: Arc::new(process),
        pid: pi.dwProcessId,
    };
    Ok((Box::new(master), Box::new(child), job))
}

fn pipe() -> io::Result<(OwnedHandle, OwnedHandle)> {
    let (mut r, mut w): (HANDLE, HANDLE) = (std::ptr::null_mut(), std::ptr::null_mut());
    // SAFETY: two out-pointers to handles; checked.
    if unsafe { CreatePipe(&mut r, &mut w, std::ptr::null(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: CreatePipe gave these two handles to this process; each is owned once.
    Ok(unsafe {
        (
            OwnedHandle::from_raw_handle(r as RawHandle),
            OwnedHandle::from_raw_handle(w as RawHandle),
        )
    })
}

fn coord(size: PtySize) -> COORD {
    COORD {
        X: size.cols.clamp(1, i16::MAX as u16) as i16,
        Y: size.rows.clamp(1, i16::MAX as u16) as i16,
    }
}

/// A pseudo console; closing it ends the console's side of the pipes.
struct Console(HPCON);

// SAFETY: a pseudo console handle may be used from any thread.
unsafe impl Send for Console {}

impl Drop for Console {
    fn drop(&mut self) {
        // SAFETY: closed once, here.
        unsafe { ClosePseudoConsole(self.0) };
    }
}

/// A process thread attribute list holding one attribute: the pseudo console.
struct Attributes(Vec<usize>);

impl Attributes {
    fn with_console(hpc: HPCON) -> io::Result<Attributes> {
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
        // SAFETY: the attribute's value is the console handle itself, as the attribute expects.
        let set = unsafe {
            UpdateProcThreadAttribute(
                list.ptr(),
                0,
                PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize,
                hpc as *const std::ffi::c_void,
                std::mem::size_of::<HPCON>(),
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
        // SAFETY: initialized in with_console, deleted once, here.
        unsafe { DeleteProcThreadAttributeList(self.ptr()) };
    }
}

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(Some(0)).collect()
}

/// The program to start (`None`: CreateProcessW looks for it, from the command line) and the
/// command line. The program is looked for in the command's `PATH`, with `PATHEXT`'s endings;
/// no program is the command interpreter (`ComSpec`).
fn command_line(cmd: &CommandBuilder) -> io::Result<(Option<Vec<u16>>, Vec<u16>)> {
    let argv = cmd.get_argv();
    let (exe, rest): (OsString, &[OsString]) = if cmd.is_default_prog() || argv.is_empty() {
        let shell = cmd.get_env("ComSpec").unwrap_or(OsStr::new("cmd.exe"));
        (shell.to_os_string(), &[])
    } else {
        (argv[0].clone(), &argv[1..])
    };
    let found = search(
        &exe,
        cmd.get_env("PATH"),
        cmd.get_env("PATHEXT").unwrap_or(OsStr::new(".EXE")),
    );
    let first = found
        .as_ref()
        .map_or(exe.clone(), |p| p.as_os_str().to_os_string());
    let mut line = Vec::new();
    for (i, arg) in std::iter::once(&first).chain(rest).enumerate() {
        if arg.encode_wide().any(|c| c == 0) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "a command line argument has a NUL",
            ));
        }
        if i > 0 {
            line.push(u16::from(b' '));
        }
        quote(arg, &mut line);
    }
    line.push(0);
    Ok((found.map(|p| wide(p.as_os_str())), line))
}

/// `exe` as a file: as given when it names a folder, else in each of `path`'s folders; as it is,
/// or with one of `exts`' endings added (`.EXE`, `.CMD`…).
fn search(exe: &OsStr, path: Option<&OsStr>, exts: &OsStr) -> Option<PathBuf> {
    let file = |p: PathBuf| -> Option<PathBuf> {
        if p.is_file() {
            return Some(p);
        }
        exts.to_string_lossy()
            .split(';')
            .filter(|e| !e.is_empty())
            .map(|e| {
                let mut with = p.clone().into_os_string();
                with.push(e);
                PathBuf::from(with)
            })
            .find(|p| p.is_file())
    };
    let given = Path::new(exe);
    if given.is_absolute() || given.components().count() > 1 {
        return file(given.to_path_buf());
    }
    std::env::split_paths(path?).find_map(|dir| file(dir.join(given)))
}

/// Appends `arg` to a command line as the C runtime's argument parser reads it back: as it is
/// when it has no space, tab, newline or quote; else in quotes, with a quote escaped by a
/// backslash and the backslashes before a quote (or the closing quote) doubled.
fn quote(arg: &OsStr, line: &mut Vec<u16>) {
    let plain = !arg.is_empty()
        && !arg
            .encode_wide()
            .any(|c| matches!(c, 0x20 | 0x09 | 0x0a | 0x0b | 0x22));
    if plain {
        line.extend(arg.encode_wide());
        return;
    }
    let quote = u16::from(b'"');
    let backslash = u16::from(b'\\');
    line.push(quote);
    let mut slashes = 0usize;
    for c in arg.encode_wide() {
        if c == backslash {
            slashes += 1;
            continue;
        }
        let n = if c == quote { slashes * 2 + 1 } else { slashes };
        line.extend(std::iter::repeat_n(backslash, n));
        line.push(c);
        slashes = 0;
    }
    line.extend(std::iter::repeat_n(backslash, slashes * 2));
    line.push(quote);
}

/// The command's whole environment as CreateProcessW takes it: `NAME=value` strings, sorted by
/// name without regard to case, each ended by a NUL, then one more.
fn environment_block(cmd: &CommandBuilder) -> Vec<u16> {
    let mut vars: Vec<(&str, &str)> = cmd.iter_full_env_as_str().collect();
    vars.sort_by_key(|(k, _)| k.to_uppercase());
    let mut block = Vec::new();
    for (k, v) in vars {
        block.extend(OsStr::new(k).encode_wide());
        block.push(u16::from(b'='));
        block.extend(OsStr::new(v).encode_wide());
        block.push(0);
    }
    if block.is_empty() {
        block.push(0);
    }
    block.push(0);
    block
}

/// The folder to start in: the command's, else the user's profile folder, when it is one.
fn current_dir(cmd: &CommandBuilder) -> Option<Vec<u16>> {
    let is_dir = |p: &OsStr| Path::new(p).is_dir();
    let dir = cmd
        .get_cwd()
        .map(OsString::as_os_str)
        .filter(|d| is_dir(d))
        .or_else(|| cmd.get_env("USERPROFILE").filter(|d| is_dir(d)))?;
    let dir = if Path::new(dir).is_relative() {
        std::env::current_dir().ok()?.join(dir).into_os_string()
    } else {
        dir.to_os_string()
    };
    Some(wide(&dir))
}

/// The console's side: its size, its output and its input. Dropping it closes the console.
struct Master {
    console: Mutex<Console>,
    size: Mutex<PtySize>,
    reader: File,
    writer: Mutex<Option<File>>,
}

impl MasterPty for Master {
    fn resize(&self, size: PtySize) -> anyhow::Result<()> {
        let console = self.console.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: the console is open while self lives.
        let hr = unsafe { ResizePseudoConsole(console.0, coord(size)) };
        anyhow::ensure!(
            hr == S_OK,
            "the pseudo console was not resized (HRESULT {hr:#x})"
        );
        *self.size.lock().unwrap_or_else(|e| e.into_inner()) = size;
        Ok(())
    }

    fn get_size(&self) -> anyhow::Result<PtySize> {
        Ok(*self.size.lock().unwrap_or_else(|e| e.into_inner()))
    }

    fn try_clone_reader(&self) -> anyhow::Result<Box<dyn io::Read + Send>> {
        Ok(Box::new(self.reader.try_clone()?))
    }

    fn take_writer(&self) -> anyhow::Result<Box<dyn io::Write + Send>> {
        let w = self.writer.lock().unwrap_or_else(|e| e.into_inner()).take();
        Ok(Box::new(w.ok_or_else(|| {
            anyhow::anyhow!("the input was already taken")
        })?))
    }
}

/// The program's process.
#[derive(Debug)]
struct Process {
    handle: Arc<OwnedHandle>,
    pid: u32,
}

fn exit_code(h: &OwnedHandle) -> io::Result<ExitStatus> {
    let mut code = 0u32;
    // SAFETY: the handle is open; one out-pointer.
    if unsafe { GetExitCodeProcess(h.as_raw_handle() as HANDLE, &mut code) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(ExitStatus::with_exit_code(code))
}

impl Child for Process {
    fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        // SAFETY: the handle is open.
        match unsafe { WaitForSingleObject(self.handle.as_raw_handle() as HANDLE, 0) } {
            WAIT_OBJECT_0 => exit_code(&self.handle).map(Some),
            _ => Ok(None),
        }
    }

    fn wait(&mut self) -> io::Result<ExitStatus> {
        // SAFETY: the handle is open.
        if unsafe { WaitForSingleObject(self.handle.as_raw_handle() as HANDLE, INFINITE) }
            != WAIT_OBJECT_0
        {
            return Err(io::Error::last_os_error());
        }
        exit_code(&self.handle)
    }

    fn process_id(&self) -> Option<u32> {
        Some(self.pid)
    }

    fn as_raw_handle(&self) -> Option<RawHandle> {
        Some(self.handle.as_raw_handle())
    }
}

/// Ends the program alone (the job ends its tree).
#[derive(Debug)]
struct Killer(Arc<OwnedHandle>);

fn terminate(h: &OwnedHandle) -> io::Result<()> {
    // SAFETY: the handle is open.
    if unsafe { TerminateProcess(h.as_raw_handle() as HANDLE, 1) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

impl ChildKiller for Process {
    fn kill(&mut self) -> io::Result<()> {
        terminate(&self.handle)
    }

    fn clone_killer(&self) -> Box<dyn ChildKiller + Send + Sync> {
        Box::new(Killer(self.handle.clone()))
    }
}

impl ChildKiller for Killer {
    fn kill(&mut self) -> io::Result<()> {
        terminate(&self.0)
    }

    fn clone_killer(&self) -> Box<dyn ChildKiller + Send + Sync> {
        Box::new(Killer(self.0.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quoted(arg: &str) -> String {
        let mut line = Vec::new();
        quote(OsStr::new(arg), &mut line);
        String::from_utf16(&line).unwrap()
    }

    /// The command line reads back as the arguments given (the C runtime's rules).
    #[test]
    fn each_argument_reads_back_as_it_was_given() {
        assert_eq!(quoted("plain"), "plain");
        assert_eq!(quoted(""), "\"\"");
        assert_eq!(quoted("a b"), "\"a b\"");
        assert_eq!(quoted("say \"hi\""), "\"say \\\"hi\\\"\"");
        assert_eq!(quoted("C:\\a b\\"), "\"C:\\a b\\\\\"");
        assert_eq!(quoted("C:\\no\\space"), "C:\\no\\space");
        assert_eq!(quoted("a\\\\\"b c"), "\"a\\\\\\\\\\\"b c\"");
    }
}
