//! How bytes reach a hub: a Unix socket, a Windows named pipe, or `ssh … dial-stdio` (plan/11
//! §5.1 `transport/{unix.rs, npipe.rs, ssh.rs}`). Each gives one byte stream; framing, the
//! handshake and everything above are the same for all three.

#[cfg(windows)]
pub mod npipe;
pub mod ssh;
#[cfg(unix)]
pub mod unix;

pub use ssh::SshTarget;

use crate::LinkError;
use crate::discover::Address;
use std::fmt;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncWrite};

/// A byte stream to a hub.
pub trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}

/// A boxed byte stream.
pub type BoxIo = Box<dyn Io>;

/// A future that dials.
pub type DialFuture<'a> = Pin<Box<dyn Future<Output = Result<Dialed, LinkError>> + Send + 'a>>;

/// Something that opens a byte stream to a hub; for tests and embedders (an in-process hub over
/// `tokio::io::duplex`, a relay).
pub trait Dial: Send + Sync {
    fn dial(&self) -> DialFuture<'_>;

    /// Whether this dialer reaches a hub on this computer, so the link answers its cookie
    /// challenge from [`crate::ConnectOpts::cookie`] (a local socket or pipe behind a wrapper that
    /// starts the hub on demand, `faustian-hub-client`). Off by default: an in-process or relayed
    /// stream never gets the cookie.
    fn is_local(&self) -> bool {
        false
    }
}

/// An open byte stream, and how to explain its failure.
pub struct Dialed {
    pub io: BoxIo,
    /// For ssh: what ssh said and how it ended, to explain a connection that closed before the
    /// welcome (no `faustian` there, a refused key).
    pub ssh: Option<ssh::Diagnosis>,
}

impl Dialed {
    pub fn plain(io: BoxIo) -> Self {
        Dialed { io, ssh: None }
    }
}

/// Where to connect.
#[derive(Clone)]
pub enum Target {
    /// A Unix domain socket (macOS, Linux).
    Socket(PathBuf),
    /// A Windows named pipe, `\\.\pipe\…`.
    Pipe(String),
    /// Another computer over SSH: `ssh … faustian daemon dial-stdio` (plan/11 §6.3).
    Ssh(SshTarget),
    /// Anything else that gives a byte stream.
    Custom(Arc<dyn Dial>),
}

impl fmt::Debug for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Target::Socket(p) => write!(f, "Socket({})", p.display()),
            Target::Pipe(p) => write!(f, "Pipe({p})"),
            Target::Ssh(s) => write!(f, "Ssh({})", s.destination),
            Target::Custom(_) => f.write_str("Custom"),
        }
    }
}

impl From<Address> for Target {
    fn from(a: Address) -> Self {
        match a {
            Address::Socket(p) => Target::Socket(p),
            Address::Pipe(p) => Target::Pipe(p),
        }
    }
}

impl Target {
    /// Whether this target reaches a hub on this computer (its cookie is read here). Over ssh
    /// the far side answers the challenge itself, so the cookie never crosses the wire.
    pub fn is_local(&self) -> bool {
        match self {
            Target::Socket(_) | Target::Pipe(_) => true,
            Target::Ssh(_) => false,
            Target::Custom(d) => d.is_local(),
        }
    }

    /// Opens the byte stream.
    pub async fn dial(&self) -> Result<Dialed, LinkError> {
        match self {
            #[cfg(unix)]
            Target::Socket(p) => Ok(Dialed::plain(Box::new(unix::connect(p).await?))),
            #[cfg(not(unix))]
            Target::Socket(p) => Err(LinkError::NotRunning(format!(
                "Unix sockets are not available here ({})",
                p.display()
            ))),
            #[cfg(windows)]
            Target::Pipe(name) => Ok(Dialed::plain(Box::new(npipe::connect(name).await?))),
            #[cfg(not(windows))]
            Target::Pipe(name) => Err(LinkError::NotRunning(format!(
                "named pipes are Windows only ({name})"
            ))),
            Target::Ssh(s) => s.dial().await,
            Target::Custom(d) => d.dial().await,
        }
    }
}
