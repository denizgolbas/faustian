//! Work-item projects (dvvkc0): the hub reads the files v2 keeps and answers as v2 does.
//!
//! `fixtures/projects/v2-golden.json` holds v2's own answers on the fixture (made by
//! `fixtures/projects/v2-golden.js` from a v2 checkout); the hub must give the same.

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::LinkError;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

fn scratch() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fp")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

fn fixture() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/projects")
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let (a, b) = (e.path(), to.join(e.file_name()));
        if e.file_type().unwrap().is_dir() {
            copy(&a, &b);
        } else {
            std::fs::copy(&a, &b).unwrap();
        }
    }
}

/// The fixture under `root`: `home` (the runtime files) and `repo` (the project).
fn lay_out(root: &Path) {
    copy(&fixture().join("home"), &root.join("home"));
    copy(&fixture().join("repo"), &root.join("repo"));
    let repo = root.join("repo").to_string_lossy().into_owned();
    let projects = root.join("home/.faustian/projects");
    for e in std::fs::read_dir(&projects).unwrap() {
        let f = e.unwrap().path().join("runtime.json");
        let text = std::fs::read_to_string(&f).unwrap();
        std::fs::write(&f, text.replace("@REPO@", &repo)).unwrap();
    }
}

fn opts(root: &Root, home: &Path) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub"))
            .env("HOME", home)
            .env("USERPROFILE", home),
    );
    o
}

async fn stop(c: HubClient, root: &Root) {
    let pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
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
}

/// As the golden file has it: the scratch folder as @ROOT@, item lists in id order.
fn normal(v: &Value, root: &str) -> Value {
    let text = serde_json::to_string(v).unwrap();
    let quoted = serde_json::to_string(root).unwrap();
    let text = text.replace(&quoted[1..quoted.len() - 1], "@ROOT@");
    let mut out: Value = serde_json::from_str(&text).unwrap();
    fn sort(v: &mut Value) {
        match v {
            Value::Array(l) => l.iter_mut().for_each(sort),
            Value::Object(m) => {
                m.values_mut().for_each(sort);
                if let Some(Value::Array(items)) = m.get_mut("items")
                    && items.iter().all(|i| i["id"].is_string())
                {
                    items.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
                }
            }
            _ => {}
        }
    }
    sort(&mut out);
    out
}

/// What v3 adds to v2's snapshot, on purpose: an unreadable item's `path`, `line`, `code` and
/// `args` (a page says why in the user's language); each must be there, then is left out.
const V3_ADDS: [&str; 4] = ["path", "line", "code", "args"];

fn v3_adds_off(snapshot: &mut Value) {
    for it in snapshot["items"].as_array_mut().unwrap() {
        if it.get("error").is_some() {
            let m = it.as_object_mut().unwrap();
            for k in ["path", "code", "args"] {
                assert!(m.contains_key(k), "an unreadable item has its {k}: {m:?}");
            }
            for k in V3_ADDS {
                m.remove(k);
            }
        }
    }
}

/// The first place two values differ, for a readable failure.
fn first_difference(path: &str, a: &Value, b: &Value) -> Option<String> {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for k in x.keys().chain(y.keys()) {
                let (p, q) = (x.get(k), y.get(k));
                match (p, q) {
                    (Some(p), Some(q)) => {
                        if let Some(d) = first_difference(&format!("{path}.{k}"), p, q) {
                            return Some(d);
                        }
                    }
                    _ => return Some(format!("{path}.{k}: v3 {p:?}, v2 {q:?}")),
                }
            }
            None
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => x
            .iter()
            .zip(y)
            .enumerate()
            .find_map(|(i, (p, q))| first_difference(&format!("{path}[{i}]"), p, q)),
        _ => (a != b).then(|| format!("{path}: v3 {a}, v2 {b}")),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_hub_answers_as_v2_does_on_the_same_files() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out(&base);
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(opts(&root, &base.join("home")))
        .await
        .unwrap();
    let golden: Vec<Value> =
        serde_json::from_slice(&std::fs::read(fixture().join("v2-golden.json")).unwrap()).unwrap();
    assert!(golden.len() >= 18, "the golden cases are there");
    let repo = base.join("repo").to_string_lossy().into_owned();
    let mut wrong = Vec::new();
    for case in &golden {
        let op = case["op"].as_str().unwrap();
        let args_text = serde_json::to_string(&case["args"])
            .unwrap()
            .replace("@REPO@", &repo);
        let args: Value = serde_json::from_str(&args_text).unwrap();
        let got = c.call_raw(op, args).await;
        let said = format!("{op} {}", case["args"]);
        match (got, case.get("data"), case.get("error")) {
            (Ok(v), Some(want), None) => {
                let mut v = normal(&v, &base.to_string_lossy());
                if op == "project.snapshot" {
                    v3_adds_off(&mut v);
                }
                if let Some(d) = first_difference("", &v, want) {
                    wrong.push(format!("{said}: {d}"));
                }
            }
            (Err(LinkError::Hub { message, .. }), None, Some(want)) => {
                if message != want.as_str().unwrap() {
                    wrong.push(format!("{said}: v3 says {message:?}, v2 {want}"));
                }
            }
            (got, _, _) => wrong.push(format!("{said}: v3 {got:?}, v2 {case}")),
        }
    }
    stop(c, &root).await;
    assert!(wrong.is_empty(), "differs from v2:\n{}", wrong.join("\n"));
}

/// Reading changes nothing on disk: not the item files, and not the runtime files v2 writes.
#[tokio::test(flavor = "multi_thread")]
async fn reading_writes_nothing() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out(&base);
    let snapshot = |p: &Path| {
        let mut files = Vec::new();
        fn walk(d: &Path, out: &mut Vec<(std::path::PathBuf, Vec<u8>)>) {
            for e in std::fs::read_dir(d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    walk(&p, out);
                } else {
                    let bytes = std::fs::read(&p).unwrap();
                    out.push((p, bytes));
                }
            }
        }
        walk(p, &mut files);
        files.sort();
        files
    };
    let before = (snapshot(&base.join("home")), snapshot(&base.join("repo")));
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(opts(&root, &base.join("home")))
        .await
        .unwrap();
    let repo = base.join("repo").to_string_lossy().into_owned();
    let list = c
        .call_raw("project.list", json!({"folders": [repo]}))
        .await
        .unwrap();
    assert_eq!(list[0]["id"], "fixt01");
    c.call_raw("project.snapshot", json!({"project": "fixt01"}))
        .await
        .unwrap();
    c.call_raw("item.get", json!({"item": "d4e5f6"}))
        .await
        .unwrap();
    stop(c, &root).await;
    let after = (snapshot(&base.join("home")), snapshot(&base.join("repo")));
    assert!(before == after, "the files are as they were");
}

/// An unreadable item says where and why, for a page to say it in the user's language: its file
/// from the project's folder, the line to blame, and a code with its args (v2's English
/// `error` and full `file` stay as they were).
#[tokio::test(flavor = "multi_thread")]
async fn an_unreadable_item_says_its_file_line_and_why() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out(&base);
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(opts(&root, &base.join("home")))
        .await
        .unwrap();
    let snap = c
        .call_raw("project.snapshot", json!({"project": "fixt01"}))
        .await
        .unwrap();
    stop(c, &root).await;
    let item = |id: &str| {
        snap["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["id"] == id)
            .cloned()
            .unwrap()
    };
    let bad = item("bad001");
    assert_eq!(bad["error"], "unknown status later");
    assert!(bad["file"].as_str().unwrap().ends_with("bad001.md"));
    assert_eq!(bad["path"], "items/bad001.md");
    assert_eq!(bad["line"], 5, "status: is on the fifth line");
    assert_eq!(bad["code"], "unknown_status");
    assert_eq!(bad["args"]["status"], "later");
    assert_eq!(
        bad["args"]["valid"],
        json!([
            "todo", "running", "done", "toReview", "accepted", "reopened", "dropped"
        ])
    );
    let nested = item("bad002");
    assert_eq!(nested["path"], "items/bad002.md");
    assert_eq!(
        (&nested["code"], &nested["line"], &nested["args"]),
        (
            &json!("list_not_closed"),
            &json!(3),
            &json!({"key": "title"})
        )
    );
    // A readable item has none of them.
    assert!(item("a1b2c3").get("code").is_none());
}

/// A project found only in a folder (no runtime file under the home): `project.snapshot` finds
/// it by its id when given the same `folders` as `project.list` (the Projeler page gives the
/// app's folder and its chats'); without them it is not known.
#[tokio::test(flavor = "multi_thread")]
async fn a_snapshot_finds_a_project_in_the_folders_it_is_given() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    copy(&fixture().join("repo"), &base.join("repo"));
    std::fs::create_dir_all(base.join("home")).unwrap();
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(opts(&root, &base.join("home")))
        .await
        .unwrap();
    let repo = base.join("repo").to_string_lossy().into_owned();
    let unknown = c
        .call_raw("project.snapshot", json!({"project": "fixt01"}))
        .await;
    let snap = c
        .call_raw(
            "project.snapshot",
            json!({"project": "fixt01", "folders": [repo]}),
        )
        .await;
    stop(c, &root).await;
    assert!(
        matches!(&unknown, Err(LinkError::Hub { message, .. }) if message == "no project fixt01"),
        "{unknown:?}"
    );
    let snap = snap.unwrap();
    assert_eq!(snap["id"], "fixt01");
    assert_eq!(snap["items"].as_array().unwrap().len(), 10);
}
