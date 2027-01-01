//! xbk5ff: `owner.json` is written only when v3 adopts the data folder (plan/08 §2.7 B.3:
//! a backup first, then `{v: 1, app: "faustian3", …}`; f49pby MIG-1.10, `migrate adopt`). v2
//! reads it and stands down for good when it says `faustian3` (its `remote/owner.js`: held lock
//! or not). So a hub that takes the lock, serves and stops writes none: else one v3 hub run
//! would keep every v2 window out of the folder before any cutover, and v3 beside v2 would not
//! work. No crate but the one that adopts (`faustian-migrate`, not there yet) names the file.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use serde_json::json;
use std::path::Path;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fd")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

#[tokio::test]
async fn a_hub_that_takes_the_lock_and_stops_writes_no_owner_json() {
    let dir = scratch();
    let root = Root::new(dir.path().join("root"));
    let owner = root.path().join("owner.json");
    let mut opts = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    opts.starter.program = Some(HubProgram::new(env!("CARGO_BIN_EXE_faustiand")).own_home());
    let c = HubClient::connect(opts).await.unwrap();

    // The hub holds the lock and serves.
    let pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    assert!(
        root.lock_file().is_file(),
        "the hub holds run/faustiand.lock"
    );
    c.call_raw("accounts.list", json!({})).await.unwrap();
    assert!(!owner.exists(), "a running hub wrote owner.json");

    // It stops, and its process ends.
    c.call_raw("hub.stop", json!({})).await.unwrap();
    c.close().await;
    drop(c);
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(pid) {
            check.tick().await;
        }
    })
    .await
    .expect("the hub ends within 10 s");
    assert!(!owner.exists(), "a stopped hub left owner.json");
}

/// The crates' sources that name `owner.json`: none but the adopting one may (a writer
/// elsewhere, as at the lock, is the mistake this guards against).
#[test]
fn no_crate_but_the_one_that_adopts_names_owner_json() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut named = Vec::new();
    for krate in std::fs::read_dir(&crates).unwrap() {
        let krate = krate.unwrap().path();
        let name = krate.file_name().unwrap().to_string_lossy().into_owned();
        // The adopting crate (MIG-1.1/1.10).
        if name == "faustian-migrate" {
            continue;
        }
        let src = krate.join("src");
        if src.is_dir() {
            walk(&src, &mut named);
        }
    }
    assert!(
        named.is_empty(),
        "owner.json is written only by the adoption (faustian-migrate): {named:?}"
    );
}

fn walk(dir: &Path, named: &mut Vec<String>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            walk(&p, named);
        } else if p.extension().is_some_and(|x| x == "rs")
            && std::fs::read_to_string(&p).is_ok_and(|t| t.contains("owner.json"))
        {
            named.push(p.display().to_string());
        }
    }
}
