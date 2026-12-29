//! Where the hub accepts connections: `R/remote/hub.sock` or the named pipe, as
//! `faustian_link::discover` names it (plan/13, "Windows boru adının özeti"; this module keeps no
//! copy of the rule).
//!
//! - **Unix:** the socket is bound in `R/remote` (owner-only, made by the life cycle) and set to
//!   0600. A stale socket file is the life cycle's to remove (`faustian_hub_life::start`, after it
//!   has dialled it); binding over a file that is still there fails.
//! - **Windows:** every pipe instance gets an owner-only DACL (one ACE: this process's user, full
//!   access; protected, nothing inherited), so another local user cannot open it. The **first**
//!   instance is created with `FILE_FLAG_FIRST_PIPE_INSTANCE`: if a pipe of that name exists
//!   already (another hub, or another user who created the name first to squat it), binding fails
//!   instead of joining that pipe as one more instance. Remote clients are refused. This is the
//!   listener's half of the squatting defence; the client's half (refusing a pipe whose server is
//!   another user) is `faustian_link::transport::npipe`.
//!
//! Each accepted client comes with its process, as the system names it
//! ([`Listener::accept_peer`]): its id (`LOCAL_PEEREPID` on macOS, `SO_PEERCRED` on Linux,
//! `GetNamedPipeClientProcessId` on Windows) and on macOS its audit token (`LOCAL_PEERTOKEN`).
//! `None` when the system does not say.

use crate::verify::Peer;
use faustian_link::discover::Address;
use faustian_link::transport::BoxIo;
use std::io;

/// A bound listener.
pub struct Listener {
    imp: imp::Listener,
    address: Address,
}

impl Listener {
    /// Binds `address`.
    pub fn bind(address: &Address) -> io::Result<Self> {
        Ok(Listener {
            imp: imp::Listener::bind(address)?,
            address: address.clone(),
        })
    }

    pub fn address(&self) -> &Address {
        &self.address
    }

    /// The next client.
    pub async fn accept(&mut self) -> io::Result<BoxIo> {
        Ok(self.imp.accept().await?.0)
    }

    /// The next client, and its process (see the module docs).
    pub async fn accept_peer(&mut self) -> io::Result<(BoxIo, Option<Peer>)> {
        self.imp.accept().await
    }
}

#[cfg(unix)]
mod imp {
    use super::*;
    use tokio::net::UnixListener;

    pub struct Listener(UnixListener);

    impl Listener {
        pub fn bind(address: &Address) -> io::Result<Self> {
            let Address::Socket(path) = address else {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "named pipes are Windows only",
                ));
            };
            let l = UnixListener::bind(path)?;
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
            Ok(Listener(l))
        }

        pub async fn accept(&mut self) -> io::Result<(BoxIo, Option<Peer>)> {
            let (s, _) = self.0.accept().await?;
            let pid = s
                .peer_cred()
                .ok()
                .and_then(|c| c.pid())
                .and_then(|p| u32::try_from(p).ok())
                .filter(|&p| p != 0);
            let peer = pid.map(|pid| Peer {
                pid,
                audit_token: audit_token(&s),
            });
            Ok((Box::new(s), peer))
        }
    }

    #[cfg(target_os = "macos")]
    fn audit_token(s: &tokio::net::UnixStream) -> Option<[u8; 32]> {
        use std::os::fd::AsFd;
        crate::verify::codesign::audit_token_of(s.as_fd())
    }

    #[cfg(not(target_os = "macos"))]
    fn audit_token(_: &tokio::net::UnixStream) -> Option<[u8; 32]> {
        None
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};

    pub struct Listener {
        name: String,
        next: NamedPipeServer,
        sd: sd::OwnerOnly,
    }

    impl Listener {
        pub fn bind(address: &Address) -> io::Result<Self> {
            let Address::Pipe(name) = address else {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "Unix sockets are not used on Windows",
                ));
            };
            let sd = sd::OwnerOnly::new()?;
            let next = create(name, &sd, true).map_err(|e| {
                // ERROR_ACCESS_DENIED: the name exists already (FILE_FLAG_FIRST_PIPE_INSTANCE), or
                // is held by another user whose DACL keeps us out. Either way, not ours to join.
                if e.raw_os_error() == Some(5) {
                    io::Error::new(
                        io::ErrorKind::AddrInUse,
                        format!(
                            "a pipe named {name} exists already (another hub, or another local user holding the name); not listening"
                        ),
                    )
                } else {
                    e
                }
            })?;
            Ok(Listener {
                name: name.clone(),
                next,
                sd,
            })
        }

        pub async fn accept(&mut self) -> io::Result<(BoxIo, Option<Peer>)> {
            self.next.connect().await?;
            let fresh = create(&self.name, &self.sd, false)?;
            let conn = std::mem::replace(&mut self.next, fresh);
            let peer = client_pid(&conn).map(Peer::pid);
            Ok((Box::new(conn), peer))
        }
    }

    fn client_pid(pipe: &NamedPipeServer) -> Option<u32> {
        use std::os::windows::io::AsRawHandle;
        let mut pid = 0u32;
        // SAFETY: the handle is the live, connected pipe `pipe` owns; `pid` is ours to write.
        let ok = unsafe {
            windows_sys::Win32::System::Pipes::GetNamedPipeClientProcessId(
                pipe.as_raw_handle() as _,
                &mut pid,
            )
        };
        (ok != 0 && pid != 0).then_some(pid)
    }

    fn create(name: &str, sd: &sd::OwnerOnly, first: bool) -> io::Result<NamedPipeServer> {
        let mut attrs = sd.attributes();
        // SAFETY: `attrs` points at a SECURITY_ATTRIBUTES whose descriptor `sd` owns and keeps
        // alive; the call copies what it needs.
        unsafe {
            ServerOptions::new()
                .first_pipe_instance(first)
                .reject_remote_clients(true)
                .create_with_security_attributes_raw(
                    name,
                    (&mut attrs as *mut windows_sys::Win32::Security::SECURITY_ATTRIBUTES).cast(),
                )
        }
    }

    pub mod sd {
        //! The owner-only security descriptor.
        use std::io;
        use std::ptr::null_mut;
        use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LocalFree};
        use windows_sys::Win32::Security::Authorization::{
            ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
            SDDL_REVISION_1,
        };
        use windows_sys::Win32::Security::{
            GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY,
            TOKEN_USER, TokenUser,
        };
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

        pub struct OwnerOnly {
            sd: PSECURITY_DESCRIPTOR,
        }

        // SAFETY: the descriptor is immutable after creation and only read by the OS.
        unsafe impl Send for OwnerOnly {}
        unsafe impl Sync for OwnerOnly {}

        impl OwnerOnly {
            pub fn new() -> io::Result<Self> {
                let sid = user_sid()?;
                // P: protected (nothing inherited); one ACE: allow GENERIC_ALL to our user.
                let sddl = format!("D:P(A;;GA;;;{sid})");
                let wide: Vec<u16> = sddl.encode_utf16().chain(Some(0)).collect();
                let mut sd: PSECURITY_DESCRIPTOR = null_mut();
                // SAFETY: a NUL-terminated wide string; `sd` receives a LocalAlloc'd descriptor.
                let ok = unsafe {
                    ConvertStringSecurityDescriptorToSecurityDescriptorW(
                        wide.as_ptr(),
                        SDDL_REVISION_1,
                        &mut sd,
                        null_mut(),
                    )
                };
                if ok == 0 {
                    return Err(io::Error::last_os_error());
                }
                Ok(OwnerOnly { sd })
            }

            pub fn attributes(&self) -> SECURITY_ATTRIBUTES {
                SECURITY_ATTRIBUTES {
                    nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                    lpSecurityDescriptor: self.sd,
                    bInheritHandle: 0,
                }
            }
        }

        impl Drop for OwnerOnly {
            fn drop(&mut self) {
                // SAFETY: allocated by ConvertStringSecurityDescriptorToSecurityDescriptorW.
                unsafe { LocalFree(self.sd) };
            }
        }

        /// This process's user SID as text (`S-1-5-21-…`).
        pub fn user_sid() -> io::Result<String> {
            let mut token: HANDLE = null_mut();
            // SAFETY: a pseudo handle for this process; `token` is closed below.
            if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
                return Err(io::Error::last_os_error());
            }
            let mut len = 0u32;
            // SAFETY: the first call only reports the size.
            unsafe { GetTokenInformation(token, TokenUser, null_mut(), 0, &mut len) };
            let mut buf = vec![0u64; (len as usize).max(64).div_ceil(8)];
            let size = (buf.len() * 8) as u32;
            // SAFETY: `buf` has `size` writable bytes, aligned for TOKEN_USER.
            let ok = unsafe {
                GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), size, &mut len)
            };
            let err = io::Error::last_os_error();
            // SAFETY: closing the token opened above.
            unsafe { CloseHandle(token) };
            if ok == 0 {
                return Err(err);
            }
            // SAFETY: `buf` holds a TOKEN_USER written by GetTokenInformation.
            let user = unsafe { &*(buf.as_ptr().cast::<TOKEN_USER>()) };
            let mut p: *mut u16 = null_mut();
            // SAFETY: the SID lives in `buf`; the string is freed with LocalFree below.
            if unsafe { ConvertSidToStringSidW(user.User.Sid, &mut p) } == 0 || p.is_null() {
                return Err(io::Error::last_os_error());
            }
            let mut n = 0;
            // SAFETY: a NUL-terminated wide string from the API.
            let text = unsafe {
                while *p.add(n) != 0 {
                    n += 1;
                }
                String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
            };
            // SAFETY: allocated by ConvertSidToStringSidW.
            unsafe { LocalFree(p.cast()) };
            Ok(text)
        }
    }
}

/// The DACL of a pipe instance as SDDL (`D:P(A;;FA;;;S-1-5-…)`), for tests and the doctor.
#[cfg(windows)]
pub fn pipe_dacl(pipe: &impl std::os::windows::io::AsRawHandle) -> io::Result<String> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::{
        ConvertSecurityDescriptorToStringSecurityDescriptorW, GetSecurityInfo, SDDL_REVISION_1,
        SE_KERNEL_OBJECT,
    };
    use windows_sys::Win32::Security::{DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR};
    let mut sd: PSECURITY_DESCRIPTOR = null_mut();
    // SAFETY: a live handle; `sd` receives a LocalAlloc'd descriptor.
    let rc = unsafe {
        GetSecurityInfo(
            pipe.as_raw_handle(),
            SE_KERNEL_OBJECT,
            DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            &mut sd,
        )
    };
    if rc != 0 {
        return Err(io::Error::from_raw_os_error(rc as i32));
    }
    let mut s: *mut u16 = null_mut();
    // SAFETY: `sd` is a valid descriptor; `s` is freed with LocalFree below.
    let ok = unsafe {
        ConvertSecurityDescriptorToStringSecurityDescriptorW(
            sd,
            SDDL_REVISION_1,
            DACL_SECURITY_INFORMATION,
            &mut s,
            null_mut(),
        )
    };
    let text = if ok != 0 && !s.is_null() {
        let mut n = 0;
        // SAFETY: a NUL-terminated wide string from the API.
        unsafe {
            while *s.add(n) != 0 {
                n += 1;
            }
            let t = String::from_utf16_lossy(std::slice::from_raw_parts(s, n));
            LocalFree(s.cast());
            Ok(t)
        }
    } else {
        Err(io::Error::last_os_error())
    };
    // SAFETY: allocated by GetSecurityInfo.
    unsafe { LocalFree(sd) };
    text
}

/// This process's user SID as text (Windows).
#[cfg(windows)]
pub fn user_sid() -> io::Result<String> {
    imp::sd::user_sid()
}

/// The full text of a SID as SDDL may write it (`S-1-5-21-…`, or an alias of a well-known
/// account: `LA` is the built-in administrator, `SY` the system, …), for tests that read
/// [`pipe_dacl`]: SDDL writes the alias when the SID has one.
#[cfg(windows)]
pub fn full_sid(sid: &str) -> io::Result<String> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSidToSidW,
    };
    use windows_sys::Win32::Security::PSID;
    let wide: Vec<u16> = sid.encode_utf16().chain(Some(0)).collect();
    let mut bin: PSID = null_mut();
    // SAFETY: `wide` is NUL-terminated; `bin` receives a LocalAlloc'd SID, freed below.
    if unsafe { ConvertStringSidToSidW(wide.as_ptr(), &mut bin) } == 0 || bin.is_null() {
        return Err(io::Error::last_os_error());
    }
    let mut p: *mut u16 = null_mut();
    // SAFETY: `bin` is the SID made above; `p` is freed with LocalFree below.
    let ok = unsafe { ConvertSidToStringSidW(bin, &mut p) } != 0 && !p.is_null();
    let text = if ok {
        let mut n = 0;
        // SAFETY: a NUL-terminated wide string from the API.
        unsafe {
            while *p.add(n) != 0 {
                n += 1;
            }
            let t = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            LocalFree(p.cast());
            Ok(t)
        }
    } else {
        Err(io::Error::last_os_error())
    };
    // SAFETY: allocated by ConvertStringSidToSidW.
    unsafe { LocalFree(bin.cast()) };
    text
}
