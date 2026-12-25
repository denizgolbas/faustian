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
    // SAFETY: geteuid has no preconditions and cannot fail.
    connect_as(path, unsafe { libc::geteuid() }).await
}

/// [`connect`], with the uid the server must run as (a test stands in for another user with it).
async fn connect_as(path: &Path, ours: libc::uid_t) -> Result<UnixStream, LinkError> {
    let stream = UnixStream::connect(path)
        .await
        .map_err(|e| match e.kind() {
            io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused => {
                LinkError::NotRunning(format!("no hub at {}: {e}", path.display()))
            }
            // The OS's limit on a socket path (about 104 bytes on macOS, 108 on Linux).
            io::ErrorKind::InvalidInput => LinkError::Io(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "the hub's socket path {} ({} bytes) is too long for a Unix socket: \
                     use a data root with a shorter path (FAUSTIAN_HOME): {e}",
                    path.display(),
                    path.as_os_str().len()
                ),
            )),
            _ => LinkError::Io(e),
        })?;
    let theirs = stream.peer_cred().map_err(LinkError::Io)?.uid();
    if theirs != ours {
        return Err(LinkError::WrongOwner(format!(
            "the hub's socket {} is served by uid {theirs}, we run as uid {ours}",
            path.display()
        )));
    }
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_socket_served_by_another_uid_is_wrong_owner() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hub.sock");
        let _listener = tokio::net::UnixListener::bind(&path).unwrap();
        // SAFETY: as in `connect`.
        let ours = unsafe { libc::geteuid() };
        let err = connect_as(&path, ours.wrapping_add(1)).await.unwrap_err();
        assert!(matches!(err, LinkError::WrongOwner(_)), "{err:?}");
        assert_eq!((err.word(), err.exit()), ("wrong-owner".into(), 5));
        connect_as(&path, ours).await.expect("our own socket");
    }

    #[tokio::test]
    async fn a_too_long_path_says_so() {
        let long = Path::new("/tmp").join("x".repeat(200)).join("hub.sock");
        let err = connect(&long).await.unwrap_err();
        assert!(
            err.to_string().contains("too long for a Unix socket"),
            "{err}"
        );
    }
}
