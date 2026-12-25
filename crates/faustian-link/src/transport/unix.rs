//! The Unix domain socket (macOS, Linux).

use crate::LinkError;
use std::io;
use std::path::Path;
use tokio::net::UnixStream;

/// Connects, and refuses a socket whose server runs as another user (the client's half of
/// plan/11 §6.1's peer check: a hub proves nothing with the cookie, so the client checks the
/// peer's UID before it writes anything). In a `0700` folder only the user can bind there, but the
/// folder's mode is the hub's to keep, not the client's to trust.
pub async fn connect(path: &Path) -> Result<UnixStream, LinkError> {
    let stream = UnixStream::connect(path)
        .await
        .map_err(|e| match e.kind() {
            io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused => {
                LinkError::NotRunning(format!("no hub at {}: {e}", path.display()))
            }
            _ => LinkError::Io(e),
        })?;
    let theirs = stream.peer_cred().map_err(LinkError::Io)?.uid();
    // SAFETY: geteuid has no preconditions and cannot fail.
    let ours = unsafe { libc::geteuid() };
    if theirs != ours {
        return Err(LinkError::WrongOwner(format!(
            "the hub's socket {} is served by uid {theirs}, we run as uid {ours}",
            path.display()
        )));
    }
    Ok(stream)
}
