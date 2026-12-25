//! The hub and a `faustian-link` client meet on the same address (plan/13, "Windows boru adının
//! özeti": `faustian_link::discover` owns the rule, the hub side uses it).
//!
//! The hub starts with `faustian-hub-life`, writes `hub.json.socket` and listens there (Unix socket
//! or named pipe). The client computes the address on its own, from the data root alone, through
//! `faustian_link::discover::DataRoot`, and dials it with `faustian_link::Target` (on Windows that
//! includes the pipe owner check). One byte each way proves both ends are the same pipe or socket.

use faustian_hub_life::{Begin, FakeClock, Hub, HubInfo, Root, hub_json};
use faustian_link::Target;
use faustian_link::discover::{Address, Channel, DataRoot};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn address_text(a: &Address) -> String {
    match a {
        Address::Socket(p) => p.display().to_string(),
        Address::Pipe(n) => n.clone(),
    }
}

#[tokio::test(flavor = "current_thread")]
async fn a_link_client_reaches_the_hub_where_hub_json_says() {
    let dir = tempfile::tempdir().unwrap();
    let root_path = dir.path().join("R");
    let root = Root::new(&root_path);
    let clock = FakeClock::new(1_000);
    let info = HubInfo {
        version: "3.0.0-test".into(),
        build: "hub-life-test".into(),
    };
    let Begin::Owner(mut hub) = Hub::begin(&root, &info, &clock).unwrap() else {
        panic!("a fresh root is ours");
    };

    // The client's own view: an explicitly given root, as FAUSTIAN_HOME would give it.
    let client_view = DataRoot::resolve(Some(&root_path), None, Channel::Preview)
        .unwrap()
        .address();
    let written = hub_json::read(&root.hub_json()).unwrap().unwrap().socket;
    assert_eq!(
        written,
        address_text(&client_view),
        "hub.json names the client's address"
    );
    if cfg!(windows) {
        assert!(
            written.starts_with(r"\\.\pipe\faustian-preview-hub-"),
            "{written}"
        );
    } else {
        assert_eq!(
            written,
            root_path
                .join("remote")
                .join("hub.sock")
                .display()
                .to_string()
        );
    }

    // The hub listens on its address; the client dials its own.
    let server = listen(&root.address());
    hub.ready().unwrap();
    let mut client = Target::from(client_view).dial().await.unwrap().io;
    let mut conn = server.accept().await;

    client.write_all(b"h").await.unwrap();
    let mut b = [0u8; 1];
    conn.read_exact(&mut b).await.unwrap();
    assert_eq!(&b, b"h");
    conn.write_all(b"w").await.unwrap();
    client.read_exact(&mut b).await.unwrap();
    assert_eq!(&b, b"w");

    drop((client, conn));
    hub.stop().unwrap();
}

/// A default root under a home and the same folder given by name meet on one address: naming
/// the default root counts as the default (`DataRoot::resolve`), on the hub side too.
#[test]
fn naming_the_default_root_keeps_the_default_address() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let by_default = Root::default_in(home);
    let link = DataRoot::resolve(
        Some(&home.join(".faustian-preview")),
        Some(home),
        Channel::Preview,
    )
    .unwrap();
    assert!(!link.is_overridden());
    assert_eq!(by_default.address(), link.address());
    assert_eq!(by_default.data_root(), &link);
}

fn try_begin(root: &Root, clock: &FakeClock) -> std::io::Result<Begin> {
    let mut pause = || {};
    Hub::begin_with(
        root,
        &HubInfo {
            version: "3.0.0-test".into(),
            build: "hub-life-test".into(),
        },
        faustian_hub_life::StartOpts {
            clock,
            busy_tries: 0,
            pause: &mut pause,
            dial_pause: &mut || {},
        },
    )
}

/// Something answers at the hub's address but holds no lock (a hub whose lock file was deleted,
/// or another program on the name). Starts are refused, write nothing and count no crash; once
/// it is gone, the next start runs.
#[tokio::test(flavor = "current_thread")]
async fn a_start_never_removes_an_address_that_answers() {
    let dir = tempfile::tempdir().unwrap();
    let root = Root::new(dir.path().join("R"));
    faustian_hub_life::paths::ensure_private_dir(&root.remote_dir()).unwrap();
    let clock = FakeClock::new(1_798_000_000_000);
    let server = listen(&root.address());
    for _ in 0..3 {
        let e = try_begin(&root, &clock).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::AddrInUse, "{e}");
        assert_eq!(hub_json::read(&root.hub_json()).unwrap(), None);
    }
    #[cfg(unix)]
    assert!(
        std::path::Path::new(&root.address_text()).exists(),
        "its socket stays"
    );
    drop(server);
    let Begin::Owner(hub) = try_begin(&root, &clock).unwrap() else {
        panic!("free again");
    };
    assert!(hub.json().crashes.is_empty());
    hub.stop().unwrap();
}

/// `rm run/faustiand.lock` under a running, listening hub: the next start takes a new lock file
/// but finds the live socket and refuses, leaving the running hub's socket and hub.json alone.
#[cfg(unix)]
#[tokio::test(flavor = "current_thread")]
async fn a_deleted_lock_file_does_not_let_a_second_hub_in() {
    let dir = tempfile::tempdir().unwrap();
    let root = Root::new(dir.path().join("R"));
    let clock = FakeClock::new(1_000);
    let Ok(Begin::Owner(mut first)) = try_begin(&root, &clock) else {
        panic!("first hub");
    };
    let server = listen(&root.address());
    first.ready().unwrap();
    let before = hub_json::read(&root.hub_json()).unwrap();
    std::fs::remove_file(root.lock_file()).unwrap();

    let e = try_begin(&root, &clock).unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::AddrInUse, "{e}");
    assert!(std::path::Path::new(&root.address_text()).exists());
    assert_eq!(hub_json::read(&root.hub_json()).unwrap(), before);
    drop(server);
    first.stop().unwrap();
}

// ---------------------------------------------------------------- the hub's end, per OS

#[cfg(unix)]
struct Server(tokio::net::UnixListener);

#[cfg(unix)]
fn listen(a: &Address) -> Server {
    let Address::Socket(p) = a else {
        panic!("Unix hubs listen on a socket: {a:?}");
    };
    Server(tokio::net::UnixListener::bind(p).unwrap())
}

#[cfg(unix)]
impl Server {
    async fn accept(&self) -> tokio::net::UnixStream {
        self.0.accept().await.unwrap().0
    }
}

#[cfg(windows)]
struct Server(tokio::net::windows::named_pipe::NamedPipeServer);

#[cfg(windows)]
fn listen(a: &Address) -> Server {
    let Address::Pipe(name) = a else {
        panic!("Windows hubs listen on a pipe: {a:?}");
    };
    Server(
        tokio::net::windows::named_pipe::ServerOptions::new()
            .first_pipe_instance(true)
            .create(name)
            .unwrap(),
    )
}

#[cfg(windows)]
impl Server {
    async fn accept(self) -> tokio::net::windows::named_pipe::NamedPipeServer {
        self.0.connect().await.unwrap();
        self.0
    }
}
