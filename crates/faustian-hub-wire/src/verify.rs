//! Whether a process is the genuine Faustian app (plan/19-pencere-kaniti-tr.md §2).
//!
//! The hub asks this in two places:
//!
//! - A `ui` connection without a right proof, while no proven window is open: when its process
//!   (the system's word for it, [`crate::Conn::peer_pid`]) is genuine, the hub gives it a fresh
//!   window's key on that connection (event `ui.key`) and it is the proven window
//!   ([`crate::server`]).
//! - At start, a signed hub keeps the key piped on its stdin only when the process that started
//!   it is genuine ([`piped_key`]): a hub killed and started again by another program of the
//!   user, with a key of its own, has no proven window until the app comes.
//!
//! [`Real`] is what a hub uses. The hub is the app's own executable (`faustian-app --hubd`), so
//! a genuine process is one that runs the hub's own executable, as installed, or one signed as
//! the hub itself is; no identity is written in the code.
//!
//! - **Linux** (there is no signature): the hub is signed when its executable and every folder
//!   above it can be written by root alone (an install from a package). A process is genuine
//!   when the hub is signed and the process runs that same executable (`/proc/<pid>/exe`), is
//!   traced by no one (`TracerPid` 0), and has neither `LD_PRELOAD` nor `LD_LIBRARY_PATH` in its
//!   environment. An install in the user's folder (`~/.local`, an AppImage) never verifies: the
//!   key comes on the pipe alone.
//! - **Windows** (Authenticode): the hub is signed when its executable has a valid Authenticode
//!   signature (`WinVerifyTrust`, no revocation check: offline). A process is genuine when the
//!   hub is signed and the process, read from one handle opened once, runs that same file
//!   (the same volume and file index), whose signature is valid and made with the same
//!   certificate, and still runs when the check ends.
//! - **macOS** (code signing): the hub is signed when its own code has a signature that is not
//!   ad hoc. A process, found by its audit token (`LOCAL_PEERTOKEN`, which names that process
//!   alone, even once its pid is another's; by its pid where there is no token, as for the
//!   hub's parent), is genuine when the hub is signed and the process's code is valid and
//!   satisfies the hub's own designated requirement, runs with the hardened runtime, and has the
//!   hub's Team ID (or, as the hub, none).
//! - **Elsewhere**: every process is "cannot verify" and the hub counts as unsigned, so no key
//!   is given this way and a piped key is kept as before.
//!
//! [`Fixed`] stands in for them in tests; [`SameExe`] (TEST ONLY, feature `test-verifier`) stands
//! in for them in a test build of the app, which is never signed.

use std::collections::BTreeSet;

/// The answer about one process: `Err` says why it is not taken as the app.
pub type Verdict = Result<(), String>;

/// A connected client's process, as the system named it at accept
/// ([`crate::Listener::accept_peer`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Peer {
    pub pid: u32,
    /// macOS: its audit token (`LOCAL_PEERTOKEN`), which names that process alone.
    pub audit_token: Option<[u8; 32]>,
}

impl Peer {
    /// A process known by its pid alone.
    pub fn pid(pid: u32) -> Peer {
        Peer {
            pid,
            audit_token: None,
        }
    }
}

/// See the module docs.
pub trait Verifier: Send + Sync {
    /// Whether process `pid` is the genuine app, as installed.
    fn genuine(&self, pid: u32) -> Verdict;
    /// Whether a connected client's process is the genuine app: by what the system named it
    /// with at accept; by default, its pid.
    fn genuine_peer(&self, peer: &Peer) -> Verdict {
        self.genuine(peer.pid)
    }
    /// Whether this hub runs from a signed build: only then is a piped key checked against the
    /// process that started it.
    fn signed(&self) -> bool;
}

/// The system's verifier (see the module docs).
#[derive(Debug, Default, Clone, Copy)]
pub struct Real;

/// What [`Real`] says of every process on a system it cannot verify on.
pub const CANNOT_VERIFY: &str = "this build cannot verify a process";

impl Verifier for Real {
    fn genuine(&self, pid: u32) -> Verdict {
        self.genuine_peer(&Peer::pid(pid))
    }

    fn genuine_peer(&self, peer: &Peer) -> Verdict {
        #[cfg(target_os = "linux")]
        return linux::Installed::of_self()?.genuine(peer.pid);
        #[cfg(windows)]
        return authenticode::Signed::of_self()?.genuine(peer.pid);
        #[cfg(target_os = "macos")]
        return codesign::Identity::of_self()?.genuine(peer);
        #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
        {
            let _ = peer;
            Err(CANNOT_VERIFY.into())
        }
    }

    fn signed(&self) -> bool {
        #[cfg(target_os = "linux")]
        return linux::Installed::of_self().is_ok_and(|i| i.signed().is_ok());
        #[cfg(windows)]
        return authenticode::Signed::of_self().is_ok();
        #[cfg(target_os = "macos")]
        return codesign::Identity::of_self().is_ok();
        #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
        false
    }
}

/// Linux: the installed executable, the checks on it and on a process (see the module docs).
#[cfg(target_os = "linux")]
pub mod linux {
    use super::Verdict;
    use std::os::unix::fs::MetadataExt;
    use std::path::{Path, PathBuf};

    /// The hub's executable, by the path the system resolved.
    #[derive(Debug, Clone)]
    pub struct Installed {
        pub exe: PathBuf,
    }

    impl Installed {
        /// This process's own executable.
        pub fn of_self() -> Result<Installed, String> {
            let exe = std::fs::read_link("/proc/self/exe")
                .map_err(|e| format!("this hub's executable: {e}"))?;
            Ok(Installed { exe })
        }

        /// Whether this executable and every folder above it can be written by root alone.
        pub fn signed(&self) -> Verdict {
            root_only(&self.exe)
        }

        /// Whether process `pid` is the app (see the module docs).
        pub fn genuine(&self, pid: u32) -> Verdict {
            self.signed()?;
            let exe = std::fs::read_link(format!("/proc/{pid}/exe"))
                .map_err(|e| format!("process {pid}'s executable: {e}"))?;
            if exe != self.exe {
                return Err(format!(
                    "process {pid} runs {}, not {}",
                    exe.display(),
                    self.exe.display()
                ));
            }
            let status = std::fs::read_to_string(format!("/proc/{pid}/status"))
                .map_err(|e| format!("process {pid}'s status: {e}"))?;
            match tracer(&status) {
                Some(0) => {}
                Some(t) => return Err(format!("process {pid} is traced by {t}")),
                None => return Err(format!("process {pid}'s status has no TracerPid")),
            }
            let environ = std::fs::read(format!("/proc/{pid}/environ"))
                .map_err(|e| format!("process {pid}'s environment: {e}"))?;
            // Empty while a process is still being started (or one that was given none): not
            // the app, which always has an environment.
            if environ.is_empty() {
                return Err(format!("process {pid} shows no environment"));
            }
            if let Some(name) = loader_override(&environ) {
                return Err(format!("process {pid} has {name} set"));
            }
            Ok(())
        }
    }

    /// `path` and every folder above it: owned by root, written by no group and no other user.
    pub fn root_only(path: &Path) -> Verdict {
        let mut at = Some(path);
        while let Some(p) = at {
            let m = std::fs::symlink_metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
            if m.uid() != 0 {
                return Err(format!("{} is not root's (uid {})", p.display(), m.uid()));
            }
            if m.mode() & 0o022 != 0 {
                return Err(format!(
                    "{} can be written by others (mode {:o})",
                    p.display(),
                    m.mode() & 0o7777
                ));
            }
            at = p.parent();
        }
        Ok(())
    }

    /// The `TracerPid` of a `/proc/<pid>/status` text.
    pub fn tracer(status: &str) -> Option<u32> {
        status
            .lines()
            .find_map(|l| l.strip_prefix("TracerPid:"))
            .and_then(|v| v.trim().parse().ok())
    }

    /// The first of `LD_PRELOAD` and `LD_LIBRARY_PATH` set in a `/proc/<pid>/environ`.
    pub fn loader_override(environ: &[u8]) -> Option<&'static str> {
        environ.split(|b| *b == 0).find_map(|var| {
            ["LD_PRELOAD", "LD_LIBRARY_PATH"].into_iter().find(|name| {
                var.strip_prefix(name.as_bytes())
                    .is_some_and(|r| r.first() == Some(&b'='))
            })
        })
    }
}

/// Windows: the hub's signed executable, and the checks on a process (see the module docs).
#[cfg(windows)]
pub mod authenticode {
    use super::Verdict;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::AsRawHandle;
    use std::path::{Path, PathBuf};
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, STILL_ACTIVE};
    use windows_sys::Win32::Security::WinTrust::{
        WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO,
        WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE, WTD_REVOCATION_CHECK_NONE, WTD_REVOKE_NONE,
        WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE, WTHelperGetProvSignerFromChain,
        WTHelperProvDataFromStateData, WinVerifyTrust,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };

    /// Which file a handle is: its volume and its index on that volume.
    pub type FileId = (u32, u64);

    /// The hub's executable, as the system names the file, and the certificate it is signed
    /// with (the signer's leaf, DER).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Signed {
        pub exe: PathBuf,
        pub file: FileId,
        pub signer: Vec<u8>,
    }

    impl Signed {
        /// This process's own executable: `Err` when it has no valid signature.
        pub fn of_self() -> Result<Signed, String> {
            let exe = std::env::current_exe().map_err(|e| format!("this hub's executable: {e}"))?;
            Signed::of(&exe)
        }

        /// The executable at `exe`: `Err` when it has no valid signature.
        pub fn of(exe: &Path) -> Result<Signed, String> {
            let f = std::fs::File::open(exe).map_err(|e| format!("{}: {e}", exe.display()))?;
            Ok(Signed {
                exe: exe.to_path_buf(),
                file: file_id(&f, exe)?,
                signer: signer(&f, exe)?,
            })
        }

        /// Whether process `pid` is the app (see the module docs).
        pub fn genuine(&self, pid: u32) -> Verdict {
            let process = Process::open(pid)?;
            let exe = process.image()?;
            let f = std::fs::File::open(&exe)
                .map_err(|e| format!("process {pid}'s executable {}: {e}", exe.display()))?;
            if file_id(&f, &exe)? != self.file {
                return Err(format!(
                    "process {pid} runs {}, not {}",
                    exe.display(),
                    self.exe.display()
                ));
            }
            if signer(&f, &exe)? != self.signer {
                return Err(format!(
                    "process {pid}'s {} is signed with another certificate",
                    exe.display()
                ));
            }
            if !process.running() {
                return Err(format!("process {pid} ended while it was checked"));
            }
            Ok(())
        }
    }

    /// The executable process `pid` runs (TEST ONLY: [`super::SameExe`]).
    #[cfg(feature = "test-verifier")]
    pub(crate) fn image_of(pid: u32) -> Result<PathBuf, String> {
        Process::open(pid)?.image()
    }

    /// Which file `path` is (see [`FileId`]), signed or not.
    pub fn file_of(path: &Path) -> Result<FileId, String> {
        let f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        file_id(&f, path)
    }

    /// A process, by the one handle opened on it: what is read of it is that process's, even
    /// when its pid is given to another later.
    struct Process(HANDLE, u32);

    impl Process {
        fn open(pid: u32) -> Result<Process, String> {
            // SAFETY: opens a handle (or none), closed on drop.
            let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
            if h.is_null() {
                return Err(format!(
                    "process {pid}: {}",
                    std::io::Error::last_os_error()
                ));
            }
            Ok(Process(h, pid))
        }

        /// The executable the process runs, from its handle.
        fn image(&self) -> Result<PathBuf, String> {
            let mut buf = vec![0u16; 32 * 1024];
            let mut len = buf.len() as u32;
            // SAFETY: the handle is live; `buf` holds `len` wide characters.
            let ok = unsafe {
                QueryFullProcessImageNameW(self.0, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len)
            };
            if ok == 0 {
                return Err(format!(
                    "process {}'s executable: {}",
                    self.1,
                    std::io::Error::last_os_error()
                ));
            }
            buf.truncate(len as usize);
            let wide: std::ffi::OsString = std::os::windows::ffi::OsStringExt::from_wide(&buf);
            Ok(PathBuf::from(wide))
        }

        fn running(&self) -> bool {
            let mut code = 0u32;
            // SAFETY: the handle is live; `code` is written.
            let ok = unsafe { GetExitCodeProcess(self.0, &mut code) };
            ok != 0 && code == STILL_ACTIVE as u32
        }
    }

    impl Drop for Process {
        fn drop(&mut self) {
            // SAFETY: the handle is ours, closed once.
            unsafe { CloseHandle(self.0) };
        }
    }

    fn file_id(f: &std::fs::File, path: &Path) -> Result<FileId, String> {
        // SAFETY: zero is a valid BY_HANDLE_FILE_INFORMATION before the call fills it.
        let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: the file's handle is live for the call; `info` is written.
        let ok = unsafe { GetFileInformationByHandle(f.as_raw_handle() as HANDLE, &mut info) };
        if ok == 0 {
            return Err(format!(
                "{}: {}",
                path.display(),
                std::io::Error::last_os_error()
            ));
        }
        Ok((
            info.dwVolumeSerialNumber,
            (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow),
        ))
    }

    /// The certificate the open file `f` (at `path`) is signed with, once its Authenticode
    /// signature is checked valid (no revocation check, nothing fetched); `Err` otherwise.
    fn signer(f: &std::fs::File, path: &Path) -> Result<Vec<u8>, String> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut file = WINTRUST_FILE_INFO {
            cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
            pcwszFilePath: wide.as_ptr(),
            hFile: f.as_raw_handle() as HANDLE,
            pgKnownSubject: std::ptr::null_mut(),
        };
        let mut data = WINTRUST_DATA {
            cbStruct: size_of::<WINTRUST_DATA>() as u32,
            dwUIChoice: WTD_UI_NONE,
            fdwRevocationChecks: WTD_REVOKE_NONE,
            dwUnionChoice: WTD_CHOICE_FILE,
            Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
            dwStateAction: WTD_STATEACTION_VERIFY,
            dwProvFlags: WTD_REVOCATION_CHECK_NONE | WTD_CACHE_ONLY_URL_RETRIEVAL,
            ..Default::default()
        };
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        // SAFETY: `data` and `file` (and `wide`) live across both calls; no window is given.
        let status = unsafe {
            WinVerifyTrust(
                std::ptr::null_mut(),
                &mut action,
                (&mut data as *mut WINTRUST_DATA).cast(),
            )
        };
        let found = if status != 0 {
            Err(format!(
                "{} has no valid signature (0x{:08x})",
                path.display(),
                status as u32
            ))
        } else {
            // SAFETY: the state data is live until the close below; each pointer is checked.
            unsafe {
                let prov = WTHelperProvDataFromStateData(data.hWVTStateData);
                let sgnr = if prov.is_null() {
                    std::ptr::null_mut()
                } else {
                    WTHelperGetProvSignerFromChain(prov, 0, 0, 0)
                };
                if sgnr.is_null() || (*sgnr).csCertChain == 0 || (*sgnr).pasCertChain.is_null() {
                    Err(format!("{}: no signer in its signature", path.display()))
                } else {
                    let cert = (*(*sgnr).pasCertChain).pCert;
                    if cert.is_null() || (*cert).pbCertEncoded.is_null() {
                        Err(format!("{}: no signer's certificate", path.display()))
                    } else {
                        Ok(std::slice::from_raw_parts(
                            (*cert).pbCertEncoded,
                            (*cert).cbCertEncoded as usize,
                        )
                        .to_vec())
                    }
                }
            }
        };
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        // SAFETY: closes the state the verify opened.
        unsafe {
            WinVerifyTrust(
                std::ptr::null_mut(),
                &mut action,
                (&mut data as *mut WINTRUST_DATA).cast(),
            )
        };
        found
    }
}

/// macOS: the hub's code signature, and the checks on a process (see the module docs).
#[cfg(target_os = "macos")]
pub mod codesign {
    use super::{Peer, Verdict};
    use core_foundation::base::{CFType, TCFType};
    use core_foundation::data::CFData;
    use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
    use core_foundation::number::CFNumber;
    use core_foundation::string::{CFString, CFStringRef};
    use core_foundation::url::CFURL;
    use security_framework::os::macos::code_signing::{
        Flags, GuestAttributes, SecCode, SecRequirement, SecStaticCode,
    };
    use std::ffi::c_void;
    use std::path::Path;

    #[link(name = "Security", kind = "framework")]
    unsafe extern "C" {
        fn SecCodeCopySigningInformation(
            code: *const c_void,
            flags: u32,
            information: *mut CFDictionaryRef,
        ) -> i32;
        fn SecCodeCopyDesignatedRequirement(
            code: *const c_void,
            flags: u32,
            requirement: *mut *const c_void,
        ) -> i32;
        static kSecCodeInfoFlags: CFStringRef;
        static kSecCodeInfoTeamIdentifier: CFStringRef;
    }

    /// macOS: the audit token of the process at the other end of a connected local socket
    /// (`LOCAL_PEERTOKEN`, kept by the kernel from the connect).
    pub fn audit_token_of(socket: std::os::fd::BorrowedFd<'_>) -> Option<[u8; 32]> {
        use std::os::fd::AsRawFd;
        let mut token = [0u8; 32];
        let mut len = token.len() as libc::socklen_t;
        // SAFETY: the socket is live; `token` holds `len` bytes, the size of audit_token_t.
        let ok = unsafe {
            libc::getsockopt(
                socket.as_raw_fd(),
                libc::SOL_LOCAL,
                libc::LOCAL_PEERTOKEN,
                token.as_mut_ptr().cast(),
                &mut len,
            )
        };
        (ok == 0 && len as usize == token.len()).then_some(token)
    }

    /// `errSecCSUnsigned`.
    const UNSIGNED: i32 = -67062;
    /// `kSecCSSigningInformation`: the signature's details in the information.
    const SIGNING_INFORMATION: u32 = 1 << 1;
    /// `kSecCodeSignatureAdhoc`: signed with no certificate.
    const ADHOC: u32 = 0x0002;
    /// `kSecCodeSignatureRuntime`: the hardened runtime.
    const RUNTIME: u32 = 0x0001_0000;

    /// What a code's signature says of it.
    struct Signature {
        flags: Option<u32>,
        team: Option<String>,
    }

    /// `code`: a `SecCodeRef` or `SecStaticCodeRef`.
    fn signature(code: *const c_void, what: &str) -> Result<Signature, String> {
        let mut info: CFDictionaryRef = std::ptr::null();
        // SAFETY: `code` is a live code object; the dictionary is ours (create rule).
        let status = unsafe { SecCodeCopySigningInformation(code, SIGNING_INFORMATION, &mut info) };
        if status == UNSIGNED {
            return Err(format!("{what} is not signed"));
        }
        if status != 0 || info.is_null() {
            return Err(format!("{what}: no signing information ({status})"));
        }
        // SAFETY: a CFDictionary we own.
        let info: CFDictionary<CFString, CFType> =
            unsafe { CFDictionary::wrap_under_create_rule(info) };
        // SAFETY: framework constants, valid for the life of the process.
        let (flags_key, team_key) = unsafe {
            (
                CFString::wrap_under_get_rule(kSecCodeInfoFlags),
                CFString::wrap_under_get_rule(kSecCodeInfoTeamIdentifier),
            )
        };
        let flags = info
            .find(&flags_key)
            .and_then(|v| v.downcast::<CFNumber>())
            .and_then(|n| n.to_i64())
            .map(|n| n as u32);
        let team = info
            .find(&team_key)
            .and_then(|v| v.downcast::<CFString>())
            .map(|s| s.to_string());
        Ok(Signature { flags, team })
    }

    /// The hub's identity: its designated requirement, and its Team ID.
    pub struct Identity {
        requirement: SecRequirement,
        team: Option<String>,
    }

    impl Identity {
        /// This process's own code: `Err` when it is not signed with a certificate.
        pub fn of_self() -> Result<Identity, String> {
            let code = SecCode::for_self(Flags::NONE).map_err(|e| format!("this hub: {e}"))?;
            Identity::of_code(code.as_concrete_TypeRef().cast(), "this hub")
        }

        /// The code at `path` (an executable or a bundle): `Err` when it is not signed with a
        /// certificate.
        pub fn of_path(path: &Path) -> Result<Identity, String> {
            let url = CFURL::from_path(path, false)
                .ok_or_else(|| format!("{}: not a path", path.display()))?;
            let code = SecStaticCode::from_path(&url, Flags::NONE)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            Identity::of_code(
                code.as_concrete_TypeRef().cast(),
                &path.display().to_string(),
            )
        }

        fn of_code(code: *const c_void, what: &str) -> Result<Identity, String> {
            let sig = signature(code, what)?;
            match sig.flags {
                None => return Err(format!("{what} is not signed")),
                Some(f) if f & ADHOC != 0 => return Err(format!("{what} is signed ad hoc")),
                Some(_) => {}
            }
            let mut req: *const c_void = std::ptr::null();
            // SAFETY: `code` is live; the requirement is ours (create rule).
            let status = unsafe { SecCodeCopyDesignatedRequirement(code, 0, &mut req) };
            if status != 0 || req.is_null() {
                return Err(format!("{what}: no designated requirement ({status})"));
            }
            // SAFETY: a SecRequirement we own.
            let requirement =
                unsafe { SecRequirement::wrap_under_create_rule(req.cast_mut().cast()) };
            Ok(Identity {
                requirement,
                team: sig.team,
            })
        }

        /// Whether `peer`'s process is the app (see the module docs).
        pub fn genuine(&self, peer: &Peer) -> Verdict {
            let pid = peer.pid;
            let mut attrs = GuestAttributes::new();
            let token;
            match &peer.audit_token {
                Some(t) => {
                    token = CFData::from_buffer(t);
                    attrs.set_audit_token(token.as_concrete_TypeRef());
                }
                None => attrs.set_pid(pid as libc::pid_t),
            }
            let code = SecCode::copy_guest_with_attribues(None, &attrs, Flags::NONE)
                .map_err(|e| format!("process {pid}: {e}"))?;
            code.check_validity(Flags::NONE, &self.requirement)
                .map_err(|e| format!("process {pid} is not signed as this hub: {e}"))?;
            let what = format!("process {pid}");
            let sig = signature(code.as_concrete_TypeRef().cast(), &what)?;
            if sig.flags.unwrap_or(0) & RUNTIME == 0 {
                return Err(format!("{what} runs without the hardened runtime"));
            }
            if sig.team != self.team {
                return Err(format!(
                    "{what} has Team ID {:?}, this hub {:?}",
                    sig.team, self.team
                ));
            }
            Ok(())
        }
    }
}

/// A verifier for tests: the processes it is given are genuine, no other is.
#[derive(Debug, Default, Clone)]
pub struct Fixed {
    pub genuine: BTreeSet<u32>,
    pub signed: bool,
}

impl Fixed {
    pub fn of(pids: impl IntoIterator<Item = u32>) -> Fixed {
        Fixed {
            genuine: pids.into_iter().collect(),
            signed: false,
        }
    }
}

impl Verifier for Fixed {
    fn genuine(&self, pid: u32) -> Verdict {
        if self.genuine.contains(&pid) {
            Ok(())
        } else {
            Err(format!("process {pid} is not the app"))
        }
    }

    fn signed(&self) -> bool {
        self.signed
    }
}

/// TEST ONLY (feature `test-verifier`, never in a shipped build): a process is the app when it
/// runs the hub's own executable file, signed or not. It is [`Real`]'s "the same file" without
/// the signature, for a test build of the app, which has none: a window the app opens again while
/// its hub runs on is given a fresh key as a signed install's would be (plan/19-pencere-kaniti-tr.md
/// §2). The file is compared as the system knows it (Unix: device and inode; Windows: volume and
/// file index), not by its name.
#[cfg(feature = "test-verifier")]
#[derive(Debug, Clone)]
pub struct SameExe {
    pub exe: std::path::PathBuf,
}

#[cfg(feature = "test-verifier")]
impl SameExe {
    /// This process's own executable.
    pub fn of_self() -> Result<SameExe, String> {
        let exe = std::env::current_exe().map_err(|e| format!("this hub's executable: {e}"))?;
        Ok(SameExe { exe })
    }
}

#[cfg(feature = "test-verifier")]
impl Verifier for SameExe {
    fn genuine(&self, pid: u32) -> Verdict {
        let ours = same_exe::file_at(&self.exe)?;
        if same_exe::file_of_process(pid)? == ours {
            Ok(())
        } else {
            Err(format!("process {pid} does not run {}", self.exe.display()))
        }
    }

    fn signed(&self) -> bool {
        false
    }
}

#[cfg(feature = "test-verifier")]
mod same_exe {
    use std::path::Path;

    /// Which file `path` is.
    #[cfg(unix)]
    pub fn file_at(path: &Path) -> Result<(u64, u64), String> {
        use std::os::unix::fs::MetadataExt;
        let m = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok((m.dev(), m.ino()))
    }

    #[cfg(windows)]
    pub fn file_at(path: &Path) -> Result<(u32, u64), String> {
        super::authenticode::file_of(path)
    }

    #[cfg(not(any(unix, windows)))]
    pub fn file_at(path: &Path) -> Result<(u64, u64), String> {
        Err(format!("{}: {}", path.display(), super::CANNOT_VERIFY))
    }

    /// Which file process `pid` runs.
    #[cfg(target_os = "linux")]
    pub fn file_of_process(pid: u32) -> Result<(u64, u64), String> {
        file_at(Path::new(&format!("/proc/{pid}/exe")))
    }

    #[cfg(target_os = "macos")]
    pub fn file_of_process(pid: u32) -> Result<(u64, u64), String> {
        let pid = libc::c_int::try_from(pid).map_err(|_| format!("process {pid}: no such pid"))?;
        let mut buf = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        // SAFETY: `buf` holds as many bytes as it says.
        let n = unsafe { libc::proc_pidpath(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
        if n <= 0 {
            return Err(format!(
                "process {pid}'s executable: {}",
                std::io::Error::last_os_error()
            ));
        }
        buf.truncate(n as usize);
        let path = std::path::PathBuf::from(
            <std::ffi::OsString as std::os::unix::ffi::OsStringExt>::from_vec(buf),
        );
        file_at(&path)
    }

    #[cfg(windows)]
    pub fn file_of_process(pid: u32) -> Result<(u32, u64), String> {
        file_at(&super::authenticode::image_of(pid)?)
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    pub fn file_of_process(pid: u32) -> Result<(u64, u64), String> {
        Err(format!("process {pid}: {}", super::CANNOT_VERIFY))
    }
}

/// The key a hub keeps from its stdin: an unsigned hub keeps it; a signed one only when the
/// process that started it (`parent`) is genuine.
pub fn piped_key<K>(key: Option<K>, verifier: &dyn Verifier, parent: Option<u32>) -> Option<K> {
    let key = key?;
    if !verifier.signed() {
        return Some(key);
    }
    parent
        .is_some_and(|p| verifier.genuine(p).is_ok())
        .then_some(key)
}

/// The process that started this one, as the system says it now.
pub fn parent_pid() -> Option<u32> {
    #[cfg(unix)]
    {
        // SAFETY: getppid has no preconditions and cannot fail.
        let p = unsafe { libc::getppid() };
        u32::try_from(p).ok().filter(|&p| p > 1)
    }
    #[cfg(windows)]
    {
        win::parent_pid()
    }
    #[cfg(not(any(unix, windows)))]
    {
        None
    }
}

#[cfg(windows)]
mod win {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };

    pub fn parent_pid() -> Option<u32> {
        let me = std::process::id();
        // SAFETY: a snapshot of the processes; closed below.
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap == INVALID_HANDLE_VALUE {
            return None;
        }
        // SAFETY: zero is a valid PROCESSENTRY32W before its size is set.
        let mut e: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut found = None;
        // SAFETY: `snap` is live and `e` is sized for the call.
        let mut more = unsafe { Process32FirstW(snap, &mut e) } != 0;
        while more {
            if e.th32ProcessID == me {
                found = Some(e.th32ParentProcessID).filter(|&p| p != 0);
                break;
            }
            // SAFETY: as above.
            more = unsafe { Process32NextW(snap, &mut e) } != 0;
        }
        // SAFETY: the snapshot is ours, closed once.
        unsafe { CloseHandle(snap) };
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_builds_verifier_takes_no_process_and_counts_the_hub_unsigned() {
        // A test runs from the build's folder, the user's: on Linux not a root-only install, so
        // unsigned and verifying no one; on Windows its executable is not signed; on macOS it is
        // unsigned, or signed ad hoc by the linker; elsewhere nothing verifies.
        let me = std::process::id();
        for pid in [me, 1, 0, u32::MAX] {
            let v = Real.genuine(pid);
            #[cfg(target_os = "linux")]
            assert!(
                v.as_ref()
                    .is_err_and(|e| e.contains("root's") || e.contains("others")),
                "{v:?}"
            );
            #[cfg(windows)]
            assert!(
                v.as_ref().is_err_and(|e| e.contains("no valid signature")),
                "{v:?}"
            );
            #[cfg(target_os = "macos")]
            assert!(
                v.as_ref()
                    .is_err_and(|e| e.contains("ad hoc") || e.contains("not signed")),
                "{v:?}"
            );
            #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
            assert_eq!(v, Err(CANNOT_VERIFY.to_string()));
        }
        assert!(!Real.signed());
        // So a piped key is kept, whoever started the hub.
        assert_eq!(piped_key(Some(7), &Real, None), Some(7));
        assert_eq!(piped_key(Some(7), &Real, Some(me)), Some(7));
    }

    #[test]
    fn a_signed_hub_keeps_a_piped_key_only_from_a_genuine_parent() {
        let mut v = Fixed::of([10]);
        assert_eq!(piped_key(Some(7), &v, Some(11)), Some(7), "unsigned: kept");
        v.signed = true;
        assert_eq!(piped_key(Some(7), &v, Some(10)), Some(7));
        assert_eq!(
            piped_key(Some(7), &v, Some(11)),
            None,
            "a parent that is not the app"
        );
        assert_eq!(piped_key(Some(7), &v, None), None, "no parent known");
        assert_eq!(piped_key(None::<u32>, &v, Some(10)), None);
    }

    /// Linux: a root-only install (`sleep` from the system's package) is signed; a process that
    /// runs it, with a clean environment, is genuine. Another program, `LD_PRELOAD` or
    /// `LD_LIBRARY_PATH`, a tracer, or a folder others can write: not.
    #[cfg(target_os = "linux")]
    #[test]
    fn on_linux_only_the_installed_app_untraced_and_with_no_loader_override_is_genuine() {
        use super::linux::{Installed, loader_override, root_only, tracer};
        let sleep = Installed {
            exe: std::fs::canonicalize("/usr/bin/sleep").unwrap(),
        };
        assert_eq!(sleep.signed(), Ok(()), "{}", sleep.exe.display());
        let run = |env: &[(&str, &str)]| {
            let mut c = std::process::Command::new(&sleep.exe);
            c.arg("30").env_clear();
            for (k, v) in env {
                c.env(k, v);
            }
            c.spawn().unwrap()
        };
        let mut clean = run(&[("PATH", "/usr/bin")]);
        let mut preload = run(&[("LD_PRELOAD", "")]);
        let mut libs = run(&[("LD_LIBRARY_PATH", "/usr/lib")]);
        // Read once each has started: /proc/<pid>/exe is the new program after exec, and its
        // environment is in place (during the exec it reads empty).
        let started = |pid: u32| {
            for _ in 0..200 {
                if std::fs::read_link(format!("/proc/{pid}/exe")).ok().as_ref() == Some(&sleep.exe)
                    && std::fs::read(format!("/proc/{pid}/environ")).is_ok_and(|e| !e.is_empty())
                {
                    return;
                }
                // sleep-ok: polling another process's exec, there is no event to wait on
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            panic!("process {pid} did not start {}", sleep.exe.display());
        };
        for c in [&clean, &preload, &libs] {
            started(c.id());
        }
        let clean_v = sleep.genuine(clean.id());
        let preload_v = sleep.genuine(preload.id());
        let libs_v = sleep.genuine(libs.id());
        let other_v = sleep.genuine(std::process::id());
        for c in [&mut clean, &mut preload, &mut libs] {
            let _ = c.kill();
            let _ = c.wait();
        }
        assert_eq!(clean_v, Ok(()));
        assert!(
            preload_v.as_ref().is_err_and(|e| e.contains("LD_PRELOAD")),
            "{preload_v:?}"
        );
        assert!(
            libs_v
                .as_ref()
                .is_err_and(|e| e.contains("LD_LIBRARY_PATH")),
            "{libs_v:?}"
        );
        assert!(
            other_v.as_ref().is_err_and(|e| e.contains("runs")),
            "{other_v:?}"
        );

        // A folder others can write (/tmp), and a file of the user's: not root-only.
        assert!(root_only(std::path::Path::new("/tmp")).is_err_and(|e| e.contains("others")));
        let mine = std::env::temp_dir().join(format!("fa-verify-{}", std::process::id()));
        std::fs::write(&mine, b"").unwrap();
        let v = root_only(&mine);
        std::fs::remove_file(&mine).unwrap();
        assert!(v.is_err());

        assert_eq!(tracer("Name:\tx\nTracerPid:\t0\nUid:\t1\n"), Some(0));
        assert_eq!(tracer("TracerPid:\t4242\n"), Some(4242));
        assert_eq!(tracer("Name:\tx\n"), None);
        assert_eq!(
            loader_override(b"A=1\0LD_PRELOAD=/x.so\0"),
            Some("LD_PRELOAD")
        );
        assert_eq!(
            loader_override(b"LD_PRELOADX=1\0LD_LIBRARY_PATHS=1\0"),
            None
        );
        assert_eq!(loader_override(b""), None);
    }

    /// The child [`on_windows_only_the_same_file_signed_with_the_same_certificate_is_genuine`]
    /// runs (a copy of this test executable): it waits for its stdin to end. Alone, it ends at
    /// once.
    #[cfg(windows)]
    #[test]
    #[ignore = "the child of the Authenticode test"]
    fn waits_for_its_stdin_to_end() {
        if std::env::var_os("FAUSTIAN_TEST_WAIT").is_some() {
            let _ = std::io::Read::read_to_end(&mut std::io::stdin(), &mut Vec::new());
        }
    }

    /// Windows: copies of this test executable, one signed with throwaway certificate A, one
    /// with throwaway certificate B, one unsigned (A and B are trusted on the runner for that
    /// run only; the CI step makes them and deletes them). A process running the file signed
    /// with A is genuine to a hub of that file. Not genuine: the B-signed file to a hub signed
    /// with A, the unsigned one, another file, a process that has ended.
    #[cfg(windows)]
    #[test]
    #[ignore = "needs throwaway signing certificates (FAUSTIAN_TEST_CERT_A, _B, FAUSTIAN_SIGNTOOL): a step of faustian-hub-wire.yml"]
    fn on_windows_only_the_same_file_signed_with_the_same_certificate_is_genuine() {
        use super::authenticode::{Signed, file_of};
        let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("{k} is not set"));
        let signtool = var("FAUSTIAN_SIGNTOOL");
        let dir = tempfile::tempdir().unwrap();
        let me = std::env::current_exe().unwrap();
        let copy = |name: &str, cert: Option<&str>| {
            let p = dir.path().join(name);
            std::fs::copy(&me, &p).unwrap();
            if let Some(thumb) = cert {
                let out = std::process::Command::new(&signtool)
                    .args(["sign", "/fd", "SHA256", "/s", "My", "/sha1", thumb])
                    .arg(&p)
                    .output()
                    .unwrap();
                assert!(
                    out.status.success(),
                    "signtool: {}{}",
                    String::from_utf8_lossy(&out.stdout),
                    String::from_utf8_lossy(&out.stderr)
                );
            }
            p
        };
        let a = copy("a.exe", Some(&var("FAUSTIAN_TEST_CERT_A")));
        let b = copy("b.exe", Some(&var("FAUSTIAN_TEST_CERT_B")));
        let c = copy("c.exe", None);
        let run = |exe: &std::path::Path| {
            std::process::Command::new(exe)
                .args([
                    "--ignored",
                    "--exact",
                    "verify::tests::waits_for_its_stdin_to_end",
                ])
                .env("FAUSTIAN_TEST_WAIT", "1")
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .unwrap()
        };

        let hub = Signed::of(&a).expect("the A-signed file verifies");
        let signed_b = Signed::of(&b).expect("the B-signed file verifies");
        assert_ne!(hub.signer, signed_b.signer, "A and B are two certificates");
        let unsigned = Signed::of(&c);
        assert!(
            unsigned
                .as_ref()
                .is_err_and(|e| e.contains("no valid signature")),
            "{unsigned:?}"
        );

        let mut pa = run(&a);
        let mut pb = run(&b);
        let mut pc = run(&c);
        let same = hub.genuine(pa.id());
        // A hub that is file b (or c) but signed with A's certificate: b's process is the same
        // file, its signature is B's; c's has none.
        let as_b = Signed {
            signer: hub.signer.clone(),
            ..signed_b.clone()
        }
        .genuine(pb.id());
        let as_c = Signed {
            exe: c.clone(),
            file: file_of(&c).unwrap(),
            signer: hub.signer.clone(),
        }
        .genuine(pc.id());
        let other_file = hub.genuine(pb.id());
        let this_test = hub.genuine(std::process::id());
        let a_pid = pa.id();
        for p in [&mut pa, &mut pb, &mut pc] {
            drop(p.stdin.take());
            let _ = p.wait();
        }
        let ended = hub.genuine(a_pid);

        assert_eq!(same, Ok(()));
        assert!(
            as_b.as_ref()
                .is_err_and(|e| e.contains("another certificate")),
            "{as_b:?}"
        );
        assert!(
            as_c.as_ref()
                .is_err_and(|e| e.contains("no valid signature")),
            "{as_c:?}"
        );
        assert!(
            other_file.as_ref().is_err_and(|e| e.contains("runs")),
            "{other_file:?}"
        );
        assert!(
            this_test.as_ref().is_err_and(|e| e.contains("runs")),
            "{this_test:?}"
        );
        assert!(ended.is_err(), "a process that has ended: {ended:?}");
    }

    /// The child of the code-signing test, which runs it as a copy of this test executable: it
    /// connects to the socket in `FAUSTIAN_TEST_CONNECT` when that is set, then waits for its
    /// stdin to end. Alone, it ends at once.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "the child of the code-signing test"]
    fn waits_for_its_stdin_to_end() {
        if std::env::var_os("FAUSTIAN_TEST_WAIT").is_none() {
            return;
        }
        let _socket = std::env::var_os("FAUSTIAN_TEST_CONNECT")
            .map(|p| std::os::unix::net::UnixStream::connect(p).expect("connects"));
        let _ = std::io::Read::read_to_end(&mut std::io::stdin(), &mut Vec::new());
    }

    /// macOS: copies of this test executable signed in turn with throwaway certificate A (with
    /// and without the hardened runtime), with throwaway certificate B, ad hoc, and not at all
    /// (A and B live in a keychain the CI step makes for that run and deletes). To a hub signed
    /// with A, a process of A's signature with the hardened runtime is genuine, by its pid and by
    /// its audit token; no other is, nor a process that has ended, whose token names it alone.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "needs throwaway signing identities (FAUSTIAN_TEST_SIGN_A, _B, FAUSTIAN_TEST_KEYCHAIN): a step of faustian-hub-wire.yml"]
    fn on_macos_only_code_signed_as_the_hub_with_the_hardened_runtime_is_genuine() {
        use super::codesign::{Identity, audit_token_of};
        use std::os::fd::AsFd;
        use std::path::{Path, PathBuf};
        use std::process::{Child, Command, Stdio};
        let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("{k} is not set"));
        let keychain = var("FAUSTIAN_TEST_KEYCHAIN");
        let dir = tempfile::tempdir().unwrap();
        let me = std::env::current_exe().unwrap();
        // One identifier for every copy: they differ only in how they are signed.
        let codesign = |p: &Path, args: &[&str]| {
            let out = Command::new("/usr/bin/codesign")
                .args(args)
                .arg(p)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "codesign {args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        };
        let copy = |name: &str, sign: Option<&str>, runtime: bool| -> PathBuf {
            let p = dir.path().join(name);
            std::fs::copy(&me, &p).unwrap();
            match sign {
                None => codesign(&p, &["--remove-signature"]),
                Some(who) => {
                    let mut args = vec![
                        "--force",
                        "--sign",
                        who,
                        "--identifier",
                        "org.faustian.ui-proof-test",
                    ];
                    if who != "-" {
                        args.extend(["--keychain", &keychain]);
                    }
                    if runtime {
                        args.extend(["--options", "runtime"]);
                    }
                    codesign(&p, &args);
                }
            }
            p
        };
        let (cert_a, cert_b) = (var("FAUSTIAN_TEST_SIGN_A"), var("FAUSTIAN_TEST_SIGN_B"));
        let a = copy("a", Some(&cert_a), true);
        let b = copy("b", Some(&cert_b), true);
        let no_runtime = copy("n", Some(&cert_a), false);
        let ad_hoc = copy("h", Some("-"), true);
        let unsigned = copy("u", None, false);

        let hub = Identity::of_path(&a).expect("the A-signed file has an identity");
        assert!(Identity::of_path(&b).is_ok(), "B is a certificate too");
        let e = Identity::of_path(&ad_hoc).err().unwrap_or_default();
        assert!(e.contains("ad hoc"), "{e}");
        let e = Identity::of_path(&unsigned).err().unwrap_or_default();
        assert!(e.contains("not signed"), "{e}");

        let socket = dir.path().join("s");
        let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        let run = |exe: &Path, connect: bool| -> Child {
            let mut c = Command::new(exe);
            c.args([
                "--ignored",
                "--exact",
                "verify::tests::waits_for_its_stdin_to_end",
            ])
            .env("FAUSTIAN_TEST_WAIT", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
            if connect {
                c.env("FAUSTIAN_TEST_CONNECT", &socket);
            }
            c.spawn().unwrap()
        };
        // The signed children that connect; the token is the kernel's, read at the hub's end.
        let token_of = |child: &Child| {
            let (s, _) = listener.accept().unwrap();
            let token = audit_token_of(s.as_fd()).expect("a local socket has the peer's token");
            (child.id(), token)
        };
        let mut pa = run(&a, true);
        let (a_pid, a_token) = token_of(&pa);
        let mut pb = run(&b, true);
        let (_, b_token) = token_of(&pb);
        let mut pn = run(&no_runtime, false);
        let mut ph = run(&ad_hoc, false);
        // On Apple silicon the kernel does not run unsigned code: its process ends at once.
        let mut pu = run(&unsigned, false);
        let peer = |pid: u32, audit_token: Option<[u8; 32]>| Peer { pid, audit_token };

        let by_pid = hub.genuine(&Peer::pid(a_pid));
        let by_token = hub.genuine(&peer(a_pid, Some(a_token)));
        // The token names the process, whatever pid comes with it.
        let b_token_a_pid = hub.genuine(&peer(a_pid, Some(b_token)));
        let as_b = hub.genuine(&Peer::pid(pb.id()));
        let as_n = hub.genuine(&Peer::pid(pn.id()));
        let as_h = hub.genuine(&Peer::pid(ph.id()));
        let as_u = hub.genuine(&Peer::pid(pu.id()));
        let this_test = hub.genuine(&Peer::pid(std::process::id()));
        for p in [&mut pa, &mut pb, &mut pn, &mut ph, &mut pu] {
            drop(p.stdin.take());
            let _ = p.wait();
        }
        let ended = hub.genuine(&peer(a_pid, Some(a_token)));

        assert_eq!(by_pid, Ok(()));
        assert_eq!(by_token, Ok(()));
        let not_as_hub = |v: &Verdict| v.as_ref().is_err_and(|e| e.contains("not signed as"));
        assert!(not_as_hub(&b_token_a_pid), "{b_token_a_pid:?}");
        assert!(not_as_hub(&as_b), "{as_b:?}");
        assert!(
            as_n.as_ref().is_err_and(|e| e.contains("hardened runtime")),
            "{as_n:?}"
        );
        assert!(not_as_hub(&as_h), "{as_h:?}");
        assert!(as_u.is_err(), "{as_u:?}");
        assert!(this_test.is_err(), "{this_test:?}");
        assert!(ended.is_err(), "a process that has ended: {ended:?}");
    }

    /// The test-build stand-in takes a process that runs the hub's own file (here, this test
    /// binary) and no other (here, the system's shell or `cmd.exe`).
    #[cfg(all(feature = "test-verifier", any(unix, windows)))]
    #[test]
    fn a_test_build_takes_a_process_of_the_hubs_own_file_alone() {
        let v = SameExe::of_self().unwrap();
        assert_eq!(v.genuine(std::process::id()), Ok(()));
        assert!(!v.signed());
        #[cfg(unix)]
        let mut other = std::process::Command::new("/bin/sh")
            .args(["-c", "read x"])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        #[cfg(windows)]
        let mut other = std::process::Command::new("cmd.exe")
            .args(["/c", "pause"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let r = v.genuine(other.id());
        drop(other.stdin.take());
        let _ = other.wait();
        assert!(r.is_err(), "{r:?}");
    }

    #[test]
    fn the_parent_is_the_process_that_started_this_one() {
        let parent = parent_pid().expect("a test has a parent");
        assert_ne!(parent, std::process::id());
    }
}
