//! The wire layer over a real Unix socket or named pipe: handshake and its byes, chunks, lanes,
//! per-client byte caps, `hub.metrics`. (Timing measurements are in `acceptance.rs`.)

mod support;

use faustian_hub_wire::ServeOpts;
use faustian_link::{ConnectOpts, Link, LinkError};
use faustian_proto::frame::Frame;
use faustian_proto::{ErrorCode, Framing, Msg, Role};
use serde_json::{Value, json};
use std::time::Duration;
use support::*;

const MIB: usize = 1024 * 1024;

fn opts() -> ServeOpts {
    ServeOpts::new(hub_info())
}

async fn link(hub: &TestHub, name: &str, framing: Framing) -> Link {
    let mut c = ConnectOpts::new(hub.target(), name);
    c.framing = framing;
    c.cookie = None;
    c.timeout = Duration::from_secs(10);
    Link::connect(c).await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn faustian_link_clients_talk_to_it_in_both_framings() {
    let dir = scratch();
    let root = root_in(dir.path());
    let hub = TestHub::start(&root, opts()).await;
    for framing in [Framing::Ndjson, Framing::Framed] {
        let l = link(&hub, "faustian-cli", framing).await;
        let w = l.hub();
        assert_eq!(w.protocol, 4);
        assert_eq!(w.schema.as_deref(), Some(faustian_proto::SCHEMA_HASH));
        let got = l.call_raw("echo", json!({"a": 1}), None).await.unwrap();
        assert_eq!(got, json!({"a": 1}));
        let err = l.call_raw("nope", Value::Null, None).await.unwrap_err();
        assert!(
            matches!(
                err,
                LinkError::Hub {
                    code: Some(ErrorCode::UnknownOp),
                    ..
                }
            ),
            "{err:?}"
        );
        l.close().await;
    }
    hub.stop();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_wrong_cookie_or_a_call_before_auth_gets_bye_unauthenticated() {
    let dir = scratch();
    let root = root_in(dir.path());
    let cookie = vec![7u8; 32];
    let mut o = opts();
    o.cookie = Some(cookie.clone());
    let hub = TestHub::start(&root, o).await;

    // The right cookie works.
    let mut ok = Raw::open(&hub.target(), Framing::Ndjson).await;
    let w = ok
        .hello(Role::Cli, Some(4), "faustian-cli", Some(&cookie))
        .await;
    assert!(w.nonce.is_some());
    ok.call(1, "echo", json!({"x": true})).await;
    assert_eq!(
        result_of(&ok.next().await.unwrap()).unwrap().1,
        &json!({"x": true})
    );

    for framing in [Framing::Ndjson, Framing::Framed] {
        // A wrong cookie.
        let mut bad = Raw::open(&hub.target(), framing).await;
        bad.hello(Role::Cli, Some(4), "faustian-cli", Some(&[8u8; 32]))
            .await;
        let rest = bad.drain().await;
        assert!(
            matches!(rest.as_slice(), [Msg::Bye(b)] if b.code == ErrorCode::Unauthenticated),
            "{rest:?}"
        );
        // A call instead of auth: nothing runs, the same bye.
        let mut early = Raw::open(&hub.target(), framing).await;
        early.hello(Role::Cli, Some(4), "faustian-cli", None).await;
        early.call(5, "echo", json!({})).await;
        let rest = early.drain().await;
        assert!(
            matches!(rest.as_slice(), [Msg::Bye(b)] if b.code == ErrorCode::Unauthenticated),
            "{rest:?}"
        );
    }
    // faustian-link says why.
    let mut c = ConnectOpts::new(hub.target(), "faustian-cli");
    let path = dir.path().join("wrong.cookie");
    std::fs::write(&path, [9u8; 32]).unwrap();
    c.cookie = Some(path);
    c.timeout = Duration::from_secs(10);
    let l = Link::connect(c).await.unwrap(); // the handshake ends with our auth
    let err = l.call_raw("echo", json!({}), None).await.unwrap_err();
    assert!(
        err.to_string().contains("unauthenticated")
            || matches!(
                err,
                LinkError::Unauthenticated(_) | LinkError::Disconnected(_)
            ),
        "{err:?}"
    );
    hub.stop();
}

/// hello → welcome → auth with the cookie's MAC and `ui` as given, then one call answered (so the
/// hub has taken the auth); whether the hub counts it the proven window, by its metrics, and the
/// key it was given (event `ui.key`, before the answer), if one was.
async fn proves(
    hub: &TestHub,
    role: Role,
    cookie: &[u8],
    ui: impl FnOnce(&str) -> Option<String>,
) -> (Raw, bool, Option<String>) {
    let c = Raw::open(&hub.target(), Framing::Ndjson).await;
    proves_on(&hub.server, c, role, cookie, ui).await
}

/// [`proves`] on a connection `c` that `server` serves.
async fn proves_on(
    server: &faustian_hub_wire::Server,
    mut c: Raw,
    role: Role,
    cookie: &[u8],
    ui: impl FnOnce(&str) -> Option<String>,
) -> (Raw, bool, Option<String>) {
    let name = "faustian-app";
    c.send(&Raw::hello_msg(role, Some(4), name)).await;
    let Some(Msg::Welcome(w)) = c.next().await else {
        panic!("no welcome")
    };
    let nonce = w.nonce.expect("the hub has a cookie");
    let mac = faustian_link::auth::mac(cookie, &nonce, name);
    let ui = ui(&nonce);
    c.send(&Msg::Auth(faustian_proto::Auth { mac, ui })).await;
    c.call(1, "echo", json!({})).await;
    let mut given = None;
    loop {
        match c.next().await.expect("not let in") {
            Msg::Event(e) if e.event == "ui.key" && given.is_none() => {
                given = Some(e.data["key"].as_str().expect("a key").to_string());
            }
            m => {
                assert!(result_of(&m).is_some(), "not let in: {m:?}");
                break;
            }
        }
    }
    let me = w.client;
    let metrics = server.metrics();
    let row = metrics["clients"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == me)
        .unwrap_or_else(|| panic!("{me} not in {metrics}"))
        .clone();
    let proven = row["provenUi"].as_bool().expect("provenUi");
    let conn = server
        .conns()
        .into_iter()
        .find(|c| c.label() == me)
        .unwrap();
    assert_eq!(
        conn.proven_ui(),
        proven,
        "the metrics say what the connection says"
    );
    (c, proven, given)
}

/// ehv13x: the handler hears that the proven window's place is free (`Handler::seat_freed`),
/// once, when the proven window's connection goes; not when a window let in unproven goes, nor
/// a cli. After it, the next window with the key is seated.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_handler_hears_once_when_the_proven_windows_place_is_free() {
    use faustian_link::auth::{UiKey, ui_mac};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Counting(Arc<AtomicUsize>);
    impl faustian_hub_wire::Handler for Counting {
        fn call(&self, conn: &faustian_hub_wire::Conn, call: faustian_proto::Call) {
            faustian_hub_wire::Handler::call(&TestOps, conn, call);
        }
        fn seat_freed(&self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    let dir = scratch();
    let root = root_in(dir.path());
    let cookie = vec![7u8; 32];
    let key = UiKey::new().unwrap();
    let mut o = opts();
    o.cookie = Some(cookie.clone());
    o.ui_key = Some(key.clone());
    let freed = Arc::new(AtomicUsize::new(0));
    let hub = TestHub::start_at(root.address(), o, Arc::new(Counting(freed.clone()))).await;
    let right = |nonce: &str| Some(ui_mac(&key, nonce, "faustian-app"));

    let (first, p, _) = proves(&hub, Role::Ui, &cookie, right).await;
    assert!(p, "the first window with the key is the proven one");
    let first_id = hub
        .server
        .conns()
        .into_iter()
        .find(|c| c.proven_ui())
        .unwrap()
        .id();
    let (second, p, _) = proves(&hub, Role::Ui, &cookie, right).await;
    assert!(!p, "a second one while it is open");
    let (cli, _, _) = proves(&hub, Role::Cli, &cookie, |_| None).await;
    let seen = hub.server.closed().len();
    drop(second);
    drop(cli);
    wait_some("the two others closed", Duration::from_secs(10), || {
        (hub.server.closed().len() >= seen + 2).then_some(())
    })
    .await;
    assert_eq!(freed.load(Ordering::SeqCst), 0, "the place is still taken");

    drop(first);
    wait_some("the place freed", Duration::from_secs(10), || {
        (freed.load(Ordering::SeqCst) > 0).then_some(())
    })
    .await;
    wait_some("the proven window closed", Duration::from_secs(10), || {
        hub.server
            .closed()
            .into_iter()
            .find(|c| c.id == format!("c{first_id}"))
    })
    .await;
    assert_eq!(freed.load(Ordering::SeqCst), 1, "once");
    let (_next, p, _) = proves(&hub, Role::Ui, &cookie, right).await;
    assert!(p, "the next window with the key is seated");
    hub.stop();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn only_one_window_with_the_hubs_key_is_the_proven_one() {
    use faustian_link::auth::{UiKey, ui_mac};
    let dir = scratch();
    let root = root_in(dir.path());
    let cookie = vec![7u8; 32];
    let key = UiKey::new().unwrap();
    let mut o = opts();
    o.cookie = Some(cookie.clone());
    o.ui_key = Some(key.clone());
    let hub = TestHub::start(&root, o).await;
    let right = |k: &UiKey| {
        let k = k.clone();
        move |nonce: &str| Some(ui_mac(&k, nonce, "faustian-app"))
    };

    // No proof, a wrong key, a proof for another nonce, or the right proof from a role other
    // than ui: let in as before, none of them proven.
    let (_none, p, _) = proves(&hub, Role::Ui, &cookie, |_| None).await;
    assert!(!p, "a ui with no proof is not the proven window");
    let (_wrong, p, _) = proves(&hub, Role::Ui, &cookie, right(&UiKey::new().unwrap())).await;
    assert!(!p, "a proof made with another key");
    let (_stale, p, _) = proves(&hub, Role::Ui, &cookie, |_| {
        Some(ui_mac(&key, &"ab".repeat(32), "faustian-app"))
    })
    .await;
    assert!(!p, "a proof for another welcome's nonce");
    let (_cli, p, _) = proves(&hub, Role::Cli, &cookie, right(&key)).await;
    assert!(!p, "a cli with the key's proof");
    // A right proof, but a wrong cookie: closed as any wrong cookie is.
    let mut bad = Raw::open(&hub.target(), Framing::Ndjson).await;
    bad.send(&Raw::hello_msg(Role::Ui, Some(4), "faustian-app"))
        .await;
    let Some(Msg::Welcome(w)) = bad.next().await else {
        panic!("no welcome")
    };
    let nonce = w.nonce.unwrap();
    bad.send(&Msg::Auth(faustian_proto::Auth {
        mac: faustian_link::auth::mac(&[8u8; 32], &nonce, "faustian-app"),
        ui: Some(ui_mac(&key, &nonce, "faustian-app")),
    }))
    .await;
    let rest = bad.drain().await;
    assert!(
        matches!(rest.as_slice(), [Msg::Bye(b)] if b.code == ErrorCode::Unauthenticated),
        "{rest:?}"
    );

    // The right proof, sent by faustian-link itself (role ui, the key in its options): the
    // proven window. A second one while it is open is let in, unproven: it does not take the
    // first one's place.
    let path = dir.path().join("cookie");
    std::fs::write(&path, &cookie).unwrap();
    let mut c = ConnectOpts::new(hub.target(), "faustian-app");
    c.cookie = Some(path);
    c.timeout = Duration::from_secs(10);
    c.role = Role::Ui;
    c.ui_key = Some(key.clone());
    let first = Link::connect(c.clone()).await.unwrap();
    first.call_raw("echo", json!({}), None).await.unwrap();
    let me = first.hub().client.clone();
    let conn = hub
        .server
        .conns()
        .into_iter()
        .find(|x| x.label() == me)
        .unwrap();
    assert!(
        conn.proven_ui(),
        "the window with the hub's key is the proven one"
    );
    let (_second, p, _) = proves(&hub, Role::Ui, &cookie, right(&key)).await;
    assert!(!p, "a second window with the key while the first is open");
    // The first goes: the next one with the key is the proven window again. Waited for by its
    // id, not its name: the wrong-cookie one above is closed under the same name already.
    first.close().await;
    let gone = wait_some(
        "the first window to be closed",
        Duration::from_secs(10),
        || hub.server.closed().into_iter().find(|c| c.id == me),
    )
    .await;
    assert_eq!(gone.role, "ui");
    let (_next, p, _) = proves(&hub, Role::Ui, &cookie, right(&key)).await;
    assert!(p, "the place was not freed when the proven window went");
    // A cli link with the key sends no proof.
    c.role = Role::Cli;
    let l = Link::connect(c).await.unwrap();
    l.call_raw("echo", json!({}), None).await.unwrap();
    let me = l.hub().client.clone();
    let conn = hub
        .server
        .conns()
        .into_iter()
        .find(|x| x.label() == me)
        .unwrap();
    assert!(!conn.proven_ui(), "a cli link is not the proven window");
    hub.stop();

    // A hub given no key proves no window.
    let dir = scratch();
    let root = root_in(dir.path());
    let mut o = opts();
    o.cookie = Some(cookie.clone());
    let hub = TestHub::start(&root, o).await;
    let (_k, p, _) = proves(&hub, Role::Ui, &cookie, right(&key)).await;
    assert!(!p, "a hub with no key took a proof");
    hub.stop();
}

/// A verifier for these tests that takes this process (every client here) as the app, or no one.
struct Switch(std::sync::atomic::AtomicBool);

impl faustian_hub_wire::verify::Verifier for Switch {
    fn genuine(&self, pid: u32) -> faustian_hub_wire::verify::Verdict {
        if self.0.load(std::sync::atomic::Ordering::SeqCst) && pid == std::process::id() {
            Ok(())
        } else {
            Err("not the app".into())
        }
    }
    fn signed(&self) -> bool {
        false
    }
}

/// With no proven window open, a ui whose process the verifier takes as the app is given a fresh
/// key on its own connection and is the proven window; the key is the hub's from then on. Given
/// to no one else: not a second verified ui while one is proven, not an unverified ui, never a
/// cli; and it is in no other connection's message and not in `hub.metrics`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_window_the_verifier_takes_is_given_a_key_on_its_own_connection_and_no_one_else_is() {
    use faustian_link::auth::{UiKey, ui_mac};
    use std::sync::atomic::{AtomicBool, Ordering};
    let dir = scratch();
    let root = root_in(dir.path());
    let cookie = vec![7u8; 32];
    let piped = UiKey::new().unwrap();
    let switch = std::sync::Arc::new(Switch(AtomicBool::new(false)));
    let mut o = opts();
    o.cookie = Some(cookie.clone());
    o.ui_key = Some(piped.clone());
    o.verifier = Some(switch.clone());
    let hub = TestHub::start(&root, o).await;
    let with = |k: &UiKey| {
        let k = k.clone();
        move |nonce: &str| Some(ui_mac(&k, nonce, "faustian-app"))
    };

    // Not verified: no key, not proven.
    let (_unverified, p, given) = proves(&hub, Role::Ui, &cookie, |_| None).await;
    assert!(!p && given.is_none(), "an unverified ui: {p} {given:?}");
    // Verified, but a cli: never a key.
    switch.0.store(true, Ordering::SeqCst);
    let (mut cli, p, given) = proves(&hub, Role::Cli, &cookie, |_| None).await;
    assert!(!p && given.is_none(), "a cli: {p} {given:?}");
    // Verified ui, no proven window: given a key, proven.
    let (first, p, given) = proves(&hub, Role::Ui, &cookie, |_| None).await;
    let fresh = given.expect("the verified window was given no key");
    assert!(p, "given a key but not proven");
    assert_eq!(fresh.len(), 64);
    assert_ne!(
        fresh,
        piped.to_line().trim_end(),
        "the same key as the piped one"
    );
    let fresh = UiKey::from_line(&fresh).expect("a key");
    // A second verified ui while it is open: no key, not proven, even with the new key's proof.
    let (_second, p, given) = proves(&hub, Role::Ui, &cookie, |_| None).await;
    assert!(!p && given.is_none(), "a second verified ui: {p} {given:?}");
    let (_third, p, given) = proves(&hub, Role::Ui, &cookie, with(&fresh)).await;
    assert!(
        !p && given.is_none(),
        "a second ui with the key: {p} {given:?}"
    );
    // The key is nowhere else: not in hub.metrics, not in what the cli got.
    let hex = fresh.to_line().trim_end().to_string();
    assert!(
        !hub.server.metrics().to_string().contains(&hex),
        "the key in hub.metrics"
    );
    cli.call(2, "hub.metrics", json!({})).await;
    let answer = cli.next().await.unwrap();
    assert!(
        !format!("{answer:?}").contains(&hex),
        "the key in another connection's answer"
    );
    // The first goes; with the verifier off, the new key proves the next window and the piped
    // one no longer does.
    let first_id = hub
        .server
        .conns()
        .into_iter()
        .find(|c| c.proven_ui())
        .expect("the first is the proven window")
        .label();
    drop(first);
    // Waited for by its id: the others under the same name are still open, but need not be.
    wait_some(
        "the first window to be closed",
        Duration::from_secs(10),
        || hub.server.closed().into_iter().find(|c| c.id == first_id),
    )
    .await;
    switch.0.store(false, Ordering::SeqCst);
    let (old, p, _) = proves(&hub, Role::Ui, &cookie, with(&piped)).await;
    assert!(!p, "the piped key still proves after a new one was given");
    drop(old);
    let (_next, p, given) = proves(&hub, Role::Ui, &cookie, with(&fresh)).await;
    assert!(
        p && given.is_none(),
        "the given key does not prove: {p} {given:?}"
    );
    hub.stop();

    // faustian-link takes the key it is given: its key (and every clone's) is the new one.
    let dir = scratch();
    let root = root_in(dir.path());
    let mut o = opts();
    o.cookie = Some(cookie.clone());
    o.verifier = Some(std::sync::Arc::new(Switch(AtomicBool::new(true))));
    let hub = TestHub::start(&root, o).await;
    let path = dir.path().join("cookie");
    std::fs::write(&path, &cookie).unwrap();
    let mut c = ConnectOpts::new(hub.target(), "faustian-app");
    c.cookie = Some(path);
    c.timeout = Duration::from_secs(10);
    c.role = Role::Ui;
    let mine = UiKey::new().unwrap();
    let before = mine.bytes();
    let shared = mine.clone();
    c.ui_key = Some(mine);
    let l = Link::connect(c).await.unwrap();
    l.call_raw("echo", json!({}), None).await.unwrap();
    assert_ne!(
        shared.bytes(),
        before,
        "faustian-link did not take the key it was given"
    );
    l.close().await;
    hub.closed("faustian-app", Duration::from_secs(10)).await;
    let (_again, p, given) = proves(&hub, Role::Ui, &cookie, with(&shared)).await;
    assert!(p, "the key faustian-link took does not prove");
    assert!(given.is_none(), "a right proof is not given another key");
    hub.stop();
}

/// Fails closed: a connection whose process the system did not name (no `peer_pid`) is given no
/// key and is not the proven window, even by a verifier that takes every process as the app. The
/// same hub, the same verifier, a connection whose process is known: given a key.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_window_whose_process_is_not_known_is_given_no_key_by_a_verifier_that_takes_all() {
    use faustian_hub_wire::Server;
    use std::sync::atomic::AtomicBool;
    let cookie = vec![7u8; 32];
    let mut o = opts();
    o.cookie = Some(cookie.clone());
    o.verifier = Some(std::sync::Arc::new(Switch(AtomicBool::new(true))));
    let server = Server::new(o, std::sync::Arc::new(TestOps));
    let served = |pid: Option<u32>| {
        let (ours, theirs) = tokio::io::duplex(64 * 1024);
        let s = server.clone();
        tokio::spawn(async move { s.serve_io_from(Box::new(theirs), pid).await });
        Box::new(ours) as faustian_link::transport::BoxIo
    };

    let unknown = Raw::from_io(served(None), Framing::Ndjson).await;
    let (_unknown, p, given) = proves_on(&server, unknown, Role::Ui, &cookie, |_| None).await;
    assert!(
        !p && given.is_none(),
        "a ui whose process is not known: {p} {given:?}"
    );
    let known = Raw::from_io(served(Some(std::process::id())), Framing::Ndjson).await;
    let (_known, p, given) = proves_on(&server, known, Role::Ui, &cookie, |_| None).await;
    assert!(
        p && given.is_some(),
        "the same verifier, the process known: {p} {given:?}"
    );
}

/// A hub whose verifier verifies nothing (this build's, `verify::Real`) gives no key to any
/// process, and the piped key proves the window as before.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn with_this_builds_verifier_no_key_is_given_and_the_piped_one_still_proves() {
    use faustian_link::auth::{UiKey, ui_mac};
    let dir = scratch();
    let root = root_in(dir.path());
    let cookie = vec![7u8; 32];
    let piped = UiKey::new().unwrap();
    let mut o = opts();
    o.cookie = Some(cookie.clone());
    o.ui_key = Some(piped.clone());
    o.verifier = Some(std::sync::Arc::new(faustian_hub_wire::verify::Real));
    let hub = TestHub::start(&root, o).await;
    let (_none, p, given) = proves(&hub, Role::Ui, &cookie, |_| None).await;
    assert!(!p && given.is_none(), "{p} {given:?}");
    let (_proven, p, given) = proves(&hub, Role::Ui, &cookie, |nonce| {
        Some(ui_mac(&piped, nonce, "faustian-app"))
    })
    .await;
    assert!(p && given.is_none(), "{p} {given:?}");
    hub.stop();
}

/// The hub knows each client's process from the system, not from what the client says: here the
/// test itself, over the real socket or pipe. On macOS also by its audit token, whose sixth word
/// is that process's pid.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_connection_knows_its_clients_process_from_the_system() {
    let dir = scratch();
    let root = root_in(dir.path());
    let hub = TestHub::start(&root, opts()).await;
    let l = link(&hub, "faustian-cli", Framing::Ndjson).await;
    l.call_raw("echo", json!({}), None).await.unwrap();
    let me = l.hub().client.clone();
    let conn = hub
        .server
        .conns()
        .into_iter()
        .find(|c| c.label() == me)
        .unwrap();
    assert_eq!(conn.peer_pid(), Some(std::process::id()));
    let token = conn.peer().and_then(|p| p.audit_token);
    #[cfg(target_os = "macos")]
    {
        let t = token.expect("macOS names the client by its audit token");
        let pid = u32::from_ne_bytes(t[20..24].try_into().unwrap());
        assert_eq!(pid, std::process::id());
    }
    #[cfg(not(target_os = "macos"))]
    assert_eq!(token, None);
    l.close().await;
    hub.stop();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_window_or_an_old_protocol_gets_bye_protocol() {
    let dir = scratch();
    let root = root_in(dir.path());
    let hub = TestHub::start(&root, opts()).await;
    // A v2 window (no protocol, or v2's 3) is told that Faustian 3 owns this data; an old
    // protocol, in any role, gets PROTOCOL.
    for (role, protocol, code) in [
        (Role::Window, None, ErrorCode::V3Owns),
        (Role::Window, Some(3), ErrorCode::V3Owns),
        (Role::Cli, Some(2), ErrorCode::Protocol),
        (Role::Window, Some(2), ErrorCode::Protocol),
    ] {
        let mut c = Raw::open(&hub.target(), Framing::Ndjson).await;
        c.send(&Raw::hello_msg(role, protocol, "x")).await;
        let got = c.drain().await;
        assert!(
            matches!(got.as_slice(), [Msg::Bye(b)] if b.code == code),
            "{role:?} {protocol:?}: {got:?}"
        );
        if code == ErrorCode::V3Owns {
            let [Msg::Bye(b)] = got.as_slice() else {
                unreachable!()
            };
            assert_eq!(
                b.error.as_deref(),
                Some(
                    "This data is now managed by Faustian 3: close this window and open Faustian 3 instead."
                )
            );
        }
    }
    // A v2 Link client (no protocol: 3) is served, at protocol 3.
    let mut v2 = Raw::open(&hub.target(), Framing::Ndjson).await;
    let w = v2.hello(Role::Client, None, "v2", None).await;
    assert_eq!(w.protocol, 3);
    hub.stop();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn too_much_before_hello_or_a_line_over_16_mib_gets_bye_too_large() {
    let dir = scratch();
    let root = root_in(dir.path());
    let hub = TestHub::start(&root, opts()).await;

    // Before the handshake: at most 64 KiB is held.
    let mut c = Raw::open(&hub.target(), Framing::Ndjson).await;
    let _ = c
        .write_raw(format!("{{\"t\":\"hello\",\"pad\":\"{}", "a".repeat(100_000)).as_bytes())
        .await;
    let got = c.drain().await;
    assert!(
        matches!(got.as_slice(), [Msg::Bye(b)] if b.code == ErrorCode::TooLarge),
        "{got:?}"
    );

    // After it: 16 MiB, then bye TOO_LARGE, having read no more than the limit and a read.
    let mut c = Raw::open(&hub.target(), Framing::Ndjson).await;
    c.hello(Role::Cli, Some(4), "big-line", None).await;
    let line = vec![b'a'; 17 * MIB];
    let writer = tokio::spawn(async move {
        let _ = c
            .write_raw(b"{\"t\":\"call\",\"id\":1,\"op\":\"echo\",\"args\":{\"pad\":\"")
            .await;
        let _ = c.write_raw(&line).await;
        c
    });
    let mut r = writer.await.unwrap();
    let got = r.drain().await;
    assert!(
        matches!(got.as_slice(), [Msg::Bye(b)] if b.code == ErrorCode::TooLarge),
        "{got:?}"
    );
    let c = hub.closed("big-line", Duration::from_secs(5)).await;
    assert_eq!(c.code.as_deref(), Some("TOO_LARGE"));
    assert!(
        c.bytes_in <= (16 * MIB + 2 * 64 * 1024) as u64,
        "read {} bytes before refusing",
        c.bytes_in
    );
    hub.stop();
}

/// A result over 256 KiB arrives as chunks and joins back, in both framings; a v2 client gets it
/// whole.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn large_results_go_as_chunks_and_join_back() {
    let dir = scratch();
    let root = root_in(dir.path());
    let hub = TestHub::start(&root, opts()).await;
    for (framing, protocol, chunked) in [
        (Framing::Framed, Some(4), true),
        (Framing::Ndjson, Some(4), true),
        (Framing::Ndjson, None, false),
    ] {
        let mut c = Raw::open(&hub.target(), framing).await;
        c.hello(Role::Cli, protocol, "chunks", None).await;
        c.call(3, "body", json!({"bytes": 5 * 1000 * 1000})).await;
        let m = c.next().await.unwrap();
        let (id, data) = result_of(&m).unwrap();
        assert_eq!(id, 3);
        assert_eq!(data.as_str().unwrap().len(), 5_000_000);
        assert_eq!(
            c.chunks > 0,
            chunked,
            "{framing:?} {protocol:?}: {} chunks",
            c.chunks
        );
        if chunked {
            assert_eq!(c.chunks, (5_000_000u64 + 40).div_ceil(256 * 1024));
        }
    }
    hub.stop();
}

/// One result larger than the client's byte cap (cli: 8 MiB) is refused alone: the call is
/// answered `TOO_LARGE`, the connection stays up and answers the next call.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_result_over_the_cap_is_answered_too_large_and_the_connection_stays() {
    let dir = scratch();
    let root = root_in(dir.path());
    let hub = TestHub::start(&root, opts()).await;
    for framing in [Framing::Framed, Framing::Ndjson] {
        let mut c = Raw::open(&hub.target(), framing).await;
        c.hello(Role::Cli, Some(4), "over-cap", None).await;
        c.call(1, "body", json!({"bytes": 9 * MIB})).await;
        let Some(Msg::Result(r)) = c.next().await else {
            panic!("no result")
        };
        assert_eq!(
            (r.id, r.ok, r.code),
            (1, false, Some(ErrorCode::TooLarge)),
            "{r:?}"
        );
        assert_eq!(c.chunks, 0, "nothing of the body was sent");
        c.call(2, "echo", json!({"x": 1})).await;
        let m = c.next().await.unwrap();
        assert_eq!(result_of(&m).unwrap().0, 2, "{m:?}");
    }
    hub.stop();
}

/// The lanes, without a clock: a client that reads nothing gets a 5 MB body queued; an `ask` sent
/// after it must come out before nearly all of the body (it waits for the piece being written and
/// what the OS already holds, never for the rest).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_ask_overtakes_a_queued_5_mb_body() {
    let dir = scratch();
    let root = root_in(dir.path());
    let hub = TestHub::start(&root, opts()).await;
    for framing in [Framing::Framed, Framing::Ndjson] {
        let mut c = Raw::open(&hub.target(), framing).await;
        let name = format!("lanes-{framing:?}");
        c.hello(Role::Ui, Some(4), &name, None).await;
        c.call(1, "body", json!({"bytes": 5 * MIB})).await;
        let conn = hub.conn(&name).await;
        // Wait until the body is queued behind what the OS takes.
        wait_for("4 MiB of the body queued", Duration::from_secs(5), || {
            conn.queued() > 4 * MIB
        })
        .await;
        conn.send(&event("ask", json!({"card": 1}))).unwrap();
        let mut body_before = None;
        let mut ask_at = None;
        while body_before.is_none() {
            let m = c.next().await.unwrap();
            match &m {
                Msg::Event(e) if e.event == "ask" => ask_at = Some(c.bytes),
                Msg::Result(_) => body_before = Some(c.bytes),
                _ => {}
            }
        }
        let ask_at = ask_at.expect("the ask came before the body was complete");
        assert!(
            ask_at < (MIB as u64),
            "{framing:?}: {ask_at} body bytes came before the ask"
        );
    }
    hub.stop();
}

/// Rule 1: a client that reads nothing never makes the hub hold more than twice its cap, and is
/// closed (`TOO_SLOW`) once over its cap for the grace. A client that reads the same flood is not.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn per_client_byte_caps_are_enforced() {
    let dir = scratch();
    let root = root_in(dir.path());
    let mut o = opts();
    o.grace = Duration::from_millis(400);
    o.tick = Duration::from_millis(20);
    let hub = TestHub::start(&root, o).await;

    // The stalled client: the hard limit (16 MiB for cli) stops the flood at once.
    let mut stalled = Raw::open(&hub.target(), Framing::Framed).await;
    stalled.hello(Role::Cli, Some(4), "stalled", None).await;
    stalled
        .call(1, "flood", json!({"n": 40, "size": MIB}))
        .await;
    let conn = hub.conn("stalled").await;
    let closed = hub.closed("stalled", Duration::from_secs(5)).await;
    assert_eq!(closed.code.as_deref(), Some("TOO_SLOW"));
    assert!(
        closed.peak_queue_bytes <= 16 * MIB,
        "held {} bytes, the hard limit is 16 MiB",
        closed.peak_queue_bytes
    );
    assert!(conn.is_closed());
    assert_eq!(conn.queued(), 0, "the queue is let go");

    // Over the cap but under the hard limit, for longer than the grace: closed too.
    let mut slow = Raw::open(&hub.target(), Framing::Framed).await;
    slow.hello(Role::Cli, Some(4), "slow", None).await;
    slow.call(1, "flood", json!({"n": 10, "size": MIB})).await; // ~10 MiB: over 8, under 16
    let closed = hub.closed("slow", Duration::from_secs(5)).await;
    assert_eq!(closed.code.as_deref(), Some("TOO_SLOW"));
    assert!(
        closed.connected_ms >= 400,
        "not before the grace: {} ms",
        closed.connected_ms
    );

    hub.stop();

    // A client that reads gets the same 10 MiB and stays: over its cap for a moment, never for
    // the grace (5 s here, so a debug build on a busy runner reads it in time).
    let dir2 = scratch();
    let root2 = root_in(dir2.path());
    let mut o = opts();
    o.grace = Duration::from_secs(5);
    o.tick = Duration::from_millis(20);
    let hub = TestHub::start(&root2, o).await;
    let mut fast = Raw::open(&hub.target(), Framing::Framed).await;
    fast.hello(Role::Cli, Some(4), "fast", None).await;
    fast.call(1, "flood", json!({"n": 10, "size": MIB})).await;
    // The small result is control and overtakes the queued events; read until both are in.
    let (mut events, mut result) = (0, None);
    while events < 10 || result.is_none() {
        match fast.next().await.unwrap() {
            Msg::Event(_) => events += 1,
            m => result = Some(result_of(&m).unwrap().1["sent"].clone()),
        }
    }
    assert_eq!(result, Some(json!(10)));
    assert_eq!(events, 10);
    let conn = hub.conn("fast").await;
    wait_for(
        "the fast client's queue to empty",
        Duration::from_secs(5),
        || conn.queued() == 0,
    )
    .await;
    assert!(!conn.is_closed());
    fast.call(2, "echo", json!({})).await;
    let m = fast.next().await.expect("still served");
    assert_eq!(result_of(&m).unwrap().0, 2, "{m:?}");
    hub.stop();
}

/// HUB-39: `hub.metrics` lists each client's queue bytes (per lane, against its cap).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn hub_metrics_lists_per_client_queue_bytes() {
    let dir = scratch();
    let root = root_in(dir.path());
    let hub = TestHub::start(&root, opts()).await;

    let mut stalled = Raw::open(&hub.target(), Framing::Framed).await;
    stalled.hello(Role::Ui, Some(4), "stalled-ui", None).await;
    stalled.call(1, "flood", json!({"n": 6, "size": MIB})).await;
    let conn = hub.conn("stalled-ui").await;
    // Wait until its queue stands still (the OS has taken what it will take): the same size
    // in 5 looks 20 ms apart.
    let mut look = tokio::time::interval(Duration::from_millis(20));
    let (mut last, mut steady) = (0, 0);
    for _ in 0..1000 {
        let q = conn.queued();
        steady = if q == last && q > 4 * MIB {
            steady + 1
        } else {
            0
        };
        last = q;
        if steady == 5 {
            break;
        }
        look.tick().await;
    }
    assert_eq!(steady, 5, "the stalled client's queue never stood still");
    let idle = link(&hub, "idle-cli", Framing::Ndjson).await;
    let asker = link(&hub, "asker", Framing::Framed).await;
    let m = asker
        .call_raw("hub.metrics", Value::Null, None)
        .await
        .unwrap();
    // The answer reads as the schema's `hub.metrics` data type.
    let typed: faustian_proto::generated::ops::HubMetricsData = serde_json::from_value(m.clone())
        .expect("hub.metrics data matches schema/hub/ops/hub.json");
    assert_eq!(typed.clients.len(), m["clients"].as_array().unwrap().len());
    let clients = m["clients"].as_array().unwrap();
    let by = |name: &str| clients.iter().find(|c| c["name"] == name).unwrap().clone();

    let s = by("stalled-ui");
    let q = s["queueBytes"].as_u64().unwrap();
    assert!(q > 4 * MIB as u64, "{s}");
    assert_eq!(q, conn.queued() as u64, "what the hub holds");
    assert_eq!(
        q,
        s["lanes"]["control"].as_u64().unwrap()
            + s["lanes"]["chat"].as_u64().unwrap()
            + s["lanes"]["bodies"].as_u64().unwrap()
            + s["lanes"]["bulk"].as_u64().unwrap()
            + s["inFlightBytes"].as_u64().unwrap()
    );
    assert!(s["lanes"]["chat"].as_u64().unwrap() > 0);
    assert_eq!(s["role"], "ui");
    assert_eq!(s["capBytes"], 32 * MIB);
    assert_eq!(s["framing"], "framed");

    let i = by("idle-cli");
    assert_eq!(i["queueBytes"], 0);
    assert_eq!(i["capBytes"], 8 * MIB);
    assert_eq!(i["framing"], "ndjson");
    assert_eq!(m["totals"]["clients"], 3);
    // The total is every client's queue: the asker's may still count a few hundred bytes in
    // flight (a piece it has read, whose write the hub's writer has not marked done yet; seen on
    // Windows).
    let all: u64 = clients
        .iter()
        .map(|c| c["queueBytes"].as_u64().unwrap())
        .sum();
    assert_eq!(m["totals"]["queueBytes"].as_u64().unwrap(), all, "{m}");
    assert!(all - q < 64 * 1024, "{m}");
    idle.close().await;
    asker.close().await;
    hub.stop();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pings_get_pongs_and_odd_lines_are_counted() {
    let dir = scratch();
    let root = root_in(dir.path());
    let hub = TestHub::start(&root, opts()).await;
    let mut c = Raw::open(&hub.target(), Framing::Framed).await;
    c.hello(Role::Cli, Some(4), "pinger", None).await;
    c.send_frame(&Frame::Ping(4242)).await;
    c.call(1, "echo", json!({})).await;
    c.next().await.unwrap();
    assert_eq!(c.pongs, vec![4242]);

    let mut n = Raw::open(&hub.target(), Framing::Ndjson).await;
    n.hello(Role::Client, None, "odd", None).await;
    n.write_raw(b"not json\n{\"t\":\"call\",\"id\":2,\"op\":\"echo\"}\n")
        .await
        .unwrap();
    n.next().await.unwrap();
    let m = hub.server.metrics();
    let odd = m["clients"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "odd")
        .unwrap()
        .clone();
    assert_eq!(odd["droppedIn"], 1, "{odd}");
    hub.stop();
}

#[cfg(unix)]
#[tokio::test]
async fn the_socket_is_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch();
    let root = root_in(dir.path());
    let hub = TestHub::start(&root, opts()).await;
    let faustian_link::discover::Address::Socket(p) = &hub.address else {
        panic!()
    };
    assert_eq!(
        std::fs::metadata(p).unwrap().permissions().mode() & 0o777,
        0o600
    );
    hub.stop();
}

/// The listener's half of the squatting defence: an existing pipe of the name is never joined,
/// and every instance is owner-only.
#[cfg(windows)]
#[tokio::test]
async fn the_pipe_is_first_instance_and_owner_only() {
    use faustian_hub_wire::Listener;
    use tokio::net::windows::named_pipe::{ClientOptions, ServerOptions};
    let dir = scratch();
    let root = root_in(dir.path());
    let addr = root.address();
    let faustian_link::discover::Address::Pipe(name) = &addr else {
        panic!()
    };
    // Someone made the name first (here: this user, with default rights).
    let squatter = ServerOptions::new()
        .first_pipe_instance(true)
        .create(name)
        .unwrap();
    let err = Listener::bind(&addr).err().expect("refused");
    assert_eq!(err.kind(), std::io::ErrorKind::AddrInUse, "{err}");
    assert!(err.to_string().contains("exists already"), "{err}");
    drop(squatter);

    let hub = TestHub::start(&root, opts()).await;
    // A second listener on the same name while the hub runs: refused too.
    assert!(Listener::bind(&addr).is_err());
    let client = ClientOptions::new().open(name).unwrap();
    let sddl = faustian_hub_wire::listen::pipe_dacl(&client).unwrap();
    let sid = faustian_hub_wire::listen::user_sid().unwrap();
    assert!(sddl.starts_with("D:P"), "protected: {sddl}");
    assert_eq!(sddl.matches("(A;").count(), 1, "one allow ACE: {sddl}");
    // The ACE's account, last of its six fields; SDDL writes an alias (`LA` when the user is the
    // built-in administrator, as on CI runners), so it is compared as the SID it stands for.
    let ace = &sddl[sddl.find("(A;").unwrap() + 1..];
    let ace = &ace[..ace.find(')').expect("the ACE ends")];
    let who = ace.rsplit(';').next().unwrap();
    let who_sid = faustian_hub_wire::listen::full_sid(who).unwrap();
    assert_eq!(
        who_sid, sid,
        "for our user only, not {who} ({who_sid}): {sddl}"
    );
    drop(client);
    hub.stop();
}

/// A stream's first answer (a page over 64 KiB) comes before the events sent after it, when the
/// op answers in the events' lane (`Conn::reply_in`): it is never overtaken by its own deltas.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_large_page_answered_in_the_chat_lane_precedes_its_deltas() {
    let dir = scratch();
    let root = root_in(dir.path());
    let hub = TestHub::start(&root, opts()).await;
    for framing in [Framing::Framed, Framing::Ndjson] {
        let mut c = Raw::open(&hub.target(), framing).await;
        c.hello(Role::Cli, Some(4), "pages", None).await;
        c.call(7, "subscribe", json!({"bytes": 200_000})).await;
        let mut order = Vec::new();
        while order.len() < 4 {
            match c.next().await.unwrap() {
                Msg::Result(r) => order.push(format!("result {}", r.id)),
                Msg::Event(e) => order.push(format!("delta {}", e.seq.unwrap())),
                _ => {}
            }
        }
        assert_eq!(
            order,
            ["result 7", "delta 1", "delta 2", "delta 3"],
            "{framing:?}"
        );
    }
    hub.stop();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_aborted_connection_ends_with_no_bye() {
    let dir = scratch();
    let root = root_in(dir.path());
    let hub = TestHub::start(&root, opts()).await;
    let mut raw = Raw::open(&hub.target(), Framing::Ndjson).await;
    raw.hello(Role::Cli, Some(4), "faustian-cli", None).await;
    let conn = hub.conn("faustian-cli").await;
    conn.abort();
    let rest = raw.drain().await;
    assert!(
        !rest.iter().any(|m| matches!(m, Msg::Bye(_))),
        "no bye: {rest:?}"
    );
    assert!(conn.is_closed());
    hub.stop();
}

/// The handler hears of a connection once it is let in (`opened`), before its first call; one
/// whose answer to the cookie is wrong is never opened.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_connection_is_opened_to_the_handler_once_it_is_let_in() {
    use faustian_hub_wire::{Conn, Handler};
    use std::sync::{Arc, Mutex};
    struct Seen(Mutex<Vec<String>>);
    impl Handler for Seen {
        fn call(&self, conn: &Conn, call: faustian_proto::Call) {
            let line = format!("call {} {}", conn.name(), call.op);
            self.0.lock().unwrap().push(line);
            conn.reply(call.id, Ok(json!({})));
        }
        fn opened(&self, conn: &Conn) {
            let line = format!("opened {}", conn.name());
            self.0.lock().unwrap().push(line);
        }
    }
    let dir = scratch();
    let root = root_in(dir.path());
    let cookie = vec![7u8; 32];
    let mut o = opts();
    o.cookie = Some(cookie.clone());
    let seen = Arc::new(Seen(Mutex::new(Vec::new())));
    let hub = TestHub::start_at(root.address(), o, seen.clone()).await;

    let mut bad = Raw::open(&hub.target(), Framing::Ndjson).await;
    bad.hello(Role::Cli, Some(4), "wrong", Some(&[8u8; 32]))
        .await;
    bad.drain().await;
    let mut ok = Raw::open(&hub.target(), Framing::Ndjson).await;
    ok.hello(Role::Cli, Some(4), "right", Some(&cookie)).await;
    ok.call(1, "echo", json!({})).await;
    ok.next().await.unwrap();
    assert_eq!(*seen.0.lock().unwrap(), ["opened right", "call right echo"]);
    hub.stop();
}

/// Where a connection's process is (o29j8t) is the handler's to say, once, in `opened`:
/// `hub.metrics` shows it (`origin`, `agentOf`); a second word changes nothing, and a
/// connection it says nothing of shows none.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_connections_origin_is_said_once_in_opened_and_shown_in_the_metrics() {
    use faustian_hub_wire::{Conn, Handler, Origin};
    use std::sync::Arc;
    struct Says;
    impl Handler for Says {
        fn call(&self, conn: &Conn, call: faustian_proto::Call) {
            conn.reply(call.id, Ok(json!({})));
        }
        fn opened(&self, conn: &Conn) {
            match conn.name() {
                "in-c1" => {
                    conn.set_origin(Origin::Agent {
                        chat: Some("c1".into()),
                    });
                    conn.set_origin(Origin::User);
                }
                "mine" => conn.set_origin(Origin::User),
                _ => {}
            }
        }
    }
    let dir = scratch();
    let root = root_in(dir.path());
    let hub = TestHub::start_at(root.address(), opts(), Arc::new(Says)).await;
    let mut raws = Vec::new();
    for name in ["in-c1", "mine", "untold"] {
        let mut r = Raw::open(&hub.target(), Framing::Ndjson).await;
        r.hello(Role::Cli, Some(4), name, None).await;
        r.call(1, "echo", json!({})).await;
        r.next().await.unwrap();
        raws.push(r);
    }
    let c1 = hub.conn("in-c1").await;
    assert_eq!(
        c1.origin(),
        Some(&Origin::Agent {
            chat: Some("c1".into())
        })
    );
    let m: Value = link(&hub, "metrics", Framing::Ndjson)
        .await
        .call("hub.metrics", json!({}))
        .await
        .unwrap();
    let row = |name: &str| {
        m["clients"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == name)
            .cloned()
            .unwrap()
    };
    assert_eq!(
        (
            row("in-c1")["origin"].clone(),
            row("in-c1")["agentOf"].clone()
        ),
        (json!("agent"), json!("c1"))
    );
    assert_eq!(
        (
            row("mine")["origin"].clone(),
            row("mine")["agentOf"].clone()
        ),
        (json!("user"), Value::Null)
    );
    assert_eq!(row("untold")["origin"], Value::Null);
    drop(raws);
    hub.stop();
}

/// `Conn::sent` also ends when the client goes away with an answer still queued: a client that
/// hangs up does not hold the hub (whose `hub.stop` waits on `sent`) until its write gives up.
/// The connection is closed by then.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_answer_whose_client_hangs_up_is_sent_at_once() {
    use faustian_hub_wire::{Conn, Handler};
    use std::sync::{Arc, Mutex};
    use tokio::sync::mpsc;
    struct Big {
        replied: Mutex<Option<mpsc::UnboundedSender<()>>>,
        sent: mpsc::UnboundedSender<(usize, bool)>,
    }
    impl Handler for Big {
        fn call(&self, conn: &Conn, call: faustian_proto::Call) {
            conn.reply(call.id, Ok(json!({"text": "x".repeat(4 * MIB)})));
            let (conn, sent) = (conn.clone(), self.sent.clone());
            tokio::spawn(async move {
                conn.sent().await;
                let _ = sent.send((conn.queued(), conn.is_closed()));
            });
            if let Some(replied) = self.replied.lock().unwrap().take() {
                let _ = replied.send(());
            }
        }
    }
    let dir = scratch();
    let root = root_in(dir.path());
    let (replied_tx, mut replied) = mpsc::unbounded_channel();
    let (sent_tx, mut sent) = mpsc::unbounded_channel();
    let handler = Arc::new(Big {
        replied: Mutex::new(Some(replied_tx)),
        sent: sent_tx,
    });
    let hub = TestHub::start_at(root.address(), opts(), handler).await;
    let mut c = Raw::open(&hub.target(), Framing::Ndjson).await;
    c.hello(Role::Cli, Some(4), "faustian-cli", None).await;
    c.call(1, "big", json!({})).await;
    replied.recv().await.expect("answered");
    assert!(sent.try_recv().is_err(), "sent before the client read it");
    // It hangs up without reading.
    let gone = std::time::Instant::now();
    drop(c);
    let (left, closed) = tokio::time::timeout(Duration::from_secs(10), sent.recv())
        .await
        .expect("sent once the client is gone")
        .unwrap();
    let took = gone.elapsed();
    assert!(
        took < Duration::from_secs(2),
        "sent {took:?} after the client hung up"
    );
    assert!(
        closed,
        "the connection is closed ({left} bytes were left queued)"
    );
    hub.stop();
}

/// `Conn::sent` ends once the answer is written to the system, not when it is queued: an answer
/// larger than the socket holds is not sent while its client reads nothing, and is all written
/// (nothing left queued) once the client has read it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_answer_is_sent_once_it_is_written_not_when_it_is_queued() {
    use faustian_hub_wire::{Conn, Handler};
    use std::sync::{Arc, Mutex};
    use tokio::sync::mpsc;
    struct Big {
        replied: Mutex<Option<mpsc::UnboundedSender<()>>>,
        sent: mpsc::UnboundedSender<usize>,
    }
    impl Handler for Big {
        fn call(&self, conn: &Conn, call: faustian_proto::Call) {
            conn.reply(call.id, Ok(json!({"text": "x".repeat(4 * MIB)})));
            let (conn, sent) = (conn.clone(), self.sent.clone());
            tokio::spawn(async move {
                conn.sent().await;
                let _ = sent.send(conn.queued());
            });
            if let Some(replied) = self.replied.lock().unwrap().take() {
                let _ = replied.send(());
            }
        }
    }
    let dir = scratch();
    let root = root_in(dir.path());
    let (replied_tx, mut replied) = mpsc::unbounded_channel();
    let (sent_tx, mut sent) = mpsc::unbounded_channel();
    let handler = Arc::new(Big {
        replied: Mutex::new(Some(replied_tx)),
        sent: sent_tx,
    });
    let hub = TestHub::start_at(root.address(), opts(), handler).await;
    let mut c = Raw::open(&hub.target(), Framing::Ndjson).await;
    c.hello(Role::Cli, Some(4), "faustian-cli", None).await;
    c.call(1, "big", json!({})).await;
    replied.recv().await.expect("answered");
    // Queued, and the client reads nothing: 4 MiB is more than the socket holds.
    assert!(sent.try_recv().is_err(), "sent before the client read it");
    let Some(Msg::Result(r)) = c.next().await else {
        panic!("no answer")
    };
    assert!(r.ok);
    let left = tokio::time::timeout(Duration::from_secs(10), sent.recv())
        .await
        .expect("sent once read")
        .unwrap();
    assert_eq!(left, 0, "nothing left queued");
    hub.stop();
}

/// CLI-1.13: the hub reads the token a hello gave (an outside client's `FAUSTIAN_TOKEN`) from
/// the connection, to check it; none when it gave none. Nothing it shows has it: not the
/// metrics. Once the connection ends, `ended` says so.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_hellos_token_is_the_connections_and_shown_nowhere() {
    const TOKEN: &str = "fmcp_made_up_for_this_test_only_0123456789abcdef";
    let dir = scratch();
    let root = root_in(dir.path());
    let hub = TestHub::start(&root, opts()).await;
    let mut with = ConnectOpts::new(hub.target(), "with-token");
    with.cookie = None;
    with.token = Some(TOKEN.into());
    let with = Link::connect(with).await.unwrap();
    let without = link(&hub, "without-token", Framing::Ndjson).await;
    let (a, b) = (
        hub.conn("with-token").await,
        hub.conn("without-token").await,
    );
    assert_eq!(a.token(), Some(TOKEN));
    assert_eq!(b.token(), None);
    let metrics = hub.server.metrics().to_string();
    assert!(!metrics.contains(TOKEN), "the token in the metrics");

    with.close().await;
    tokio::time::timeout(Duration::from_secs(5), a.ended())
        .await
        .expect("ended within 5 s");
    assert!(a.is_closed());
    assert!(!b.is_closed());
    without.close().await;
    hub.stop();
}

/// What the hub adds to `hub.metrics` (`Server::note`) is said beside the wire's, as it is each
/// time it is asked.
#[test]
fn a_note_of_the_hubs_is_in_the_metrics_as_it_is_now() {
    use faustian_hub_wire::{Note, Server};
    let server = Server::new(opts(), std::sync::Arc::new(TestOps));
    assert!(server.metrics().get("sessionEnd").is_none(), "none before");
    let note: Note = std::sync::Arc::new(std::sync::Mutex::new(json!("window")));
    server.note("sessionEnd", note.clone());
    assert_eq!(server.metrics()["sessionEnd"], "window");
    *note.lock().unwrap() = json!("no window: its thread ended");
    let m = server.metrics();
    assert_eq!(m["sessionEnd"], "no window: its thread ended");
    assert_eq!(m["v"], 1, "the wire's own keys stay: {m}");
}
