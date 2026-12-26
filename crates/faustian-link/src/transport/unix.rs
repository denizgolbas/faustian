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
    let theirs = peer_uid(&stream, path)?;
    if theirs != ours {
        return Err(LinkError::WrongOwner(format!(
            "the hub's socket {} is served by uid {theirs}, we run as uid {ours}",
            path.display()
        )));
    }
    Ok(stream)
}

/// The uid the socket's server runs as. A server that let go between our connect and this
/// check (its listener closed with our connection still queued: a hub that is stopping) is not
/// there: `not-running`, as a refused connect is, so a reconnect dials again instead of giving up.
fn peer_uid(stream: &UnixStream, path: &Path) -> Result<libc::uid_t, LinkError> {
    stream
        .peer_cred()
        .map(|c| c.uid())
        .map_err(|e| match e.kind() {
            io::ErrorKind::NotConnected | io::ErrorKind::ConnectionReset => {
                LinkError::NotRunning(format!("the hub at {} let go: {e}", path.display()))
            }
            _ => LinkError::Io(e),
        })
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

    /// A hub that closes its listener while our connection is still queued (it is stopping):
    /// macOS then cannot say who served the socket. That is no hub, and a reconnect may dial
    /// again; it used to be an I/O error that ended the link, and the client stopped dialling.
    /// Linux keeps the server's credentials from the connect, so there the check passes.
    #[tokio::test]
    async fn a_hub_that_let_go_before_the_owner_check_is_not_running() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hub.sock");
        let listener = tokio::net::UnixListener::bind(&path).unwrap();
        let queued = UnixStream::connect(&path).await.unwrap();
        drop(listener);
        match peer_uid(&queued, &path) {
            #[cfg(target_os = "macos")]
            Ok(uid) => panic!("macOS says nothing here, but said uid {uid}"),
            #[cfg(not(target_os = "macos"))]
            // SAFETY: as in `connect`.
            Ok(uid) => assert_eq!(uid, unsafe { libc::geteuid() }),
            Err(e) => {
                assert!(matches!(e, LinkError::NotRunning(_)), "{e:?}");
                assert!(e.may_retry());
            }
        }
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
