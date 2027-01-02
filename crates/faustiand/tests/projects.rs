//! Work-item projects (dvvkc0): the hub reads the files v2 keeps and answers as v2 does.
//!
//! `fixtures/projects/v2-golden.json` holds v2's own answers on the fixture (made by
//! `fixtures/projects/v2-golden.js` from a v2 checkout); the hub must give the same, and write an
//! item's file as v2 writes it where a case records the file.

mod guard;
mod window;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::{EventStream, LinkError, StreamItem, Subscription};
use faustian_proto::{ErrorCode, Role};
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fp")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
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

/// A path as it goes inside a JSON string: Windows' backslashes escaped.
fn in_json(p: &Path) -> String {
    let quoted = serde_json::to_string(&p.to_string_lossy()).unwrap();
    quoted[1..quoted.len() - 1].to_string()
}

/// The fixture under `root`: `home` (the runtime files) and `repo` (the project).
fn lay_out(root: &Path) {
    lay_out_set(&fixture(), root);
}

/// A set of fixture files under `root`: its `home` and `repo`.
fn lay_out_set(set: &Path, root: &Path) {
    copy(&set.join("home"), &root.join("home"));
    copy(&set.join("repo"), &root.join("repo"));
    let repo = in_json(&root.join("repo"));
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

/// As the Faustian app connects: the only connection that may give `folders`. A hub it starts
/// takes it as its proven window, the only one that answers a card or an item's question.
fn ui(o: HubOpts) -> HubOpts {
    window::proven(o)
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

/// The ways the scratch folder `root` is written: as it was read (Windows' `canonicalize` gives
/// `\\?\C:\…`, or `\\?\UNC\host\…`), and without the `\\?\`, as the hub writes a folder
/// (`places::plain`) and v2 does. The longer first, so it goes before the one inside it.
fn root_forms(root: &str) -> Vec<String> {
    let plain = match root.strip_prefix(r"\\?\UNC\") {
        Some(rest) => Some(format!(r"\\{rest}")),
        None => root.strip_prefix(r"\\?\").map(str::to_string),
    };
    let mut forms = vec![root.to_string()];
    forms.extend(plain);
    forms
}

/// A folder as the hub and v2 say it: read with `canonicalize` (on Windows `\\?\C:\…`),
/// written without the `\\?\` ([`root_forms`]' last).
fn plain_text(p: &Path) -> String {
    root_forms(&p.to_string_lossy()).pop().unwrap()
}

/// `text` with each form of `root` ([`root_forms`]) as @ROOT@, as it is written there and
/// within JSON's quotes.
fn hide_root(text: &str, root: &str) -> String {
    let mut text = text.to_string();
    for form in root_forms(root) {
        let quoted = serde_json::to_string(&form).unwrap();
        text = text
            .replace(&quoted[1..quoted.len() - 1], "@ROOT@")
            .replace(&form, "@ROOT@");
    }
    text
}

/// The scratch folder is @ROOT@ in each form a Windows hub writes it, a path under it with `/`:
/// the folder as `canonicalize` reads it (`\\?\C:\…`), as the hub and v2 write it (`C:\…`), on
/// a share (`\\?\UNC\host\…`, written `\\host\…`); and a Mac's as it is. In JSON's quotes, and in
/// a file's text.
#[test]
fn the_scratch_folder_is_hidden_in_each_form_windows_writes_it() {
    let drive = r"\\?\C:\Users\runneradmin\AppData\Local\Temp\.tmpAb12";
    let share = r"\\?\UNC\host\share\t";
    for (root, folder) in [
        (
            drive,
            r"C:\Users\runneradmin\AppData\Local\Temp\.tmpAb12\repo",
        ),
        (
            drive,
            r"\\?\C:\Users\runneradmin\AppData\Local\Temp\.tmpAb12\repo",
        ),
        (share, r"\\host\share\t\repo"),
        ("/private/tmp/fx", "/private/tmp/fx/repo"),
    ] {
        let v = normal(&json!({"folder": folder}), root, false, "9999");
        assert_eq!(v, json!({"folder": "@ROOT@/repo"}), "{root} {folder}");
        let file = serde_json::to_string(&json!({"folder": folder})).unwrap();
        let hidden = hide_root(&file, root);
        assert!(hidden.starts_with(r#"{"folder":"@ROOT@"#), "{hidden}");
        assert!(
            hidden.ends_with(r#"repo"}"#) && !hidden.contains(":\\"),
            "{hidden}"
        );
    }
    assert_eq!(
        root_forms(drive),
        [drive, r"C:\Users\runneradmin\AppData\Local\Temp\.tmpAb12"]
    );
    assert_eq!(root_forms("/private/tmp/fx"), ["/private/tmp/fx"]);
}

/// As the golden file has it: the scratch folder as @ROOT@, a path under it with `/` between its
/// parts (Windows says `\`), an `updated` from this run (`since` or later) as @NOW@, item lists
/// in id order (`sorted`; not a batch just made, whose ids are random).
fn normal(v: &Value, root: &str, sorted: bool, since: &str) -> Value {
    let text = serde_json::to_string(v).unwrap();
    let text = hide_root(&text, root);
    let mut out: Value = serde_json::from_str(&text).unwrap();
    fn walk(v: &mut Value, sorted: bool, since: &str) {
        match v {
            Value::String(s) if s.starts_with("@ROOT@") => *s = s.replace('\\', "/"),
            Value::Array(l) => l.iter_mut().for_each(|x| walk(x, sorted, since)),
            Value::Object(m) => {
                m.values_mut().for_each(|x| walk(x, sorted, since));
                // An item written or made in this run, or a version kept: when is another
                // moment each time.
                for k in ["updated", "created", "at"] {
                    if let Some(Value::String(u)) = m.get_mut(k)
                        && u.as_str() >= since
                    {
                        *u = "@NOW@".into();
                    }
                }
                if sorted
                    && let Some(Value::Array(items)) = m.get_mut("items")
                    && items.iter().all(|i| i["id"].is_string())
                {
                    items.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
                }
            }
            _ => {}
        }
    }
    walk(&mut out, sorted, since);
    out
}

/// The items a batch made, as its answer gives them (each before its children).
fn made_ids(list: &Value, out: &mut Vec<String>) {
    for x in list.as_array().into_iter().flatten() {
        out.push(x["id"].as_str().unwrap_or_default().to_string());
        made_ids(&x["children"], out);
    }
}

/// An item's file as the golden file has it: the first line of each of `keys` as `<key>: @NOW@`
/// (v2's moment is another), and each id a batch made as the name it was given.
fn golden_text(file: &Path, keys: &[&str], fresh: &[(String, String)]) -> String {
    let text = std::fs::read_to_string(file)
        .unwrap_or_else(|e| panic!("{} v2 has, v3 not: {e}", file.display()));
    let mut seen = Vec::new();
    let text: Vec<String> = text
        .split('\n')
        .map(
            |l| match keys.iter().find(|k| l.starts_with(&format!("{k}: "))) {
                Some(k) if !seen.contains(k) => {
                    seen.push(*k);
                    format!("{k}: @NOW@")
                }
                _ => l.to_string(),
            },
        )
        .collect();
    hide_quoted_ids(text.join("\n"), fresh)
}

/// [`hide_ids`] for an item file's text: a fresh id YAML would read as a number (`12e345`,
/// `0x1a2b`: digits and `e`, or `0x` first; v2's ids may be such) is written in quotes, by v2
/// as by v3 (`needsQuotes`), so its quoted form is named too: the golden file was made by a run
/// whose id needed none.
fn hide_quoted_ids(text: String, fresh: &[(String, String)]) -> String {
    let text = fresh
        .iter()
        .fold(text, |t, (id, name)| t.replace(&format!("\"{id}\""), name));
    hide_ids(text, fresh)
}

/// A file the golden file names (a case's `paths`), its text with each fresh id as its name: an
/// item's file (`.md`) as [`golden_text`] names them, in quotes too; JSON keeps its quotes.
fn golden_path_text(at: &str, text: String, fresh: &[(String, String)]) -> String {
    if at.ends_with(".md") {
        hide_quoted_ids(text, fresh)
    } else {
        hide_ids(text, fresh)
    }
}

/// A path the golden file names, each fresh id's name back as the id it stands for.
fn hide_ids_back(path: &str, fresh: &[(String, String)]) -> String {
    fresh.iter().fold(path.to_string(), |t, (id, name)| {
        t.replace(name.as_str(), id)
    })
}

fn hide_ids(text: String, fresh: &[(String, String)]) -> String {
    fresh
        .iter()
        .fold(text, |t, (id, name)| t.replace(id.as_str(), name))
}

/// What v3 adds to v2's snapshot, on purpose: an unreadable item's `path`, `line`, `code` and
/// `args` (a page says why in the user's language); each must be there, then is left out. And
/// a readable item's `settings` (what its agent starts with, for the page to set): its file's
/// `tool`, `model`, `effort`, `mode` and `account` lines, then left out.
const V3_ADDS: [&str; 4] = ["path", "line", "code", "args"];

/// v2 shows a project it has just made from the goal item it holds, not from its file: that copy
/// has no `size`, and the goal as given, its trailing spaces too. Read from the file, as v3
/// always reads it, the item has `size: ""` and the goal as written; each is taken as v2's.
fn held_copy_off(snapshot: &mut Value, v2: &Value) {
    let Some(items) = snapshot["items"].as_array_mut() else {
        return;
    };
    for it in items {
        let Some(theirs) = v2["items"]
            .as_array()
            .and_then(|l| l.iter().find(|x| x["id"] == it["id"]))
        else {
            continue;
        };
        if theirs.get("size").is_none() && it["size"] == "" {
            it.as_object_mut().unwrap().remove("size");
        }
        if let (Some(held), Some(read)) =
            (theirs["description"].as_str(), it["description"].as_str())
            && held != read
            && held.trim_end() == read
        {
            it["description"] = json!(held);
        }
    }
}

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
        } else if let Some(Value::Object(set)) = it.as_object_mut().unwrap().remove("settings") {
            assert!(!set.is_empty(), "{set:?}");
            for k in set.keys() {
                assert!(
                    [
                        "tool",
                        "model",
                        "effort",
                        "mode",
                        "account",
                        "reviewModel",
                        "reviewAccount"
                    ]
                    .contains(&k.as_str()),
                    "{k}"
                );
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
    answers_as_v2(&fixture(), 18).await;
}

/// v2's roll-up test's tree as files (tree/): progress and its bar ("3/5"), what needs the user
/// and what waits for review bubbling up, drafts left out, a parent with work of its own, outline
/// numbers, what an item waits for, and items found by number and by title, before and after the
/// last children are accepted, and the snapshot's `seq` after seven writes: as v2 answers on the
/// same files.
#[tokio::test(flavor = "multi_thread")]
async fn a_tree_rolls_up_as_v2_rolls_it_up() {
    answers_as_v2(&fixture().join("tree"), 22).await;
}

/// Each case of a set's v2-golden.json (at least `cases`) asked of the hub on the set's files:
/// the same answer, the same error, the same files after it.
async fn answers_as_v2(set: &Path, cases: usize) {
    let since = faustiand::projects::write::now_iso();
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out_set(set, &base);
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let golden: Vec<Value> =
        serde_json::from_slice(&std::fs::read(set.join("v2-golden.json")).unwrap()).unwrap();
    assert!(golden.len() >= cases, "the golden cases are there");
    let repo = in_json(&base.join("repo"));
    let mut wrong = Vec::new();
    // The ids batches made (random), each with its name in the golden file: @ID1@, @ID2@, ...
    let mut fresh: Vec<(String, String)> = Vec::new();
    // What an agent's calls count (the items each chat made), as v2's one service did.
    let counts = faustiand::projects::agent::Counts::default();
    let seqs = faustiand::projects::Seqs::default();
    let home = base.join("home");
    let folders = [base.join("repo").to_string_lossy().into_owned()];
    for (n, case) in golden.iter().enumerate() {
        let op = case["op"].as_str().unwrap();
        let args_text = serde_json::to_string(&case["args"])
            .unwrap()
            .replace("@REPO@", &repo);
        let args: Value = serde_json::from_str(&args_text).unwrap();
        // A case `as` a chat is its agent's call (`create_items`, `update_items`), by its key;
        // `turn.end`, the end of its turn with the reply `reply`, the notices it is told (a
        // planner's block made as the hub makes it, its own `items.create`, past no limit).
        let mut planned = Value::Null;
        let got: Result<Value, String> = match case["as"]["chat"].as_str() {
            Some(chat) if op == "turn.end" => {
                let turn = tokio::task::block_in_place(|| {
                    faustiand::projects::lines::turn_ended(
                        Some(&home),
                        &folders,
                        chat,
                        &format!("turn-{n}"),
                        args["reply"].as_str().unwrap(),
                        &seqs,
                    )
                });
                let mut said = turn.said.clone();
                if let Some(plan) = &turn.plan {
                    let made = tokio::task::block_in_place(|| {
                        faustiand::projects::agent::call(
                            Some(&home),
                            &folders,
                            chat,
                            "items.create",
                            &plan.args,
                            &counts,
                            &seqs,
                            faustiand::projects::agent::Allowed::default(),
                            faustiand::projects::Limits::default(),
                        )
                    });
                    let refused = made.as_ref().err().map(|e| e.message.clone());
                    if let Ok(v) = made {
                        planned = v["items"].clone();
                    }
                    said.extend(faustiand::projects::lines::planned(
                        plan,
                        refused.as_deref(),
                    ));
                }
                let texts: Vec<&str> = said.iter().map(|s| s.text.as_str()).collect();
                Ok(json!({"said": texts}))
            }
            Some(chat) => tokio::task::block_in_place(|| {
                faustiand::projects::agent::call(
                    Some(&home),
                    &folders,
                    chat,
                    op,
                    args.as_object().unwrap(),
                    &counts,
                    &seqs,
                    faustiand::projects::agent::Allowed::default(),
                    faustiand::projects::Limits::default(),
                )
            })
            .map_err(|e| e.message),
            None => c.call_raw(op, args).await.map_err(|e| match e {
                LinkError::Hub { message, .. } => message,
                other => format!("{other:?}"),
            }),
        };
        let said = format!("{op} {}", case["args"]);
        let mut made = Vec::new();
        made_ids(&planned, &mut made);
        if let (Ok(v), "items.create") = (&got, op) {
            made_ids(&v["items"], &mut made);
        }
        // A project made: its id, then its goal's.
        if let (Ok(v), "project.create") = (&got, op)
            && v.get("restored").is_none()
        {
            for k in ["id", "rootId"] {
                made.push(v[k].as_str().unwrap_or_default().to_string());
            }
        }
        for id in &made {
            if !fresh.iter().any(|(f, _)| f == id) {
                let name = format!("@ID{}@", fresh.len() + 1);
                fresh.push((id.clone(), name));
            }
        }
        match (got, case.get("data"), case.get("error")) {
            (Ok(v), Some(want), None) => {
                let made_or_changed = ["items.create", "items.update"].contains(&op);
                let v = normal(&v, &base.to_string_lossy(), !made_or_changed, &since);
                let mut v: Value = serde_json::from_str(&hide_ids(v.to_string(), &fresh)).unwrap();
                if op == "project.snapshot" {
                    v3_adds_off(&mut v);
                }
                if ["project.create", "project.snapshot"].contains(&op) {
                    held_copy_off(&mut v, want);
                }
                // v3 starts the agent itself: its chat and nickname come with v2's answer, and
                // whether its branch was there already.
                if op == "item.start" {
                    let o = v.as_object_mut().unwrap();
                    for k in ["chat", "nickname"] {
                        if o.remove(k).is_none_or(|c| !c.is_string()) {
                            wrong.push(format!("{said}: no {k}"));
                        }
                    }
                    if o.remove("again").is_none_or(|a| !a.is_boolean()) {
                        wrong.push(format!("{said}: no again"));
                    }
                }
                // v3 starts the planner or reviewer itself: its chat and nickname come with
                // v2's answer.
                if ["plan.start", "review.start"].contains(&op) {
                    let o = v.as_object_mut().unwrap();
                    for k in ["chat", "nickname"] {
                        if o.remove(k).is_none_or(|c| !c.is_string()) {
                            wrong.push(format!("{said}: no {k}"));
                        }
                    }
                }
                // v3 sends the answer itself: where it went comes with v2's answer, which says
                // what to send (`deliver`) instead.
                if op == "item.answer" {
                    let o = v.as_object_mut().unwrap();
                    if o.remove("sent").is_none() && o.remove("notSent").is_none() {
                        wrong.push(format!("{said}: neither sent nor notSent"));
                    }
                    o.remove("notSent");
                }
                let mut want = want.clone();
                if op == "item.answer" {
                    want.as_object_mut().unwrap().remove("deliver");
                }
                let want = &want;
                // v3 opens the chat itself: the chat to open, and how it was taken up.
                if op == "item.continue" {
                    let o = v.as_object_mut().unwrap();
                    for k in ["chat", "resumed"] {
                        if o.remove(k).is_none_or(|c| !c.is_string()) {
                            wrong.push(format!("{said}: no {k}"));
                        }
                    }
                }
                if let Some(d) = first_difference("", &v, want) {
                    wrong.push(format!("{said}: {d}"));
                }
            }
            (Err(message), None, Some(want)) => {
                if message != want.as_str().unwrap() {
                    wrong.push(format!("{said}: v3 says {message:?}, v2 {want}"));
                }
            }
            (got, _, _) => wrong.push(format!("{said}: v3 {got:?}, v2 {case}")),
        }
        // An item's file after the call, as v2 writes it (v2's `updated` is another moment).
        let item_file = |id: &str| base.join(format!("repo/.faustian/project/items/{id}.md"));
        // An item a batch made is named as the golden file names it; its created line is now.
        let named = |id: &str| -> String {
            let real = fresh.iter().find(|(_, n)| n == id).map(|(r, _)| r.as_str());
            let keys: &[&str] = match real {
                Some(_) => &["updated", "created"],
                None => &["updated"],
            };
            golden_text(&item_file(real.unwrap_or(id)), keys, &fresh)
        };
        let files: Vec<&str> = match &case["file"] {
            Value::String(id) => vec![id.as_str()],
            Value::Array(l) => l.iter().filter_map(Value::as_str).collect(),
            _ => Vec::new(),
        };
        let wants: Vec<&str> = match &case["text"] {
            Value::String(t) => vec![t.as_str()],
            Value::Array(l) => l.iter().filter_map(Value::as_str).collect(),
            _ => Vec::new(),
        };
        for (id, want) in files.iter().zip(&wants) {
            let text = named(id);
            if text != *want {
                wrong.push(format!("{said}: {id}'s file is\n{text}\nv2 wrote\n{want}"));
            }
        }
        // The files a case names by their path under the scratch folder, after the call.
        if let (Some(Value::Array(paths)), Some(Value::Array(want))) =
            (case.get("paths"), case.get("saved"))
        {
            let at_now = |text: &str| -> String {
                let lines = text.split('\n').map(|l| {
                    match ["updated", "created"]
                        .iter()
                        .find(|k| l.starts_with(&format!("{k}: ")))
                    {
                        Some(k) => format!("{k}: @NOW@"),
                        None => l.to_string(),
                    }
                });
                let mut text = lines.collect::<Vec<_>>().join("\n");
                let key = r#""at":""#;
                let mut from = 0;
                while let Some(i) = text[from..].find(key).map(|i| from + i + key.len()) {
                    let end = text[i..].find('"').map_or(text.len(), |e| i + e);
                    text.replace_range(i..end, "@NOW@");
                    from = i;
                }
                // A question's moment in a runtime file, in ms.
                let key = r#""at": "#;
                let mut from = 0;
                while let Some(i) = text[from..].find(key).map(|i| from + i + key.len()) {
                    let end = text[i..]
                        .find(|c: char| !c.is_ascii_digit())
                        .map_or(text.len(), |e| i + e);
                    if end > i {
                        text.replace_range(i..end, r#""@NOW@""#);
                    }
                    from = i;
                }
                text
            };
            for (p, want) in paths.iter().zip(want) {
                let at = hide_ids_back(p.as_str().unwrap(), &fresh);
                let text = std::fs::read_to_string(base.join(&at)).unwrap_or_default();
                let text = without_lines_read(&text);
                let text = hide_root(&at_now(&text), &base.to_string_lossy());
                // A runtime file's folder in JSON, its separators as v2's on a Mac.
                let text = if cfg!(windows) {
                    text.replace("\\\\", "/")
                } else {
                    text
                };
                let text = golden_path_text(&at, text, &fresh);
                if text != want.as_str().unwrap() {
                    wrong.push(format!("{said}: {at} is\n{text}\nv2 wrote\n{want}"));
                }
            }
        }
        if case.get("paths").is_some() != case.get("saved").is_some() {
            wrong.push(format!("{said}: paths and saved go together"));
        }
        // The files a batch made, as v2 writes new items.
        if let Some(Value::Array(want)) = case.get("texts") {
            let texts: Vec<String> = made
                .iter()
                .map(|id| golden_text(&item_file(id), &["updated", "created"], &fresh))
                .collect();
            if texts.len() != want.len() {
                wrong.push(format!(
                    "{said}: {} files made, v2 made {}",
                    texts.len(),
                    want.len()
                ));
            }
            for (text, want) in texts.iter().zip(want) {
                if text != want.as_str().unwrap() {
                    wrong.push(format!("{said}: a new file is\n{text}\nv2 wrote\n{want}"));
                }
            }
        }
    }
    stop(c, &root).await;
    assert!(wrong.is_empty(), "differs from v2:\n{}", wrong.join("\n"));
}

/// A runtime file without the reply each chat's row says v3 read last (`linesRead`, v3's
/// own: v2 has no such key); any other file as it is.
fn without_lines_read(text: &str) -> String {
    let Ok(mut runtime) = serde_json::from_str::<Value>(text) else {
        return text.to_string();
    };
    let Some(items) = runtime.get_mut("items").and_then(Value::as_object_mut) else {
        return text.to_string();
    };
    let mut had = false;
    for r in items.values_mut() {
        for c in r
            .get_mut("chats")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            had |= c
                .as_object_mut()
                .and_then(|c| c.remove("linesRead"))
                .is_some();
        }
    }
    if had {
        serde_json::to_string_pretty(&runtime).unwrap()
    } else {
        text.to_string()
    }
}

/// An item file whose fresh id needs quotes (a random id may read as a number: `12e345`) is
/// named as the golden file names it, so the golden cases do not fail now and then on such an
/// id (an_agent_makes_and_changes_items_as_v2_lets_it, seen once in a full run): read by a
/// batch's `texts` and by a case's `paths` alike (projects_are_made_as_v2_makes_them, a
/// project's goal `e12345`, seen once); a JSON file keeps its quotes.
#[test]
fn a_fresh_id_written_in_quotes_is_named_as_the_golden_file_names_it() {
    let dir = scratch();
    let file = dir.path().join("12e345.md");
    std::fs::write(
        &file,
        "---\nid: \"12e345\"\nparent: hjk2m3\nblockedBy: [\"0x7a9b\", hjk2m3]\nupdated: x\n---\n",
    )
    .unwrap();
    let fresh = [
        ("hjk2m3".to_string(), "@ID4@".to_string()),
        ("12e345".to_string(), "@ID5@".to_string()),
        ("0x7a9b".to_string(), "@ID6@".to_string()),
    ];
    assert_eq!(
        golden_text(&file, &["updated"], &fresh),
        "---\nid: @ID5@\nparent: @ID4@\nblockedBy: [@ID6@, @ID4@]\nupdated: @NOW@\n---\n"
    );
    let goal = "---\nid: \"e12345\"\ntitle: Goal\n---\n".to_string();
    let named = [("e12345".to_string(), "@ID2@".to_string())];
    assert_eq!(
        golden_path_text("repo/.faustian/project/items/e12345.md", goal, &named),
        "---\nid: @ID2@\ntitle: Goal\n---\n"
    );
    let json = r#"{"root": "e12345"}"#.to_string();
    assert_eq!(
        golden_path_text("repo/.faustian/project/project.json", json, &named),
        r#"{"root": "@ID2@"}"#
    );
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
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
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
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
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

/// Only the Faustian app (the `ui` connection) gives `folders`: the CLI, a client, an MCP
/// connection or a runner that gives them is refused (a window, v2's, does not reach v3's hub), so an agent cannot have the hub
/// read (or write in) a folder of its choosing. Without them it is answered from the home's
/// projects.
#[tokio::test(flavor = "multi_thread")]
async fn only_the_app_gives_folders_to_look_in() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    copy(&fixture().join("repo"), &base.join("repo"));
    std::fs::create_dir_all(base.join("home")).unwrap();
    let home = base.join("home");
    let root = Root::from_flag(base.join("data"));
    let app = HubClient::connect(ui(opts(&root, &home))).await.unwrap();
    let repo = base.join("repo").to_string_lossy().into_owned();
    let mut wrong = Vec::new();
    for role in [Role::Client, Role::Cli, Role::Mcp, Role::Runner] {
        let mut o = opts(&root, &home);
        o.link.role = role;
        let c = HubClient::connect(o).await.unwrap();
        for (op, args) in [
            ("project.list", json!({"folders": [repo]})),
            (
                "project.snapshot",
                json!({"project": "fixt01", "folders": [repo]}),
            ),
        ] {
            match c.call_raw(op, args).await {
                Err(LinkError::Hub {
                    code,
                    message,
                    detail,
                    ..
                }) if code == Some(ErrorCode::Refused)
                    && message
                        == format!("{op}: only the Faustian app gives folders to look in")
                    && detail.as_ref().and_then(|d| d.get("code"))
                        == Some(&json!("folders_ui_only")) => {}
                other => wrong.push(format!("{role:?} {op}: {other:?}")),
            }
        }
        match c.call_raw("project.list", json!({})).await {
            Ok(v) if v == json!([]) => {}
            other => wrong.push(format!("{role:?} project.list without folders: {other:?}")),
        }
        c.close().await;
    }
    // The library refuses it too: a caller in the hub says who asked.
    let args = json!({"item": "a1b2c3", "status": "done", "folders": [repo]});
    let lib = faustiand::projects::call(
        "item.setStatus",
        args.as_object().unwrap(),
        Some(&home),
        false,
    );
    let list = app
        .call_raw("project.list", json!({"folders": [repo]}))
        .await
        .unwrap();
    stop(app, &root).await;
    assert!(wrong.is_empty(), "not refused:\n{}", wrong.join("\n"));
    assert_eq!(
        lib.map_err(|e| e.code),
        Err(ErrorCode::Refused),
        "item.setStatus with folders, not from the app"
    );
    assert_eq!(list[0]["id"], "fixt01", "the app's folders are looked in");
    assert!(
        std::fs::read_to_string(base.join("repo/.faustian/project/items/a1b2c3.md"))
            .unwrap()
            .contains("status: accepted"),
        "nothing was written"
    );
}

/// A link (symlink) in a project is not followed: a `.faustian` that is a link, an item file that
/// is one, or an `items` folder that is one is not read; a log that is one is not written (and the
/// item's file stays as it was); a link put where the temporary file goes is not written through.
/// What the links point to stays as it was.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_link_out_of_a_project_is_not_followed() {
    use std::os::unix::fs::symlink;
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    copy(&fixture().join("repo"), &base.join("repo"));
    std::fs::create_dir_all(base.join("home")).unwrap();
    let home = base.join("home");
    let items = base.join("repo/.faustian/project/items");
    // Elsewhere: an item file, a log, and a whole project.
    let out = base.join("outside");
    std::fs::create_dir_all(&out).unwrap();
    let a1 = std::fs::read_to_string(items.join("a1b2c3.md")).unwrap();
    std::fs::write(out.join("zz9999.md"), a1.replace("a1b2c3", "zz9999")).unwrap();
    std::fs::write(out.join("log.jsonl"), "{\"kind\": \"elsewhere\"}\n").unwrap();
    copy(&fixture().join("repo"), &out.join("proj"));
    let proj = std::fs::read_to_string(out.join("proj/.faustian/project/project.json")).unwrap();
    std::fs::write(
        out.join("proj/.faustian/project/project.json"),
        proj.replace("fixt01", "fixt02"),
    )
    .unwrap();
    symlink(out.join("zz9999.md"), items.join("zz9999.md")).unwrap();
    std::fs::remove_file(items.join("d4e5f6.log.jsonl")).unwrap();
    symlink(out.join("log.jsonl"), items.join("d4e5f6.log.jsonl")).unwrap();
    // A folder whose .faustian is a link, and one whose items folder is.
    std::fs::create_dir_all(base.join("linked")).unwrap();
    symlink(out.join("proj/.faustian"), base.join("linked/.faustian")).unwrap();
    let third = base.join("third/.faustian/project");
    std::fs::create_dir_all(&third).unwrap();
    std::fs::write(third.join("project.json"), proj.replace("fixt01", "fixt03")).unwrap();
    symlink(
        out.join("proj/.faustian/project/items"),
        third.join("items"),
    )
    .unwrap();
    let elsewhere = || {
        let mut files = Vec::new();
        fn walk(d: &Path, out: &mut Vec<(std::path::PathBuf, Vec<u8>)>) {
            for e in std::fs::read_dir(d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    walk(&p, out);
                } else {
                    out.push((p.clone(), std::fs::read(&p).unwrap()));
                }
            }
        }
        walk(&out, &mut files);
        files.sort();
        files
    };
    let before = elsewhere();
    let d4 = std::fs::read(items.join("d4e5f6.md")).unwrap();

    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &home))).await.unwrap();
    let pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    // Where the hub puts m0n1p2's new file before the rename: a link to elsewhere.
    let tmp_link = items.join(format!("m0n1p2.md.{pid}.tmp"));
    symlink(out.join("tmp-target"), &tmp_link).unwrap();
    let folders = json!([base.join("repo"), base.join("linked"), base.join("third")]);
    let list = c
        .call_raw("project.list", json!({"folders": folders}))
        .await
        .unwrap();
    let snap = c
        .call_raw(
            "project.snapshot",
            json!({"project": "fixt01", "folders": folders}),
        )
        .await
        .unwrap();
    let to_log = c
        .call_raw(
            "item.setStatus",
            json!({"project": "fixt01", "item": "d4e5f6", "status": "done", "folders": folders}),
        )
        .await;
    let to_tmp = c
        .call_raw(
            "item.setStatus",
            json!({"project": "fixt01", "item": "m0n1p2", "status": "toReview", "folders": folders}),
        )
        .await;
    stop(c, &root).await;

    let mut wrong = Vec::new();
    let mut want = |ok: bool, what: String| {
        if !ok {
            wrong.push(what);
        }
    };
    let ids: Vec<&str> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    want(
        ids == ["fixt01", "fixt03"],
        format!("not the project behind a link: {ids:?}"),
    );
    let snap_items: Vec<&str> = snap["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap())
        .collect();
    want(
        snap_items.len() == 10 && !snap_items.contains(&"zz9999"),
        format!("not the item behind a link: {snap_items:?}"),
    );
    want(
        matches!(&to_log, Err(LinkError::Hub { code: Some(ErrorCode::Failed), message, .. })
            if message.contains("not a plain file")),
        format!("not written through a log that is a link: {to_log:?}"),
    );
    want(
        std::fs::read(items.join("d4e5f6.md")).unwrap() == d4,
        "the item's file stays as it was when its log cannot be written".into(),
    );
    want(to_tmp.is_ok(), format!("m0n1p2 is set: {to_tmp:?}"));
    want(
        plain_file(&items.join("m0n1p2.md"))
            && std::fs::read_to_string(items.join("m0n1p2.md"))
                .unwrap()
                .contains("status: toReview"),
        "m0n1p2's file is a file of its own, with its new status".into(),
    );
    want(
        std::fs::symlink_metadata(&tmp_link).is_err(),
        "the link where the temporary file goes is gone".into(),
    );
    want(
        before == elsewhere() && !out.join("tmp-target").exists(),
        "nothing elsewhere changed".into(),
    );
    assert!(wrong.is_empty(), "followed a link:\n{}", wrong.join("\n"));
}

#[cfg(unix)]
fn plain_file(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.is_file())
}

/// Git in `dir` for a test: no user settings of the machine's, no hooks.
#[cfg(unix)]
fn git(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// `item.start` in a git repository: the item gets its own worktree and branch (from the base
/// branch: its parent's branch is not there), its file says running, its branch and its agent
/// (and nothing else changes), its log the start and the chat, the runtime the account, the
/// worktree and the chat; the agent's chat works there and its first message is the item's
/// prompt. Started again, the same worktree and branch (`again`); `folder: "main"` starts in the
/// repository itself;
/// an `expectRev` that is not the item's revision writes nothing.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn an_item_starts_its_agent_in_its_own_worktree() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out(&base);
    let repo = base.join("repo");
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "plan"]);
    let items = repo.join(".faustian/project/items");
    let read = |id: &str| std::fs::read_to_string(items.join(format!("{id}.md"))).unwrap();
    let log = |id: &str| {
        std::fs::read_to_string(items.join(format!("{id}.log.jsonl"))).unwrap_or_default()
    };
    let runtime_file = base.join("home/.faustian/projects/fixt01/runtime.json");
    let runtime =
        || -> Value { serde_json::from_slice(&std::fs::read(&runtime_file).unwrap()).unwrap() };
    let before = (read("m0n1p2"), log("m0n1p2"), read("t6v7w8"), log("t6v7w8"));
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let started = c
        .call_raw("item.start", json!({"item": "m0n1p2", "account": "claude"}))
        .await
        .unwrap();
    let again = c
        .call_raw("item.start", json!({"item": "m0n1p2", "account": "claude"}))
        .await
        .unwrap();
    let stale = c
        .call_raw(
            "item.start",
            json!({"item": "t6v7w8", "account": "claude", "expectRev": 99}),
        )
        .await;
    let after_stale = (read("t6v7w8"), log("t6v7w8"));
    let main = c
        .call_raw(
            "item.start",
            json!({"item": "t6v7w8", "account": "claude", "folder": "main"}),
        )
        .await
        .unwrap();
    let snap = c
        .call_raw("project.snapshot", json!({"project": "fixt01"}))
        .await
        .unwrap();
    let chats = c.call_raw("chats.list", json!({})).await.unwrap();
    stop(c, &root).await;

    let worktree = repo.join(".faustian/worktrees/m0n1p2");
    let branch = "faustian/write-the-status-m0n1p2";
    assert_eq!(
        started["cwd"],
        json!(worktree.to_string_lossy()),
        "{started}"
    );
    assert_eq!(
        (&started["branch"], &started["base"], &started["role"]),
        (&json!(branch), &json!("main"), &json!("worker"))
    );
    assert!(
        worktree.join(".faustian/project/project.json").exists(),
        "a checkout"
    );
    assert_eq!(git(&worktree, &["branch", "--show-current"]), branch);
    assert_eq!(
        std::fs::read_to_string(repo.join(".faustian/worktrees/.gitignore")).unwrap(),
        "*\n",
        "the worktrees are kept out of git"
    );
    // The item's file: running, its branch, its agent; nothing else.
    let now = read("m0n1p2");
    let lines = ["status", "branch", "owner", "updated", "rev"];
    assert_eq!(untouched(&now, &lines), untouched(&before.0, &lines));
    for line in [
        "status: running",
        &format!("branch: {branch}"),
        "owner: agent claude",
    ] {
        assert!(now.lines().any(|l| l == line), "{line}: {now}");
    }
    // Its log: the start and the chat, twice (it was started twice), after what was there.
    let grown = log("m0n1p2");
    assert!(grown.starts_with(&before.1));
    let added: Vec<Value> = grown[before.1.len()..]
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(added.len(), 4, "{added:?}");
    assert_eq!(
        (
            &added[0]["kind"],
            &added[0]["start"],
            &added[0]["branch"],
            &added[0]["account"]
        ),
        (
            &json!("status"),
            &json!(true),
            &json!(branch),
            &json!("claude")
        )
    );
    assert_eq!(
        (&added[1]["kind"], &added[1]["role"], &added[1]["nickname"]),
        (&json!("chat"), &json!("worker"), &started["nickname"])
    );
    // The runtime: the account, the worktree and its base, the chats.
    let r = runtime();
    let rt = &r["items"]["m0n1p2"];
    assert_eq!(
        (&rt["account"], &rt["worktree"], &rt["base"]),
        (
            &json!("claude"),
            &json!(worktree.to_string_lossy()),
            &json!("main")
        )
    );
    let bound: Vec<&Value> = rt["chats"].as_array().unwrap().iter().collect();
    assert_eq!(bound.len(), 2);
    assert_eq!(
        (&bound[0]["chat"], &bound[0]["role"], &bound[0]["account"]),
        (&started["chat"], &json!("worker"), &json!("claude"))
    );
    // Started again: the same worktree and branch (not made again), a new chat.
    assert_eq!(
        (&again["cwd"], &again["branch"]),
        (&started["cwd"], &started["branch"])
    );
    assert_eq!(
        (&started["again"], &again["again"]),
        (&json!(false), &json!(true))
    );
    assert_ne!(again["chat"], started["chat"]);
    // The snapshot names the chat, for the page to open it.
    let m0 = snap["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == "m0n1p2")
        .unwrap();
    assert_eq!(m0["status"], "running");
    assert_eq!(m0["runtime"]["chats"][0]["chat"], started["chat"]);
    // The chat works in the worktree and was told the item.
    let row = chats
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == started["chat"])
        .unwrap_or_else(|| panic!("the chat is listed: {chats}"));
    assert_eq!(row["folder"], started["cwd"]);
    let first = row["first"]
        .as_str()
        .or(row["title"].as_str())
        .unwrap_or("");
    assert!(
        first.starts_with("You are working on item 3.2 \"Write the status\""),
        "{row}"
    );
    // A stale revision: refused, nothing written.
    assert!(
        matches!(
            &stale,
            Err(LinkError::Hub {
                code: Some(ErrorCode::Conflict),
                ..
            })
        ),
        "{stale:?}"
    );
    assert_eq!(after_stale, (before.2.clone(), before.3.clone()));
    assert!(!repo.join(".faustian/worktrees/t6v7w8").exists());
    // In the repository itself: no worktree, no branch.
    assert_eq!(main["cwd"], json!(repo.to_string_lossy()));
    assert_eq!(main["branch"], "");
    assert!(!repo.join(".faustian/worktrees/t6v7w8").exists());
    assert!(read("t6v7w8").contains("status: running"));
}

/// The fixture laid out under `base`, its repository a git one with one commit: the repository.
#[cfg(unix)]
fn in_git(base: &Path) -> std::path::PathBuf {
    lay_out(base);
    let repo = base.join("repo");
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "plan"]);
    repo
}

/// Every file under `dir` but git's own, with its bytes.
#[cfg(unix)]
fn files(dir: &Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    fn walk(d: &Path, out: &mut Vec<(std::path::PathBuf, Vec<u8>)>) {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.file_name().is_some_and(|n| n == ".git") {
                continue;
            }
            let m = std::fs::symlink_metadata(&p).unwrap();
            if m.is_dir() {
                walk(&p, out);
            } else {
                out.push((p.clone(), std::fs::read(&p).unwrap_or_default()));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, &mut out);
    out.sort();
    out
}

/// What git has of the repository's branches and worktrees.
#[cfg(unix)]
fn branches_and_worktrees(repo: &Path) -> (String, String) {
    (
        git(repo, &["branch", "--list"]),
        git(repo, &["worktree", "list", "--porcelain"]),
    )
}

/// A refusal's code (`detail.code`).
fn code_of(r: &Result<Value, LinkError>) -> Option<Value> {
    match r {
        Err(LinkError::Hub { detail, .. }) => detail.as_ref().and_then(|d| d.get("code")).cloned(),
        _ => None,
    }
}

/// An item's start refused before anything is made: a connection but the app's
/// (`item_start_ui_only`), v2's refusals with their codes (a draft, an item closed, one
/// blocked), no account given nor used before (`account_missing`), an account not signed in
/// (`sign_in_needed`, looked at as with the real agent). No file, branch,
/// worktree or chat is left.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_start_is_refused_before_anything_is_made() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let repo = in_git(&base);
    let before = (
        files(&base.join("home")),
        files(&repo),
        branches_and_worktrees(&repo),
    );
    let root = Root::from_flag(base.join("data"));
    let signing = |mut o: HubOpts| {
        o.starter.program = o
            .starter
            .program
            .map(|p| p.env("FAUSTIAN_TEST_SIGN_IN", "1"));
        o
    };
    let app = HubClient::connect(ui(signing(opts(&root, &base.join("home")))))
        .await
        .unwrap();
    let mut said = Vec::new();
    for role in [Role::Client, Role::Cli, Role::Mcp, Role::Runner] {
        let mut o = signing(opts(&root, &base.join("home")));
        o.link.role = role;
        let c = HubClient::connect(o).await.unwrap();
        let r = c
            .call_raw("item.start", json!({"item": "m0n1p2", "account": "claude"}))
            .await;
        said.push((format!("{role:?}"), r));
        c.close().await;
    }
    let mut v2s = Vec::new();
    for id in ["h7j8k9", "a1b2c3", "d4e5f6"] {
        let r = app
            .call_raw("item.start", json!({"item": id, "account": "claude"}))
            .await;
        v2s.push(match r {
            Err(LinkError::Hub { detail, .. }) => detail.map(Value::Object),
            other => panic!("{id}: {other:?}"),
        });
    }
    let none = app.call_raw("item.start", json!({"item": "t6v7w8"})).await;
    let signed_out = app
        .call_raw("item.start", json!({"item": "m0n1p2", "account": "claude"}))
        .await;
    let chats = app.call_raw("chats.list", json!({})).await.unwrap();
    stop(app, &root).await;

    for (role, r) in &said {
        assert!(
            matches!(
                r,
                Err(LinkError::Hub {
                    code: Some(ErrorCode::Refused),
                    ..
                })
            ) && code_of(r) == Some(json!("item_start_ui_only")),
            "{role}: {r:?}"
        );
    }
    // v2's refusals (its English words) with a code and args, for the page's words.
    assert_eq!(
        v2s,
        [
            Some(json!({"code": "item_draft", "args": {}})),
            Some(json!({"code": "item_closed", "args": {"status": "accepted"}})),
            Some(json!({"code": "item_blocked", "args": {"blockers": ["h7j8k9"]}})),
        ]
    );
    assert_eq!(code_of(&none), Some(json!("account_missing")), "{none:?}");
    assert_eq!(
        code_of(&signed_out),
        Some(json!("sign_in_needed")),
        "{signed_out:?}"
    );
    assert_eq!(chats, json!([]), "no chat");
    let after = (
        files(&base.join("home")),
        files(&repo),
        branches_and_worktrees(&repo),
    );
    assert!(before == after, "nothing is made or written");
}

/// An item starts its agent on its own settings, written in its front matter (7yk7kf's
/// contract): its `model` and `mode` set before its first message goes, its own `account` the one
/// it starts with when none is given. A mode never taken from an item (bypassPermissions) is
/// not set, and its log's start says so. Settings that are not right are refused before anything
/// is made, each saying which and why, all in one (`item_run_invalid {errors}`): a tool other
/// than Claude Code's, a model, an effort or a mode the tool does not have, an account not set
/// up. No file, branch, worktree or chat is left by them.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn an_item_starts_its_agent_on_its_own_settings() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let repo = in_git(&base);
    let file = repo.join(".faustian/project/items/m0n1p2.md");
    let plain = std::fs::read_to_string(&file).unwrap();
    // The stand-in agent says its mode and model in its answer to a message asking "options?".
    let with = |lines: &str| {
        let text = plain
            .replacen("\nstatus: done\n", &format!("\nstatus: done\n{lines}"), 1)
            .replacen("bump rev.", "bump rev. options?", 1);
        std::fs::write(&file, text).unwrap();
    };
    let log = || std::fs::read_to_string(file.with_extension("log.jsonl")).unwrap_or_default();
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let start = || c.call_raw("item.start", json!({"item": "m0n1p2"}));
    let refused = |r: &Result<Value, LinkError>| match r {
        Err(LinkError::Hub {
            code: Some(ErrorCode::BadArgs),
            message,
            detail: Some(d),
            ..
        }) if d["code"] == "item_run_invalid" => {
            let fields: Vec<Value> = d["args"]["errors"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| e["field"].clone())
                .collect();
            (message.clone(), fields)
        }
        other => panic!("not refused for its settings: {other:?}"),
    };

    with("tool: codex\n");
    let before = (
        files(&base.join("home")),
        log(),
        branches_and_worktrees(&repo),
    );
    let codex = start().await;
    with("model: gpt-9\neffort: turbo\nmode: yolo\naccount: nobody\n");
    let wrong = start().await;
    let after = (
        files(&base.join("home")),
        log(),
        branches_and_worktrees(&repo),
    );
    let none = c.call_raw("chats.list", json!({})).await.unwrap();

    with("model: opus\nmode: plan\naccount: claude\n");
    let started = start().await.unwrap();
    let chat = started["chat"].as_str().unwrap().to_string();
    let (snap, mut events) = c.subscribe_chat(&chat).await.unwrap();
    answered(&snap, &mut events, "echo: You are working on item").await;
    let page = c
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    let first_log = log();

    with("mode: bypassPermissions\naccount: claude\n");
    let again = start().await.unwrap();
    let chat = again["chat"].as_str().unwrap().to_string();
    let (snap, mut events) = c.subscribe_chat(&chat).await.unwrap();
    answered(&snap, &mut events, "echo: You are working on item").await;
    let bypass = c
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    stop(c, &root).await;

    assert_eq!(
        refused(&codex),
        (
            "tool \"codex\" does not start an item's agent: only claude (Claude Code) runs \
             chats in Faustian so far"
                .to_string(),
            vec![json!("tool")]
        )
    );
    let (message, fields) = refused(&wrong);
    assert_eq!(
        fields,
        [
            json!("model"),
            json!("effort"),
            json!("mode"),
            json!("account")
        ]
    );
    for said in [
        "model \"gpt-9\" does not fit the tool claude",
        "effort \"turbo\" does not fit the tool claude",
        "mode \"yolo\" does not fit the tool claude",
        "account \"nobody\" is not an account set up in Faustian",
    ] {
        assert!(message.contains(said), "{said}: {message}");
    }
    assert!(before == after, "nothing is made or written");
    assert_eq!(none, json!([]), "no chat");

    // Its own model and mode, set before its first message went; its own account.
    let answer = |page: &Value| -> String {
        page["items"]
            .as_array()
            .unwrap()
            .iter()
            .rfind(|i| i["kind"] == "agent")
            .and_then(|i| i["text"].as_str())
            .unwrap_or("")
            .to_string()
    };
    assert!(
        answer(&page).contains(" [mode=plan model=opus]"),
        "{}",
        answer(&page)
    );
    assert_eq!(started["account"], "claude");
    let starts = |text: &str| -> Vec<Value> {
        text.lines()
            .map(|l| serde_json::from_str::<Value>(l).unwrap())
            .filter(|e| e["start"] == true)
            .collect()
    };
    let first = starts(&first_log);
    assert_eq!(first.len(), 1, "{first_log}");
    assert_eq!(first[0]["account"], "claude");
    assert!(first[0].get("warnings").is_none(), "{}", first[0]);
    // A mode never taken from an item: the agent's own, said in the log's start.
    assert!(
        answer(&bypass).contains(" [mode=default model=default]"),
        "{}",
        answer(&bypass)
    );
    let second = starts(&log());
    assert_eq!(
        second.last().unwrap()["warnings"],
        json!(["mode \"bypassPermissions\" is never taken from an item; started in default mode"])
    );
}

/// An item's reviewer starts on its own settings, written in its front matter (7yk7kf's
/// contract for a reviewer): its `reviewModel` set before its first message goes, its own
/// `reviewAccount` the one it starts with when none is given. None given and none written: today's
/// refusal (`account_missing`). Settings that are not right are refused before anything is
/// started, each saying which and why, all in one (`item_run_invalid {errors}`), and nothing is
/// written. A reviewer on the worker's model and account starts all the same, its log's start
/// saying so in one line (plan/15 asks for another).
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_reviewer_starts_on_its_items_own_review_settings() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let repo = in_git(&base);
    let file = repo.join(".faustian/project/items/m0n1p2.md");
    let plain = std::fs::read_to_string(&file).unwrap();
    // The stand-in agent says its mode and model in its answer to a message asking "options?":
    // the reviewer's first message names the item's title.
    let with = |lines: &str| {
        let text = plain
            .replacen("\nstatus: done\n", &format!("\nstatus: done\n{lines}"), 1)
            .replacen("Write the status", "Write the status options?", 1);
        std::fs::write(&file, text).unwrap();
    };
    let log = || std::fs::read_to_string(file.with_extension("log.jsonl")).unwrap_or_default();
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let review = |args: Value| c.call_raw("review.start", args);
    let answer_of = |page: &Value| -> String {
        page["items"]
            .as_array()
            .unwrap()
            .iter()
            .rfind(|i| i["kind"] == "agent")
            .and_then(|i| i["text"].as_str())
            .unwrap_or("")
            .to_string()
    };

    with("reviewModel: gpt-9\nreviewAccount: nobody\n");
    let before = (files(&base.join("home")), log());
    let wrong = review(json!({"item": "m0n1p2"})).await;
    with("");
    let missing = review(json!({"item": "m0n1p2"})).await;
    let after = (files(&base.join("home")), log());
    let none = c.call_raw("chats.list", json!({})).await.unwrap();

    // Its own model and account.
    with("reviewModel: haiku\nreviewAccount: claude\n");
    let started = review(json!({"item": "m0n1p2"})).await.unwrap();
    let chat = started["chat"].as_str().unwrap().to_string();
    let (snap, mut events) = c.subscribe_chat(&chat).await.unwrap();
    answered(&snap, &mut events, "echo: You are reviewing item").await;
    let page = c
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    let own_log = log();

    // On the worker's account and model (neither writes one): started, and said.
    with("account: claude\n");
    let same = review(json!({"item": "m0n1p2", "account": "claude"}))
        .await
        .unwrap();
    let same_log = log();
    stop(c, &root).await;

    match &wrong {
        Err(LinkError::Hub {
            code: Some(ErrorCode::BadArgs),
            message,
            detail: Some(d),
            ..
        }) if d["code"] == "item_run_invalid" => {
            let fields: Vec<&Value> = d["args"]["errors"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| &e["field"])
                .collect();
            assert_eq!(fields, [&json!("reviewModel"), &json!("reviewAccount")]);
            for said in [
                "reviewModel \"gpt-9\" does not fit the tool claude",
                "reviewAccount \"nobody\"",
            ] {
                assert!(message.contains(said), "{said}: {message}");
            }
        }
        other => panic!("not refused for its settings: {other:?}"),
    }
    assert_eq!(
        code_of(&missing),
        Some(json!("account_missing")),
        "{missing:?}"
    );
    assert!(before == after, "nothing is started or written");
    assert_eq!(none, json!([]), "no chat");

    assert_eq!(started["account"], "claude");
    assert!(
        answer_of(&page).contains("model=haiku]"),
        "{}",
        answer_of(&page)
    );
    let reviews = |text: &str| -> Vec<Value> {
        text.lines()
            .map(|l| serde_json::from_str::<Value>(l).unwrap())
            .filter(|e| e["kind"] == "review started")
            .collect()
    };
    let first = reviews(&own_log);
    assert_eq!(first.len(), 1, "{own_log}");
    assert_eq!(first[0]["account"], "claude");
    assert!(first[0].get("warnings").is_none(), "{}", first[0]);
    assert_eq!(same["account"], "claude");
    assert_eq!(
        reviews(&same_log).last().unwrap()["warnings"],
        json!(["the reviewer runs with the same model and account as the writer"])
    );
}

/// An item's own agent settings set by the app (`item.set`), checked as `item.start` checks
/// them: written in place (each line where it is, a new one after v2's, every other byte the
/// same; t6v7w8's CRLF kept), then a `settings` line in its log; an empty one taken out (`null`
/// in the log); the same again writes nothing. One that is not right is refused naming it
/// (`item_run_invalid`), with the item's others too (a model written by hand is checked when
/// the effort is set), and so is no setting (`item_set_nothing`), a stale revision (CONFLICT)
/// and any connection but the app's (`item_set_ui_only`): none of them writes anything. The
/// reviewer's (`reviewModel`, `reviewAccount`) are checked as `review.start` checks them. The
/// project's snapshot shows an item's settings (`settings`, v3's) for the page to set them.
#[tokio::test(flavor = "multi_thread")]
async fn an_items_settings_are_set_as_its_start_checks_them() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out(&base);
    let items = base.join("repo/.faustian/project/items");
    let read = |id: &str| std::fs::read_to_string(items.join(format!("{id}.md"))).unwrap();
    let log = |id: &str| {
        std::fs::read_to_string(items.join(format!("{id}.log.jsonl"))).unwrap_or_default()
    };
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let set = |args: Value| c.call_raw("item.set", args);
    let code = |r: &Result<Value, LinkError>| -> Option<Value> { code_of(r) };
    let (before, log_before) = (read("m0n1p2"), log("m0n1p2"));
    let made = set(
        json!({"item": "m0n1p2", "model": "opus", "effort": " high ",
        "mode": "plan", "account": "claude", "expectRev": 4}),
    )
    .await
    .unwrap();
    let after_set = (read("m0n1p2"), log("m0n1p2"));
    let same = set(json!({"item": "m0n1p2", "model": "opus"}))
        .await
        .unwrap();
    let after_same = (read("m0n1p2"), log("m0n1p2"));
    let out = set(json!({"item": "m0n1p2", "effort": ""})).await.unwrap();
    let after_out = (read("m0n1p2"), log("m0n1p2"));
    // The reviewer's: checked as review.start checks them.
    let review_wrong = set(json!({"item": "m0n1p2", "reviewModel": "gpt-9"})).await;
    let review = set(json!({"item": "m0n1p2", "reviewModel": "haiku", "reviewAccount": "claude"}))
        .await
        .unwrap();
    let after_review = read("m0n1p2");
    set(json!({"item": "m0n1p2", "reviewModel": "", "reviewAccount": ""}))
        .await
        .unwrap();
    let after_back = (read("m0n1p2"), log("m0n1p2"));
    let shown = c
        .call_raw("project.snapshot", json!({"project": "fixt01"}))
        .await
        .unwrap();

    // Refused: nothing written.
    let wrong = set(json!({"item": "m0n1p2", "model": "gpt-9", "account": "nobody"})).await;
    let tool = set(json!({"item": "m0n1p2", "tool": "codex"})).await;
    let none = set(json!({"item": "m0n1p2"})).await;
    let stale = set(json!({"item": "m0n1p2", "model": "haiku", "expectRev": 4})).await;
    let mut said = Vec::new();
    for role in [Role::Client, Role::Cli, Role::Mcp, Role::Runner] {
        let mut o = opts(&root, &base.join("home"));
        o.link.role = role;
        let other = HubClient::connect(o).await.unwrap();
        let r = other
            .call_raw("item.set", json!({"item": "m0n1p2", "model": "haiku"}))
            .await;
        said.push((format!("{role:?}"), code(&r)));
        other.close().await;
    }
    let after_refused = (read("m0n1p2"), log("m0n1p2"));
    // A model written by hand that is not right is checked when the effort is set.
    let hand = items.join("m0n1p2.md");
    std::fs::write(&hand, read("m0n1p2").replace("model: opus", "model: gpt-9")).unwrap();
    let by_hand = read("m0n1p2");
    let checked = set(json!({"item": "m0n1p2", "effort": "low"})).await;
    let after_hand = read("m0n1p2");
    // CRLF kept.
    let crlf = read("t6v7w8");
    set(json!({"item": "t6v7w8", "model": "haiku"}))
        .await
        .unwrap();
    let crlf_after = read("t6v7w8");
    stop(c, &root).await;

    assert_eq!(
        made,
        json!({"item": "m0n1p2", "rev": 5, "settings": {"model": "opus", "effort": "high",
            "mode": "plan", "account": "claude"}})
    );
    let lines = ["model", "effort", "mode", "account", "updated", "rev"];
    assert_eq!(untouched(&after_set.0, &lines), untouched(&before, &lines));
    for line in [
        "model: opus",
        "effort: high",
        "mode: plan",
        "account: claude",
        "rev: 5",
    ] {
        assert!(
            after_set.0.lines().any(|l| l == line),
            "{line}: {}",
            after_set.0
        );
    }
    // A log line, its moment taken off (there, as each line has it).
    let entry = |l: &str| -> Value {
        let mut v: Value = serde_json::from_str(l).unwrap();
        assert!(v.as_object_mut().unwrap().remove("at").is_some(), "{l}");
        v
    };
    let added: Vec<Value> = after_set.1[log_before.len()..].lines().map(entry).collect();
    assert_eq!(
        added,
        [
            json!({"by": "user", "kind": "settings", "model": "opus", "effort": "high",
            "mode": "plan", "account": "claude"})
        ]
    );
    assert_eq!(same["rev"], 5, "the same again: {same}");
    assert!(after_same == after_set, "the same again writes nothing");
    assert_eq!(
        out["settings"],
        json!({"model": "opus", "mode": "plan", "account": "claude"})
    );
    assert!(!after_out.0.contains("effort:"), "{}", after_out.0);
    let last = entry(after_out.1.lines().last().unwrap());
    assert_eq!(
        last,
        json!({"by": "user", "kind": "settings", "effort": null})
    );
    // The page's snapshot shows them (v3's `settings`), only on an item that writes some.
    let item = |id: &str| {
        shown["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["id"] == id)
            .cloned()
            .unwrap()
    };
    assert_eq!(item("m0n1p2")["settings"], out["settings"]);
    assert!(item("h7j8k9").get("settings").is_none(), "{shown}");

    let errors = |r: &Result<Value, LinkError>| -> Vec<Value> {
        match r {
            Err(LinkError::Hub {
                detail: Some(d), ..
            }) if d["code"] == "item_run_invalid" => d["args"]["errors"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| e["field"].clone())
                .collect(),
            other => panic!("not refused for its settings: {other:?}"),
        }
    };
    assert_eq!(errors(&wrong), [json!("model"), json!("account")]);
    assert_eq!(errors(&tool), [json!("tool")]);
    assert_eq!(code(&none), Some(json!("item_set_nothing")), "{none:?}");
    assert!(
        matches!(
            &stale,
            Err(LinkError::Hub {
                code: Some(ErrorCode::Conflict),
                ..
            })
        ),
        "{stale:?}"
    );
    for (role, c) in &said {
        assert_eq!(c, &Some(json!("item_set_ui_only")), "{role}");
    }
    assert!(after_refused == after_back, "nothing written when refused");
    assert_eq!(errors(&review_wrong), [json!("reviewModel")]);
    assert!(
        !after_back.0.contains("reviewModel:") && !after_back.0.contains("reviewAccount:"),
        "taken out again: {}",
        after_back.0
    );
    assert_eq!(
        review["settings"],
        json!({"model": "opus", "mode": "plan", "account": "claude", "reviewModel": "haiku",
            "reviewAccount": "claude"})
    );
    for line in ["reviewModel: haiku", "reviewAccount: claude"] {
        assert!(
            after_review.lines().any(|l| l == line),
            "{line}: {after_review}"
        );
    }
    assert_eq!(errors(&checked), [json!("model")]);
    assert_eq!(after_hand, by_hand, "nothing written");
    assert!(
        crlf.contains("\r\n") && crlf_after.contains("model: haiku\r\n"),
        "{crlf_after:?}"
    );
}

/// A step of an item's start that fails takes back the ones before it. The chat cannot start
/// (its account's folder cannot be made): its worktree and branch go. The files cannot be
/// written (a folder is where the runtime file is written first): its chat is forgotten too,
/// and the item's file, its log and the runtime file stay as they were.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_start_that_fails_midway_leaves_nothing_behind() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let repo = in_git(&base);
    let git_before = branches_and_worktrees(&repo);
    let repo_before = files(&repo);
    let root = Root::from_flag(base.join("data"));
    let accounts = base.join("data/accounts");
    std::fs::create_dir_all(&accounts).unwrap();
    std::fs::write(accounts.join("claude"), "not a folder").unwrap();
    let home_before = files(&base.join("home"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let start = json!({"item": "m0n1p2", "account": "claude"});
    let no_chat = c.call_raw("item.start", start.clone()).await;
    let after_no_chat = (
        files(&base.join("home")),
        files(&repo),
        branches_and_worktrees(&repo),
    );
    std::fs::remove_file(accounts.join("claude")).unwrap();
    // A folder where the hub writes the new runtime file first: it cannot be written.
    let pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    let in_the_way = format!("home/.faustian/projects/fixt01/runtime.json.{pid}.tmp");
    std::fs::create_dir(base.join(in_the_way)).unwrap();
    let home_then = files(&base.join("home"));
    let no_write = c.call_raw("item.start", start).await;
    let home_after = files(&base.join("home"));
    let chats = c.call_raw("chats.list", json!({})).await.unwrap();
    stop(c, &root).await;

    assert_eq!(
        code_of(&no_chat),
        Some(json!("account_folder_failed")),
        "{no_chat:?}"
    );
    assert!(
        after_no_chat == (home_before, repo_before.clone(), git_before.clone()),
        "the chat did not start: no worktree, no branch, nothing written"
    );
    assert!(
        matches!(
            &no_write,
            Err(LinkError::Hub {
                code: Some(ErrorCode::Failed),
                message,
                ..
            }) if message.contains("could not be written")
        ),
        "{no_write:?}"
    );
    assert_eq!(chats, json!([]), "the chat started is forgotten");
    assert_eq!(
        branches_and_worktrees(&repo),
        git_before,
        "no worktree, no branch"
    );
    assert!(
        files(&repo) == repo_before && home_after == home_then,
        "the item's file and log are as they were"
    );
}

/// v2's start checks a branch: a child branches from its parent's branch (the nearest
/// ancestor's, the project being `branching: nested` by default), its worktree on its own
/// branch at the parent's last commit, not the base branch's. And in the repository itself
/// git sees only the plan's files changed: the worktree is kept out of git, the runtime is
/// not there.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_child_starts_from_its_parents_branch_and_git_sees_only_the_plan() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let repo = in_git(&base);
    // The parent's branch (its file names it), a commit ahead of main.
    git(&repo, &["switch", "-q", "-c", "item/d4e5f6"]);
    std::fs::write(repo.join("parent.txt"), "the parent's work\n").unwrap();
    git(&repo, &["add", "parent.txt"]);
    git(&repo, &["commit", "-q", "-m", "parent"]);
    let parent_tip = git(&repo, &["rev-parse", "HEAD"]);
    git(&repo, &["switch", "-q", "main"]);
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let started = c
        .call_raw("item.start", json!({"item": "m0n1p2", "account": "claude"}))
        .await
        .unwrap();
    stop(c, &root).await;

    let branch = "faustian/write-the-status-m0n1p2";
    assert_eq!(
        (&started["base"], &started["branch"]),
        (&json!("item/d4e5f6"), &json!(branch)),
        "{started}"
    );
    let worktree = std::path::PathBuf::from(started["cwd"].as_str().unwrap());
    assert_eq!(
        git(&worktree, &["rev-parse", "--abbrev-ref", "HEAD"]),
        branch
    );
    assert_eq!(
        git(&worktree, &["rev-parse", "HEAD"]),
        parent_tip,
        "at the parent's last commit"
    );
    assert!(worktree.join("parent.txt").exists());
    let status = git(&repo, &["status", "--porcelain", "--untracked-files=all"]);
    let lines: Vec<&str> = status.lines().filter(|l| !l.is_empty()).collect();
    assert!(
        !lines.is_empty()
            && lines
                .iter()
                // `XY path`; the helper trims the first line's leading space.
                .filter_map(|l| l.trim_start().split_once(' '))
                .all(|(_, p)| p.trim_start().starts_with(".faustian/project/")),
        "{lines:?}"
    );
}

/// Reads a chat (its subscription's first answer `snap`, then its deltas) until it is idle with
/// the agent's answer starting with `text`: the answer may have come before the subscription.
#[cfg(unix)]
async fn answered(snap: &Value, events: &mut EventStream, text: &str) {
    let mut state = snap["meta"]["state"].as_str().unwrap_or("").to_string();
    let mut said = snap["items"]
        .as_array()
        .into_iter()
        .flatten()
        .rfind(|i| i["kind"] == "agent")
        .and_then(|i| i["text"].as_str())
        .unwrap_or("")
        .to_string();
    tokio::time::timeout(Duration::from_secs(20), async {
        while !(state == "idle" && said.starts_with(text)) {
            let Some(StreamItem::Event(ev)) = events.next().await else {
                continue;
            };
            for op in ev
                .data
                .get("ops")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                match op["op"].as_str() {
                    Some("upsert") if op["item"]["kind"] == "agent" => {
                        said = op["item"]["text"].as_str().unwrap_or("").to_string()
                    }
                    Some("text") => said.push_str(op["add"].as_str().unwrap_or("")),
                    _ => {}
                }
            }
            if let Some(s) = ev.data.get("meta").and_then(|m| m["state"].as_str()) {
                state = s.to_string();
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no answer {text:?}: {state} {said:?}"));
}

/// An item's chat keeps its session id in its runtime row once its agent opened the session
/// (v2 takes the chat up by it), and `item.continue` gives the chat to open: the hub's chat
/// as it is (`open`), opened again when closed (`reopened`), else a new chat in the worktree
/// taking the session up (`new`, as for a chat v2 started), its row naming it from then on.
/// An item with no chat, a chat gone with no session to take up, and a connection but the
/// app's are refused, each with its code.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn an_items_chat_is_continued_with_its_session() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let repo = in_git(&base);
    let worktree = repo.join(".faustian/worktrees/m0n1p2");
    let runtime_file = base.join("home/.faustian/projects/fixt01/runtime.json");
    let row = |id: &str| -> Value {
        let r: Value = serde_json::from_slice(&std::fs::read(&runtime_file).unwrap()).unwrap();
        r["items"][id]["chats"]
            .as_array()
            .and_then(|l| l.last().cloned())
            .unwrap_or(Value::Null)
    };
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let continued = || c.call_raw("item.continue", json!({"item": "m0n1p2"}));
    let started = c
        .call_raw("item.start", json!({"item": "m0n1p2", "account": "claude"}))
        .await
        .unwrap();
    let first = started["chat"].as_str().unwrap().to_string();
    let (snap, mut events) = c.subscribe_chat(&first).await.unwrap();
    answered(&snap, &mut events, "echo: You are working on item 3.2").await;
    let session = row("m0n1p2")["sessionId"]
        .as_str()
        .unwrap_or("")
        .to_string();
    let open = continued().await.unwrap();
    c.call_raw("chat.close", json!({"chat": first}))
        .await
        .unwrap();
    let reopened = continued().await.unwrap();
    let listed = c.call_raw("chats.list", json!({})).await.unwrap();
    c.call_raw("chat.forget", json!({"chat": first}))
        .await
        .unwrap();
    let new = continued().await.unwrap();
    let second = new["chat"].as_str().unwrap().to_string();
    let (snap, mut events) = c.subscribe_chat(&second).await.unwrap();
    c.call_raw("chat.send", json!({"chat": second, "text": "again"}))
        .await
        .unwrap();
    answered(&snap, &mut events, "echo: again").await;
    let after = row("m0n1p2");
    // A row whose chat is gone, with no session: nothing to take up.
    let mut r: Value = serde_json::from_slice(&std::fs::read(&runtime_file).unwrap()).unwrap();
    r["items"]["t6v7w8"] = json!({"account": "claude", "chats": [{"role": "worker",
        "sessionId": "", "chat": "hub:999", "started": 1}]});
    std::fs::write(&runtime_file, serde_json::to_string_pretty(&r).unwrap()).unwrap();
    let gone = c.call_raw("item.continue", json!({"item": "t6v7w8"})).await;
    let none = c.call_raw("item.continue", json!({"item": "a1b2c3"})).await;
    let mut o = opts(&root, &base.join("home"));
    o.link.role = Role::Cli;
    let cli = HubClient::connect(o).await.unwrap();
    let not_app = cli
        .call_raw("item.continue", json!({"item": "m0n1p2"}))
        .await;
    cli.close().await;
    stop(c, &root).await;

    assert!(
        session.starts_with("stub-"),
        "the session id is kept: {session:?}"
    );
    assert_eq!(
        (&open["chat"], &open["resumed"], &open["sessionId"]),
        (&json!(first), &json!("open"), &json!(session))
    );
    assert_eq!(open["cwd"], json!(worktree.to_string_lossy()));
    assert_eq!(
        (&reopened["chat"], &reopened["resumed"]),
        (&json!(first), &json!("reopened"))
    );
    assert!(
        listed
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["key"] == json!(first)),
        "open again: {listed}"
    );
    assert_ne!(second, first);
    assert_eq!(
        (&new["resumed"], &new["nickname"], &new["sessionId"]),
        (&json!("new"), &started["nickname"], &json!(session))
    );
    assert_eq!(
        std::fs::read_to_string(worktree.join("loaded")).unwrap(),
        session,
        "the new chat took the session up, in the worktree"
    );
    assert_eq!(
        (&after["chat"], &after["sessionId"]),
        (&json!(second), &json!(session)),
        "the row names the new chat"
    );
    assert_eq!(code_of(&gone), Some(json!("item_chat_gone")), "{gone:?}");
    assert_eq!(code_of(&none), Some(json!("item_no_chat")), "{none:?}");
    assert_eq!(
        code_of(&not_app),
        Some(json!("item_continue_ui_only")),
        "{not_app:?}"
    );
}

/// The next `projects.changed` within `within` (its data), or none.
async fn told(events: &mut EventStream, within: Duration) -> Option<Value> {
    match tokio::time::timeout(within, events.next()).await {
        Ok(Some(StreamItem::Event(e))) if e.event == "projects.changed" => {
            Some(Value::Object(e.data))
        }
        Ok(other) => panic!("not projects.changed: {other:?}"),
        Err(_) => None,
    }
}

/// A project's files changed: events subscribers get `projects.changed {project, items}` as it
/// happens, once a burst is over, with ids only. Two items written by hand are one event; the
/// hub's own status write is one event, not two; the project's own file says to read it all.
/// Reading (a snapshot) says nothing, nor does a link to a file elsewhere, written there; a
/// folder the app has not given is not watched until it gives it.
#[tokio::test(flavor = "multi_thread")]
async fn a_change_to_a_projects_files_is_told_once_with_its_items() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out(&base);
    // A second project, in a folder the app gives only later.
    copy(&fixture().join("repo"), &base.join("other"));
    let other = base.join("other/.faustian/project");
    let pj = std::fs::read_to_string(other.join("project.json")).unwrap();
    std::fs::write(other.join("project.json"), pj.replace("fixt01", "fixt09")).unwrap();
    let project = base.join("repo/.faustian/project");
    let items = project.join("items");
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let mut kinds = serde_json::Map::new();
    kinds.insert("kinds".into(), json!(["projects.changed"]));
    let (_, mut events) = c.subscribe(Subscription::events(kinds)).await.unwrap();
    let repo = base.join("repo").to_string_lossy().into_owned();
    c.call_raw("project.list", json!({"folders": [repo]}))
        .await
        .unwrap();
    let wait = Duration::from_secs(10);
    // Nothing more within this long: the burst was told once.
    let after = Duration::from_secs(1);

    // Reading every file says nothing.
    c.call_raw("project.snapshot", json!({"project": "fixt01"}))
        .await
        .unwrap();
    let read = told(&mut events, after).await;

    let append = |file: &Path| {
        use std::io::Write as _;
        let mut f = std::fs::OpenOptions::new().append(true).open(file).unwrap();
        f.write_all(b"\n").unwrap();
    };
    append(&items.join("a1b2c3.md"));
    append(&items.join("d4e5f6.md"));
    let by_hand = told(&mut events, wait).await;
    let by_hand_again = told(&mut events, after).await;

    c.call_raw(
        "item.setStatus",
        json!({"item": "h7j8k9", "status": "running"}),
    )
    .await
    .unwrap();
    let own = told(&mut events, wait).await;
    let own_again = told(&mut events, after).await;

    append(&project.join("project.json"));
    let whole = told(&mut events, wait).await;

    #[cfg(unix)]
    let linked = {
        let out = base.join("outside.md");
        std::fs::write(&out, "x").unwrap();
        std::os::unix::fs::symlink(&out, items.join("zz9999.md")).unwrap();
        append(&out);
        told(&mut events, after).await
    };
    #[cfg(not(unix))]
    let linked: Option<Value> = None;

    append(&other.join("items/a1b2c3.md"));
    let not_given = told(&mut events, after).await;
    let folders = json!([repo, base.join("other")]);
    c.call_raw("project.list", json!({"folders": folders}))
        .await
        .unwrap();
    append(&other.join("items/a1b2c3.md"));
    let given = told(&mut events, wait).await;
    stop(c, &root).await;

    assert_eq!(read, None, "a read is not a change");
    assert_eq!(
        by_hand,
        Some(json!({"project": "fixt01", "items": ["a1b2c3", "d4e5f6"]}))
    );
    assert_eq!(by_hand_again, None, "one event for the burst");
    assert_eq!(own, Some(json!({"project": "fixt01", "items": ["h7j8k9"]})));
    assert_eq!(own_again, None, "the hub's own write is told once");
    assert_eq!(whole, Some(json!({"project": "fixt01", "items": []})));
    assert_eq!(linked, None, "a link and what it points to are not told");
    assert_eq!(
        not_given, None,
        "a folder the app did not give is not watched"
    );
    assert_eq!(
        given,
        Some(json!({"project": "fixt09", "items": ["a1b2c3"]}))
    );
}

/// A test's own hub started with `FAUSTIAN_TEST_NO_PROJECT_WATCH=1` does not watch: an item
/// written by hand in a project the app gave is not told (as it is in
/// `a_change_to_a_projects_files_is_told_once_with_its_items`), so a test of a page that has
/// not read the file again is not decided by how soon the watch tells it.
#[tokio::test(flavor = "multi_thread")]
async fn a_hub_told_not_to_watch_projects_tells_no_change() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out(&base);
    let items = base.join("repo/.faustian/project/items");
    let root = Root::from_flag(base.join("data"));
    let mut o = opts(&root, &base.join("home"));
    if let Some(p) = o.starter.program.take() {
        o.starter.program = Some(p.env("FAUSTIAN_TEST_NO_PROJECT_WATCH", "1"));
    }
    let c = HubClient::connect(ui(o)).await.unwrap();
    let mut kinds = serde_json::Map::new();
    kinds.insert("kinds".into(), json!(["projects.changed"]));
    let (_, mut events) = c.subscribe(Subscription::events(kinds)).await.unwrap();
    let repo = base.join("repo").to_string_lossy().into_owned();
    c.call_raw("project.list", json!({"folders": [repo]}))
        .await
        .unwrap();
    {
        use std::io::Write as _;
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(items.join("a1b2c3.md"))
            .unwrap();
        f.write_all(b"\n").unwrap();
    }
    let by_hand = told(&mut events, Duration::from_secs(1)).await;
    stop(c, &root).await;
    assert_eq!(by_hand, None, "the hub watched though told not to");
}

/// The front matter lines of `text` whose key is not one of `keys`, and the rest of the file:
/// what a status change must leave as it was.
fn untouched(text: &str, keys: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_front = 0;
    for line in text.split_inclusive('\n') {
        let bare = line.trim_end_matches(['\n', '\r']);
        if in_front < 2 && bare == "---" {
            in_front += 1;
        } else if in_front == 1
            && keys
                .iter()
                .any(|k| bare.strip_prefix(k).is_some_and(|r| r.starts_with(':')))
        {
            continue;
        }
        out.push(line.to_string());
    }
    out
}

const STATUS_LINES: [&str; 3] = ["status", "updated", "rev"];

/// Setting a status through the hub: the file's status, updated and rev lines change and nothing
/// else (CRLF kept, a missing line put where v2 puts it), the log gets one line at its end, the
/// question an item asked is answered, and the snapshot says the new status. The
/// proven window sets them: accepting and dropping are the owner's (vcr45a).
#[tokio::test(flavor = "multi_thread")]
async fn a_status_is_written_in_place_and_logged() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out(&base);
    let items = base.join("repo/.faustian/project/items");
    let read = |id: &str| std::fs::read_to_string(items.join(format!("{id}.md"))).unwrap();
    let log = |id: &str| {
        std::fs::read_to_string(items.join(format!("{id}.log.jsonl"))).unwrap_or_default()
    };
    let before = (read("d4e5f6"), log("d4e5f6"), read("t6v7w8"));
    let runtime_file = base.join("home/.faustian/projects/fixt01/runtime.json");
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let done = c
        .call_raw(
            "item.setStatus",
            json!({"item": "d4e5f6", "status": "done", "comment": "merged"}),
        )
        .await
        .unwrap();
    // CRLF, with no updated line: it goes after created, rev after it.
    let accepted = c
        .call_raw("item.accept", json!({"item": "t6v7w8"}))
        .await
        .unwrap();
    // The item that asked a question.
    let answered = c
        .call_raw(
            "item.drop",
            json!({"item": "m0n1p2", "comment": "not needed"}),
        )
        .await
        .unwrap();
    let snap = c
        .call_raw("project.snapshot", json!({"project": "fixt01"}))
        .await
        .unwrap();
    stop(c, &root).await;

    assert_eq!(done["id"], "d4e5f6");
    assert_eq!((&done["status"], &done["rev"]), (&json!("done"), &json!(6)));
    let after = read("d4e5f6");
    assert_eq!(
        untouched(&after, &STATUS_LINES),
        untouched(&before.0, &STATUS_LINES),
        "only status, updated and rev change"
    );
    assert!(
        after.contains("\nstatus: done\n") && after.contains("\nrev: 6\n"),
        "{after}"
    );
    let added = log("d4e5f6");
    let new_line = added.strip_prefix(&before.1).expect("the log only grows");
    let entry: Value = serde_json::from_str(new_line.trim_end()).unwrap();
    assert_eq!(
        (
            &entry["by"],
            &entry["kind"],
            &entry["from"],
            &entry["to"],
            &entry["comment"]
        ),
        (
            &json!("user"),
            &json!("status"),
            &json!("running"),
            &json!("done"),
            &json!("merged")
        )
    );
    assert!(new_line.ends_with('\n') && new_line.matches('\n').count() == 1);

    assert_eq!(accepted["rev"], 3);
    let crlf = read("t6v7w8");
    assert!(
        !crlf.replace("\r\n", "").contains('\n'),
        "CRLF kept: {crlf:?}"
    );
    assert_eq!(
        untouched(&crlf, &STATUS_LINES),
        untouched(&before.2, &STATUS_LINES)
    );
    assert!(
        crlf.contains("created: 2026-12-24T12:00:00Z\r\nupdated: ")
            && crlf.contains("\r\nrev: 3\r\n---\r\n"),
        "{crlf:?}"
    );

    assert_eq!(answered["status"], "dropped");
    let runtime: Value = serde_json::from_slice(&std::fs::read(&runtime_file).unwrap()).unwrap();
    assert!(runtime["items"]["m0n1p2"]["question"].is_null(), "answered");
    assert_eq!(runtime["items"]["d4e5f6"]["chats"][0]["nickname"], "Worker");

    let status_of = |id: &str| {
        snap["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["id"] == id)
            .unwrap()["status"]
            .clone()
    };
    assert_eq!(
        (
            status_of("d4e5f6"),
            status_of("t6v7w8"),
            status_of("m0n1p2")
        ),
        (json!("done"), json!("accepted"), json!("dropped"))
    );
}

/// What is refused writes nothing: a stale expectRev (CONFLICT, with the item as it is), a
/// reopening without a comment, dropping the goal, a status v2 does not know, an unreadable item.
/// Asked by the proven window, as each decision is the owner's (vcr45a).
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_status_writes_nothing() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out(&base);
    let items = base.join("repo/.faustian/project/items");
    let all = || {
        let mut files: Vec<(String, Vec<u8>)> = std::fs::read_dir(&items)
            .unwrap()
            .map(|e| {
                let p = e.unwrap().path();
                (p.to_string_lossy().into_owned(), std::fs::read(&p).unwrap())
            })
            .collect();
        files.sort();
        files
    };
    let before = all();
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let mut said = Vec::new();
    for (op, args) in [
        (
            "item.setStatus",
            json!({"item": "d4e5f6", "status": "done", "expectRev": 4}),
        ),
        ("item.reopen", json!({"item": "a1b2c3", "comment": "  "})),
        (
            "item.setStatus",
            json!({"item": "a1b2c3", "status": "reopened"}),
        ),
        ("item.drop", json!({"item": "g0al00"})),
        (
            "item.setStatus",
            json!({"item": "a1b2c3", "status": "later"}),
        ),
        ("item.accept", json!({"item": "bad001"})),
    ] {
        match c.call_raw(op, args).await {
            Err(LinkError::Hub {
                code,
                message,
                detail,
                ..
            }) => said.push((code, message, detail)),
            other => panic!("{op}: {other:?}"),
        }
    }
    stop(c, &root).await;
    use faustian_proto::ErrorCode::*;
    let codes: Vec<_> = said.iter().map(|s| (s.0, s.1.as_str())).collect();
    assert_eq!(
        codes,
        vec![
            (Some(Conflict), "changed meanwhile (revision 5, not 4)"),
            (Some(BadArgs), "reopening needs a comment for the agent"),
            (Some(BadArgs), "reopening needs a comment for the agent"),
            (Some(BadArgs), "the project's goal cannot be dropped"),
            (
                Some(BadArgs),
                "status must be one of todo, running, done, toReview, accepted, reopened, dropped"
            ),
            (
                Some(Failed),
                "the file of item bad001 cannot be read (unknown status later); fix it by hand"
            ),
        ]
    );
    let current = &said[0].2.as_ref().unwrap()["current"];
    assert_eq!(
        (&current["id"], &current["rev"]),
        (&json!("d4e5f6"), &json!(5))
    );
    assert!(before == all(), "no file changed");
}

/// Every item of this repository's own plan (a copy in a scratch folder; the real files are only
/// read): a status set on each changes its status, updated and rev lines and not one other byte,
/// keeps its line endings, reads back the same but for those, and only adds to its log.
#[test]
fn a_status_on_each_of_this_plans_items_leaves_every_other_byte() {
    let plan = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.faustian/project");
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    copy(&plan, &base.join("repo/.faustian/project"));
    std::fs::create_dir_all(base.join("home")).unwrap();
    let home = base.join("home");
    let repo = base.join("repo").to_string_lossy().into_owned();
    let items = base.join("repo/.faustian/project/items");
    let mut ids: Vec<String> = std::fs::read_dir(&items)
        .unwrap()
        .filter_map(|e| {
            let n = e.unwrap().file_name().to_string_lossy().into_owned();
            n.strip_suffix(".md").map(String::from)
        })
        .collect();
    ids.sort();
    assert!(
        ids.len() >= 200,
        "this plan's items are there: {}",
        ids.len()
    );
    let args = |v: Value| v.as_object().unwrap().clone();
    let mut changed = 0;
    for id in &ids {
        let file = items.join(format!("{id}.md"));
        let log = items.join(format!("{id}.log.jsonl"));
        let before = std::fs::read_to_string(&file).unwrap();
        let log_before = std::fs::read(&log).unwrap_or_default();
        let read = faustiand::projects::model::read_item(&before, id, "", "");
        let Some(item) = read.item() else { continue };
        let to = if item.status == "running" {
            "todo"
        } else {
            "running"
        };
        faustiand::projects::call(
            "item.setStatus",
            &args(json!({"item": id, "status": to, "folders": [repo]})),
            Some(&home),
            true,
        )
        .unwrap_or_else(|e| panic!("{id}: {}", e.message));
        let after = std::fs::read_to_string(&file).unwrap();
        assert_eq!(
            untouched(&after, &STATUS_LINES),
            untouched(&before, &STATUS_LINES),
            "{id}: only status, updated and rev change"
        );
        let crlf = |t: &str| t.matches("\r\n").count() == t.matches('\n').count();
        assert_eq!(crlf(&after), crlf(&before), "{id}: line endings kept");
        let again = faustiand::projects::model::read_item(&after, id, "", "");
        let again = again.item().unwrap_or_else(|| panic!("{id}: reads back"));
        assert_eq!(
            (again.status.as_str(), again.rev),
            (to, item.rev + 1),
            "{id}"
        );
        let mut a = again.public();
        let mut b = item.public();
        for k in STATUS_LINES {
            a.remove(k);
            b.remove(k);
        }
        assert_eq!(
            a, b,
            "{id}: reads back the same but for status, updated and rev"
        );
        let log_after = std::fs::read(&log).unwrap();
        assert!(
            log_after.starts_with(&log_before),
            "{id}: the log only grows"
        );
        changed += 1;
    }
    assert!(changed >= 200, "{changed} items written");
}

/// The lines an edit of the title and flags changes, with its updated and rev.
const EDIT_LINES: [&str; 4] = ["title", "flags", "updated", "rev"];

/// Editing an item through the app (`item.edit`): the lines it changes and nothing else of the
/// front matter, the body written as v2 writes it, CRLF kept (a missing updated line put where
/// v2 puts it), one log line saying which fields, v2's brief back, and the snapshot says it.
#[tokio::test(flavor = "multi_thread")]
async fn an_edit_is_written_in_place_and_logged() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out(&base);
    let items = base.join("repo/.faustian/project/items");
    let read = |id: &str| std::fs::read_to_string(items.join(format!("{id}.md"))).unwrap();
    let log = |id: &str| {
        std::fs::read_to_string(items.join(format!("{id}.log.jsonl"))).unwrap_or_default()
    };
    let before = (read("t6v7w8"), log("t6v7w8"));
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let edited = c
        .call_raw(
            "item.edit",
            json!({"item": "t6v7w8", "expectRev": 2, "title": " Windows, edited ",
                "flags": ["Win", "Needs Design"], "description": "Written on\nWindows.",
                "criteria": [{"text": "Read the same.", "done": true}, "Written the same."]}),
        )
        .await
        .unwrap();
    let snap = c
        .call_raw("project.snapshot", json!({"project": "fixt01"}))
        .await
        .unwrap();
    stop(c, &root).await;

    assert_eq!(
        edited,
        json!({"project": "fixt01", "id": "t6v7w8", "number": "3.3", "title": "Windows, edited",
            "status": "toReview", "flags": ["win", "needs-design"], "rev": 3})
    );
    let crlf = read("t6v7w8");
    assert!(
        !crlf.replace("\r\n", "").contains('\n'),
        "CRLF kept: {crlf:?}"
    );
    let head = |t: &str| t.split("\r\n---\r\n").next().unwrap().to_string();
    assert_eq!(
        untouched(&head(&crlf), &EDIT_LINES),
        untouched(&head(&before.0), &EDIT_LINES),
        "only title, flags, updated and rev change in the front matter"
    );
    assert!(
        crlf.contains("\r\ntitle: \"Windows, edited\"\r\n")
            && crlf.contains("\r\nflags: [win, needs-design]\r\n")
            && crlf.contains("created: 2026-12-24T12:00:00Z\r\nupdated: ")
            && crlf.ends_with(
                "\r\nrev: 3\r\n---\r\nWritten on\r\nWindows.\r\n\r\n## Acceptance\r\n\r\n\
                 - [x] Read the same.\r\n- [ ] Written the same.\r\n"
            ),
        "{crlf:?}"
    );
    let new_line = log("t6v7w8");
    let new_line = new_line
        .strip_prefix(&before.1)
        .expect("the log only grows");
    let entry: Value = serde_json::from_str(new_line.trim_end()).unwrap();
    assert_eq!(
        (&entry["by"], &entry["kind"], &entry["fields"]),
        (
            &json!("user"),
            &json!("edit"),
            &json!(["title", "description", "criteria", "flags"])
        )
    );
    assert!(new_line.ends_with('\n') && new_line.matches('\n').count() == 1);
    let it = snap["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == "t6v7w8")
        .unwrap();
    assert_eq!(
        (&it["title"], &it["rev"], &it["criteria"][1]["text"]),
        (
            &json!("Windows, edited"),
            &json!(3),
            &json!("Written the same.")
        )
    );
}

/// What is refused writes nothing: a stale expectRev (CONFLICT, with the item as it is), no
/// title, an item waiting for itself, a cycle of dependencies, a dependency on no item, a file
/// that cannot be read (never written over), and any connection but the app's.
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_edit_writes_nothing() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out(&base);
    let items = base.join("repo/.faustian/project/items");
    let all = || {
        let mut files: Vec<(String, Vec<u8>)> = std::fs::read_dir(&items)
            .unwrap()
            .map(|e| {
                let p = e.unwrap().path();
                (p.to_string_lossy().into_owned(), std::fs::read(&p).unwrap())
            })
            .collect();
        files.sort();
        files
    };
    let before = all();
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let mut said = Vec::new();
    for args in [
        json!({"item": "d4e5f6", "title": "stale", "expectRev": 4}),
        json!({"item": "d4e5f6", "title": " \t "}),
        json!({"item": "d4e5f6", "blockedBy": ["a1b2c3", "d4e5f6"]}),
        json!({"item": "a1b2c3", "blockedBy": ["d4e5f6"]}),
        json!({"item": "d4e5f6", "blockedBy": ["nothing here"]}),
        json!({"item": "bad002", "title": "over a broken file"}),
    ] {
        match c.call_raw("item.edit", args.clone()).await {
            Err(LinkError::Hub {
                code,
                message,
                detail,
                ..
            }) => said.push((code, message, detail)),
            other => panic!("{args}: {other:?}"),
        }
    }
    let mut o = opts(&root, &base.join("home"));
    o.link.role = Role::Cli;
    let cli = HubClient::connect(o).await.unwrap();
    let not_app = cli
        .call_raw(
            "item.edit",
            json!({"item": "d4e5f6", "title": "from the CLI"}),
        )
        .await;
    cli.close().await;
    stop(c, &root).await;
    use faustian_proto::ErrorCode::*;
    let codes: Vec<_> = said.iter().map(|s| (s.0, s.1.as_str())).collect();
    assert_eq!(
        codes,
        vec![
            (
                Some(Conflict),
                "changed meanwhile (revision 5, not 4); here is the current text"
            ),
            (Some(BadArgs), "a title is needed"),
            (Some(BadArgs), "an item cannot wait for itself"),
            (Some(BadArgs), "these dependencies would make a cycle"),
            (Some(NotFound), "no item nothing here"),
            (
                Some(Failed),
                "the file of item bad002 cannot be read (title: list is not closed); fix it by hand"
            ),
        ]
    );
    let current = &said[0].2.as_ref().unwrap()["current"];
    assert_eq!(
        (&current["id"], &current["rev"]),
        (&json!("d4e5f6"), &json!(5))
    );
    // A code for the page to say each in its own words.
    let page_codes: Vec<&Value> = said[1..4]
        .iter()
        .map(|s| &s.2.as_ref().unwrap()["code"])
        .collect();
    assert_eq!(
        page_codes,
        [
            &json!("item_title_needed"),
            &json!("item_waits_for_itself"),
            &json!("item_dependency_cycle")
        ]
    );
    match not_app {
        Err(LinkError::Hub { code, detail, .. }) => {
            assert_eq!(code, Some(Refused));
            assert_eq!(detail.unwrap()["code"], "item_edit_ui_only");
        }
        other => panic!("the CLI edits an item: {other:?}"),
    }
    assert!(before == all(), "no file changed");
}

/// Every item of this repository's own plan (a copy; the real files are only read): a title
/// edit changes its title, updated and rev lines and not one other byte, and keeps its line
/// endings; giving its own body back reads back the same body.
#[test]
fn an_edit_on_each_of_this_plans_items_leaves_the_rest() {
    let plan = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.faustian/project");
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    copy(&plan, &base.join("repo/.faustian/project"));
    std::fs::create_dir_all(base.join("home")).unwrap();
    let home = base.join("home");
    let repo = base.join("repo").to_string_lossy().into_owned();
    let items = base.join("repo/.faustian/project/items");
    let mut ids: Vec<String> = std::fs::read_dir(&items)
        .unwrap()
        .filter_map(|e| {
            let n = e.unwrap().file_name().to_string_lossy().into_owned();
            n.strip_suffix(".md").map(String::from)
        })
        .collect();
    ids.sort();
    let args = |v: Value| v.as_object().unwrap().clone();
    let edit = |a: Value| {
        faustiand::projects::call("item.edit", &args(a), Some(&home), true)
            .unwrap_or_else(|e| panic!("{}", e.message))
    };
    let crlf = |t: &str| t.matches("\r\n").count() == t.matches('\n').count();
    let mut changed = 0;
    for id in &ids {
        let file = items.join(format!("{id}.md"));
        let before = std::fs::read_to_string(&file).unwrap();
        let read = faustiand::projects::model::read_item(&before, id, "", "");
        let Some(item) = read.item() else { continue };
        edit(json!({"item": id, "title": format!("{} (edited)", item.title), "folders": [repo]}));
        let after = std::fs::read_to_string(&file).unwrap();
        let lines = ["title", "updated", "rev"];
        assert_eq!(
            untouched(&after, &lines),
            untouched(&before, &lines),
            "{id}: only title, updated and rev change"
        );
        assert_eq!(crlf(&after), crlf(&before), "{id}: line endings kept");
        let criteria: Vec<Value> = item
            .body
            .criteria
            .iter()
            .map(|(text, done)| json!({"text": text, "done": done}))
            .collect();
        edit(json!({"item": id, "description": item.body.description,
            "criteria": criteria, "result": item.body.result, "folders": [repo]}));
        let again = std::fs::read_to_string(&file).unwrap();
        assert_eq!(crlf(&again), crlf(&before), "{id}: line endings kept");
        let again = faustiand::projects::model::read_item(&again, id, "", "");
        let again = again.item().unwrap_or_else(|| panic!("{id}: reads back"));
        assert_eq!(
            (&again.title, again.rev),
            (&format!("{} (edited)", item.title), item.rev + 2),
            "{id}"
        );
        // As v2 keeps them: a criterion at most 1000 UTF-16 units, trimmed.
        let mut want = item.body.clone();
        for (text, _) in &mut want.criteria {
            let cut = faustiand::projects::edit::text(Some(&json!(text)), 1000);
            *text = faustiand::projects::frontmatter::js_trim(&cut).to_string();
        }
        assert_eq!(again.body, want, "{id}: its body reads back the same");
        changed += 1;
    }
    assert!(changed >= 200, "{changed} items written");
}

/// The file as it is on disk when it is written, not as it was read: one broken meanwhile (by
/// hand, or a write half done elsewhere) is refused and never written over, and one changed
/// meanwhile is checked against `expectRev` as it is now.
#[test]
fn a_file_broken_after_it_was_read_is_never_written_over() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out(&base);
    let home = base.join("home");
    let file = base.join("repo/.faustian/project/items/d4e5f6.md");
    let args = |v: Value| v.as_object().unwrap().clone();
    let all = faustiand::projects::Projects::discover(Some(&home), &[]);
    let good = std::fs::read_to_string(&file).unwrap();
    let broken = good.replace("flags: [p1, hub, opus]", "flags: [p1, hub");
    std::fs::write(&file, &broken).unwrap();
    let e = faustiand::projects::edit::call(
        &all,
        "item.edit",
        &args(json!({"item": "d4e5f6", "title": "over a broken file"})),
    )
    .unwrap_err();
    assert_eq!(
        (e.code, e.message.as_str()),
        (
            faustian_proto::ErrorCode::Failed,
            "the file of item d4e5f6 cannot be read (flags: list is not closed); fix it by hand"
        )
    );
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        broken,
        "not written"
    );

    std::fs::write(&file, good.replace("rev: 5", "rev: 6")).unwrap();
    let e = faustiand::projects::edit::call(
        &all,
        "item.edit",
        &args(json!({"item": "d4e5f6", "title": "stale", "expectRev": 5})),
    )
    .unwrap_err();
    assert_eq!(e.code, faustian_proto::ErrorCode::Conflict);
    assert_eq!(e.detail.unwrap()["current"]["rev"], 6);
}

/// Making and deleting through the app: a new item's log says it was made (and a draft), the
/// snapshot has it where it was put; a delete takes the items under it only when asked, their
/// files and logs and runtime entries with them (the others' kept); any connection but the app's
/// is refused.
#[tokio::test(flavor = "multi_thread")]
async fn items_are_made_and_deleted_with_their_logs_and_runtime() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out(&base);
    let items = base.join("repo/.faustian/project/items");
    let runtime_file = base.join("home/.faustian/projects/fixt01/runtime.json");
    let runtime =
        || -> Value { serde_json::from_slice(&std::fs::read(&runtime_file).unwrap()).unwrap() };
    assert!(
        runtime()["items"]["m0n1p2"].is_object(),
        "the fixture has its entry"
    );
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let made = c
        .call_raw(
            "items.create",
            json!({"parent": "d4e5f6", "draft": true,
                "items": [{"title": "New one", "children": [{"title": "Under it"}]}]}),
        )
        .await
        .unwrap();
    let (id, under) = (
        made["items"][0]["id"].as_str().unwrap().to_string(),
        made["items"][0]["children"][0]["id"]
            .as_str()
            .unwrap()
            .to_string(),
    );
    let log: Value = serde_json::from_str(
        std::fs::read_to_string(items.join(format!("{id}.log.jsonl")))
            .unwrap()
            .trim_end(),
    )
    .unwrap();
    let snap = c
        .call_raw("project.snapshot", json!({"project": "fixt01"}))
        .await
        .unwrap();
    let kept = c.call_raw("item.delete", json!({"item": "New one"})).await;
    let deleted = c
        .call_raw(
            "item.delete",
            json!({"item": "New one", "withChildren": true}),
        )
        .await
        .unwrap();
    let asked = c
        .call_raw("item.delete", json!({"item": "m0n1p2"}))
        .await
        .unwrap();
    let mut o = opts(&root, &base.join("home"));
    o.link.role = Role::Cli;
    let cli = HubClient::connect(o).await.unwrap();
    let cli_create = cli
        .call_raw(
            "items.create",
            json!({"items": [{"title": "from the CLI"}]}),
        )
        .await;
    let cli_delete = cli.call_raw("item.delete", json!({"item": "t6v7w8"})).await;
    cli.close().await;
    stop(c, &root).await;

    assert_eq!(
        (
            &log["by"],
            &log["kind"],
            &log["draft"],
            log["at"].is_string()
        ),
        (&json!("user"), &json!("created"), &json!(true), true)
    );
    let in_snap = |x: &str| {
        snap["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["id"] == x)
            .cloned()
            .unwrap_or(Value::Null)
    };
    assert_eq!(
        (
            &in_snap(&id)["parent"],
            &in_snap(&id)["draft"],
            &in_snap(&under)["parent"]
        ),
        (&json!("d4e5f6"), &json!(true), &json!(id))
    );
    match kept {
        Err(LinkError::Hub {
            message, detail, ..
        }) => {
            assert_eq!(
                message,
                "it has 1 items under it; give withChildren to delete them too"
            );
            assert_eq!(
                detail.unwrap(),
                *json!({"code": "item_has_children", "args": {"count": 1}})
                    .as_object()
                    .unwrap()
            );
        }
        other => panic!("deleted with its children unasked: {other:?}"),
    }
    assert_eq!(deleted, json!({"deleted": [id, under]}));
    assert_eq!(asked, json!({"deleted": ["m0n1p2"]}));
    for x in [&id, &under, &"m0n1p2".to_string()] {
        for f in [format!("{x}.md"), format!("{x}.log.jsonl")] {
            assert!(!items.join(&f).exists(), "{f} is deleted");
        }
    }
    let r = runtime();
    assert!(r["items"].get("m0n1p2").is_none(), "its runtime entry goes");
    assert_eq!(
        r["items"]["d4e5f6"]["chats"][0]["nickname"], "Worker",
        "the others stay"
    );
    for (got, code) in [
        (cli_create, "items_create_ui_only"),
        (cli_delete, "item_delete_ui_only"),
    ] {
        match got {
            Err(LinkError::Hub {
                code: c, detail, ..
            }) => {
                assert_eq!(c, Some(faustian_proto::ErrorCode::Refused));
                assert_eq!(detail.unwrap()["code"], code);
            }
            other => panic!("{code}: {other:?}"),
        }
    }
    assert!(items.join("t6v7w8.md").exists(), "the CLI deleted nothing");
}

/// On Windows a folder given as the system reads it (`\\?\C:\…`, as `canonicalize` gives it) is
/// said without that prefix: the item's worktree is made from it, and git takes no such path
/// ("could not create leading directories of '//?/C:/…'").
#[cfg(windows)]
#[test]
fn a_folder_given_as_windows_reads_it_is_said_without_its_prefix() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    copy(&fixture().join("repo"), &base.join("repo"));
    std::fs::create_dir_all(base.join("home")).unwrap();
    let read = std::fs::canonicalize(base.join("repo"))
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert!(read.starts_with(r"\\?\"), "Windows reads it so: {read}");
    let all = faustiand::projects::Projects::discover(
        Some(&base.join("home")),
        std::slice::from_ref(&read),
    );
    let p = all.list.first().expect("the folder's project");
    assert_eq!(p.folder, Path::new(&read[4..]), "said without the prefix");
    assert!(
        !p.dir.to_string_lossy().starts_with(r"\\?\"),
        "{}",
        p.dir.display()
    );
}

/// Moving where two siblings' keys leave no room (written by hand): the siblings are numbered
/// again as v2 numbers them (what v2 gives on the same files: gn, nb, tn), each written whose key
/// changes (CRLF kept), and the move logged. A list of changes logs the keys each gave. A move or
/// a list v2 refuses is refused with a code (`detail {code, args}`), an item not found with
/// `item_unknown {ref}`. Any connection but the app's is refused.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_with_no_room_numbers_the_siblings_again() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out(&base);
    let items = base.join("repo/.faustian/project/items");
    let read = |id: &str| std::fs::read_to_string(items.join(format!("{id}.md"))).unwrap();
    let m = read("m0n1p2").replace("\norder: t\n", "\norder: w\n");
    std::fs::write(items.join("m0n1p2.md"), m).unwrap();
    let log = |id: &str| -> Value {
        let text = std::fs::read_to_string(items.join(format!("{id}.log.jsonl"))).unwrap();
        serde_json::from_str(text.lines().last().unwrap()).unwrap()
    };
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let moved = c
        .call_raw("item.move", json!({"item": "h7j8k9", "after": "m0n1p2"}))
        .await
        .unwrap();
    let updated = c
        .call_raw(
            "items.update",
            json!({"items": [{"item": "t6v7w8", "title": "Windows, again", "size": "s"}]}),
        )
        .await
        .unwrap();
    // The second change names no item: the first stays written, and the refusal says so.
    let half = c
        .call_raw(
            "items.update",
            json!({"items": [{"item": "a1b2c3", "flags": ["half"]}, {"item": "nothing here"}]}),
        )
        .await;
    // Refused with a code for the page to say each in its own words; nothing written.
    let mut refused = Vec::new();
    for (op, args) in [
        ("item.move", json!({"item": "g0al00", "after": "m0n1p2"})),
        ("item.move", json!({"item": "d4e5f6", "parent": "h7j8k9"})),
        ("item.move", json!({"item": "h7j8k9", "before": "a1b2c3"})),
        ("item.move", json!({"item": "h7j8k9", "after": "a1b2c3"})),
        ("items.update", json!({"items": "h7j8k9"})),
        ("items.update", json!({"items": [3]})),
    ] {
        match c.call_raw(op, args).await {
            Err(LinkError::Hub { code, detail, .. }) => {
                let d = Value::Object(detail.unwrap_or_default());
                refused.push((code, json!({"code": d["code"], "args": d["args"]})));
            }
            other => panic!("{op} is not refused: {other:?}"),
        }
    }
    let mut o = opts(&root, &base.join("home"));
    o.link.role = Role::Cli;
    let cli = HubClient::connect(o).await.unwrap();
    let cli_move = cli
        .call_raw("item.move", json!({"item": "h7j8k9", "before": "m0n1p2"}))
        .await;
    let cli_update = cli
        .call_raw(
            "items.update",
            json!({"items": [{"item": "h7j8k9", "size": "L"}]}),
        )
        .await;
    cli.close().await;
    stop(c, &root).await;

    assert_eq!(
        (&moved["number"], &moved["rev"]),
        (&json!("3.2"), &json!(2))
    );
    let key = |id: &str| {
        let t = read(id);
        let order = t
            .lines()
            .find_map(|l| l.strip_prefix("order: "))
            .unwrap()
            .to_string();
        let rev = t
            .lines()
            .find_map(|l| l.strip_prefix("rev: "))
            .unwrap()
            .to_string();
        (order.trim_end().to_string(), rev.trim_end().to_string())
    };
    assert_eq!(
        (key("m0n1p2"), key("h7j8k9")),
        (
            ("gn".to_string(), "5".to_string()),
            ("nb".to_string(), "2".to_string())
        )
    );
    // t6v7w8 renumbered (tn, rev 3), then updated (rev 4).
    assert_eq!(key("t6v7w8"), ("tn".to_string(), "4".to_string()));
    let crlf = read("t6v7w8");
    assert!(
        !crlf.replace("\r\n", "").contains('\n'),
        "CRLF kept: {crlf:?}"
    );
    assert!(
        crlf.contains("\r\ntitle: \"Windows, again\"\r\n") && crlf.contains("\r\nsize: S\r\n"),
        "{crlf:?}"
    );
    let l = log("h7j8k9");
    assert_eq!(
        (&l["by"], &l["kind"], &l["from"], &l["to"]),
        (
            &json!("user"),
            &json!("move"),
            &json!("d4e5f6"),
            &json!("d4e5f6")
        )
    );
    assert_eq!(updated["items"][0]["title"], "Windows, again");
    let l = log("t6v7w8");
    assert_eq!(
        (&l["kind"], &l["fields"]),
        (&json!("edit"), &json!(["title", "size"]))
    );
    for (got, code) in [
        (cli_move, "item_move_ui_only"),
        (cli_update, "items_update_ui_only"),
    ] {
        match got {
            Err(LinkError::Hub {
                code: c, detail, ..
            }) => {
                assert_eq!(c, Some(faustian_proto::ErrorCode::Refused));
                assert_eq!(detail.unwrap()["code"], code);
            }
            other => panic!("{code}: {other:?}"),
        }
    }
    assert_eq!(key("h7j8k9").0, "nb", "the CLI moved nothing");
    match half {
        Err(LinkError::Hub {
            code,
            message,
            detail,
            ..
        }) => {
            let d = detail.unwrap();
            assert_eq!(
                (code, message.as_str(), &d["what"]),
                (
                    Some(faustian_proto::ErrorCode::NotFound),
                    "no item nothing here",
                    &json!("item")
                )
            );
            assert_eq!(
                (&d["written"][0]["id"], &d["written"][0]["flags"]),
                (&json!("a1b2c3"), &json!(["half"]))
            );
            assert_eq!(
                (d.get("code"), d.get("args")),
                (
                    Some(&json!("item_unknown")),
                    Some(&json!({"ref": "nothing here"}))
                )
            );
        }
        other => panic!("a half-done list is not refused: {other:?}"),
    }
    assert!(
        read("a1b2c3").contains("\nflags: [half]\n"),
        "the first change is written"
    );
    let bad = Some(faustian_proto::ErrorCode::BadArgs);
    let coded = |code: &str, args: Value| (bad, json!({"code": code, "args": args}));
    assert_eq!(
        refused,
        [
            coded("item_goal_kept", json!({})),
            coded("item_under_itself", json!({})),
            coded("item_not_sibling", json!({"side": "before"})),
            coded("item_not_sibling", json!({"side": "after"})),
            coded("items_not_a_list", json!({})),
            coded("item_not_an_object", json!({})),
        ]
    );
}

/// A reopened item's comment goes to its agent, as v2 delivers it: `item.reopen` (trimmed) and
/// `item.setStatus` to reopened send it to the item's last worker chat as the user's message, a
/// closed chat opened again for it, and the answer says where. Another status sends nothing; an
/// item with no worker chat has no one to tell (`sent: null`); a comment that cannot be sent
/// (no account to take the session up with) says why, the status written all the same. The
/// item's prompt and each comment say Faustian sent them, with v2's labels.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_reopened_items_comment_goes_to_its_agent() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let repo = in_git(&base);
    let items = repo.join(".faustian/project/items");
    let status_of = |id: &str| {
        let t = std::fs::read_to_string(items.join(format!("{id}.md"))).unwrap();
        t.lines()
            .find_map(|l| l.strip_prefix("status: "))
            .unwrap()
            .trim_end()
            .to_string()
    };
    let runtime_file = base.join("home/.faustian/projects/fixt01/runtime.json");
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let started = c
        .call_raw("item.start", json!({"item": "m0n1p2", "account": "claude"}))
        .await
        .unwrap();
    let chat = started["chat"].as_str().unwrap().to_string();
    let (snap, mut events) = c.subscribe_chat(&chat).await.unwrap();
    answered(&snap, &mut events, "echo: You are working on item 3.2").await;
    let open = c
        .call_raw(
            "item.reopen",
            json!({"item": "m0n1p2", "comment": "  Show the error under the field.  "}),
        )
        .await
        .unwrap();
    answered(&snap, &mut events, "echo: Show the error under the field.").await;
    c.call_raw("chat.close", json!({"chat": chat}))
        .await
        .unwrap();
    let closed = c
        .call_raw(
            "item.setStatus",
            json!({"item": "m0n1p2", "status": "reopened", "comment": "Again, please."}),
        )
        .await
        .unwrap();
    let (snap, mut events) = c.subscribe_chat(&chat).await.unwrap();
    answered(&snap, &mut events, "echo: Again, please.").await;
    let done = c
        .call_raw(
            "item.setStatus",
            json!({"item": "m0n1p2", "status": "done"}),
        )
        .await
        .unwrap();
    let no_chat = c
        .call_raw(
            "item.reopen",
            json!({"item": "a1b2c3", "comment": "Look again."}),
        )
        .await
        .unwrap();
    // A row with a session to take up but no account to take it up with.
    let mut r: Value = serde_json::from_slice(&std::fs::read(&runtime_file).unwrap()).unwrap();
    r["items"]["t6v7w8"] = json!({"chats": [{"role": "worker", "sessionId": "s-gone",
        "chat": "hub:999", "started": 1}]});
    std::fs::write(&runtime_file, serde_json::to_string_pretty(&r).unwrap()).unwrap();
    let unsent = c
        .call_raw(
            "item.reopen",
            json!({"item": "t6v7w8", "comment": "Fix it."}),
        )
        .await
        .unwrap();
    // Faustian's messages say so, with v2's labels: the item's prompt `▣ <number> <title>`, a
    // review sent back `Review → <the chat's nickname>`. The user wrote none of them.
    let (snap, _events) = c.subscribe_chat(&chat).await.unwrap();
    let said: Vec<(String, Value)> = snap["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "user")
        .map(|i| (i["text"].as_str().unwrap().to_string(), i["label"].clone()))
        .collect();
    let review = json!(format!(
        "Review → {}",
        started["nickname"].as_str().unwrap()
    ));
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(said[0].0.starts_with("You are working on item 3.2"));
    assert_eq!(said[0].1, started["label"], "{said:?}");
    assert!(started["label"].as_str().unwrap().starts_with("▣ 3.2 "));
    assert_eq!(
        said[1..],
        [
            (
                "Show the error under the field.".to_string(),
                review.clone()
            ),
            ("Again, please.".to_string(), review)
        ]
    );
    stop(c, &root).await;

    assert_eq!(
        (&open["status"], &open["sent"]),
        (
            &json!("reopened"),
            &json!({"chat": chat, "resumed": "open"})
        )
    );
    assert_eq!(closed["sent"], json!({"chat": chat, "resumed": "reopened"}));
    assert!(done.get("sent").is_none(), "done tells no one: {done}");
    assert_eq!(
        (&no_chat["status"], &no_chat["sent"], no_chat.get("notSent")),
        (&json!("reopened"), &Value::Null, None)
    );
    assert_eq!(status_of("a1b2c3"), "reopened");
    assert_eq!(unsent["sent"], Value::Null);
    assert_eq!(unsent["notSent"]["detail"]["code"], "account_missing");
    assert_eq!(status_of("t6v7w8"), "reopened", "written all the same");
}

/// An accepted item says so in its agent's chat, as v2's notice does: `accepted: <title>`
/// (`item_accepted {title}`) in its last worker chat while that is open, said to no agent. A
/// closed chat gets nothing, nor does an item with no chat; each is accepted all the same.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn an_accepted_item_says_so_in_its_agents_chat() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let _repo = in_git(&base);
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let started = c
        .call_raw("item.start", json!({"item": "m0n1p2", "account": "claude"}))
        .await
        .unwrap();
    let chat = started["chat"].as_str().unwrap().to_string();
    let (snap, mut events) = c.subscribe_chat(&chat).await.unwrap();
    answered(&snap, &mut events, "echo: You are working on item 3.2").await;
    let accepted = c
        .call_raw("item.accept", json!({"item": "m0n1p2"}))
        .await
        .unwrap();
    let notices = |snap: &Value| -> Vec<Value> {
        snap["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|i| i["kind"] == "notice" && i["code"] == "item_accepted")
            .map(|i| json!({"text": i["text"], "args": i["args"]}))
            .collect()
    };
    let (snap, _) = c.subscribe_chat(&chat).await.unwrap();
    let said = notices(&snap);
    // Closed, and accepted again: nothing more.
    c.call_raw("chat.close", json!({"chat": chat}))
        .await
        .unwrap();
    c.call_raw(
        "item.setStatus",
        json!({"item": "m0n1p2", "status": "toReview"}),
    )
    .await
    .unwrap();
    let again = c
        .call_raw("item.accept", json!({"item": "m0n1p2"}))
        .await
        .unwrap();
    let no_chat = c
        .call_raw("item.accept", json!({"item": "a1b2c3"}))
        .await
        .unwrap();
    let (snap, _) = c.subscribe_chat(&chat).await.unwrap();
    let after = notices(&snap);
    stop(c, &root).await;

    let title = accepted["title"].as_str().unwrap();
    assert_eq!(
        said,
        [json!({"text": format!("accepted: {title}"), "args": {"title": title}})]
    );
    assert_eq!(after, said, "a closed chat gets nothing");
    assert_eq!(
        (&accepted["status"], &again["status"], &no_chat["status"]),
        (&json!("accepted"), &json!("accepted"), &json!("accepted"))
    );
}

/// The context a worker starts with is v2's, word for word, on the inputs of
/// prompts-cases.json (v2-golden.js writes what v2 says in prompts.json): v2's own context test's
/// (12,000 at most; the item, its numbered criteria, the branch and the protocol always there;
/// ancestors and results cut from the middle), one with no branch, criteria or description and
/// Turkish words, one whose limit leaves the middle little room, and one whose limit cuts the end.
#[test]
fn a_workers_context_is_what_v2_gives_it() {
    use faustiand::projects::prompt::{Named, Worker, worker};
    fn as_named(n: &[String; 5]) -> Named<'_> {
        Named {
            number: &n[0],
            title: &n[1],
            status: &n[2],
            description: &n[3],
            result: &n[4],
        }
    }
    let cases: Vec<Value> =
        serde_json::from_slice(&std::fs::read(fixture().join("prompts.json")).unwrap()).unwrap();
    // A worker's: the inputs with no kind.
    let cases: Vec<Value> = cases
        .into_iter()
        .filter(|c| c["input"].get("kind").is_none())
        .collect();
    assert_eq!(cases.len(), 4, "the contexts are there");
    let s = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    let mut texts = Vec::new();
    for case in &cases {
        let c = &case["input"];
        // Owned strings first: Worker borrows them.
        let named =
            |v: &Value| ["number", "title", "status", "description", "result"].map(|k| s(v, k));
        let list =
            |k: &str| -> Vec<[String; 5]> { c[k].as_array().unwrap().iter().map(named).collect() };
        let (item, ancestors, deps, siblings) = (
            named(&c["item"]),
            list("ancestors"),
            list("deps"),
            list("siblings"),
        );
        let criteria: Vec<String> = c["item"]["criteria"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| s(x, "text"))
            .collect();
        let number = s(c, "number");
        let w = Worker {
            project_title: c["project"]["title"].as_str().unwrap(),
            item: Named {
                number: &number,
                ..as_named(&item)
            },
            criteria: criteria.iter().map(String::as_str).collect(),
            ancestors: ancestors.iter().map(as_named).collect(),
            deps: deps.iter().map(as_named).collect(),
            siblings: siblings.iter().map(as_named).collect(),
            branch: c["branch"].as_str().unwrap(),
            worktree: c["worktree"].as_str().unwrap(),
            limit: c["limit"].as_u64().unwrap() as usize,
        };
        let got = worker(&w);
        let want = case["text"].as_str().unwrap();
        assert!(
            got == want,
            "limit {}: v3 says\n{got}\n\nv2 says\n{want}",
            w.limit
        );
        texts.push(got);
    }
    // v2's own checks on its context test's input.
    let p = &texts[0];
    assert!(p.encode_utf16().count() <= 12000);
    for part in [
        "1. one",
        "2. two",
        "faustian/login-x",
        "ITEM: done:",
        ".faustian/project/",
    ] {
        assert!(p.contains(part), "{part} always fits");
    }
    for part in ["[…]", "Web", "Header"] {
        assert!(p.contains(part), "cut from the middle: {part}");
    }
}

/// v2's watcher checks, through the hub: a title edited by hand is told and read without a
/// reload; a file broken by hand is told and read as an error, and a write to it is refused with
/// the file left as it is; a file deleted by hand is told and leaves the tree; an op applies to
/// what is on disk now, a hand edit made just before it kept. The snapshot's `seq` grows with
/// each change as v2 counts them.
#[tokio::test(flavor = "multi_thread")]
async fn files_changed_by_hand_are_read_as_v2_reads_them() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out(&base);
    let items = base.join("repo/.faustian/project/items");
    let file = |id: &str| items.join(format!("{id}.md"));
    let read = |id: &str| std::fs::read_to_string(file(id)).unwrap();
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let mut kinds = serde_json::Map::new();
    kinds.insert("kinds".into(), json!(["projects.changed"]));
    let (_, mut events) = c.subscribe(Subscription::events(kinds)).await.unwrap();
    c.call_raw("project.list", json!({"folders": [base.join("repo")]}))
        .await
        .unwrap();
    let wait = Duration::from_secs(10);
    let snapshot = async || {
        c.call_raw("project.snapshot", json!({"project": "fixt01"}))
            .await
            .unwrap()
    };
    let in_snapshot = |s: &Value, id: &str| -> Option<Value> {
        s["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["id"] == id)
            .cloned()
    };

    // A hand edit.
    std::fs::write(
        file("r9s8t7"),
        read("r9s8t7").replace("title: \"Accepted leaf\"", "title: \"Accepted by hand\""),
    )
    .unwrap();
    let edited = told(&mut events, wait).await;
    let first = snapshot().await;
    let edited_now = in_snapshot(&first, "r9s8t7").unwrap();
    let mut seqs = vec![first["seq"].clone(), snapshot().await["seq"].clone()];

    // A broken file.
    let broken = "---\ntitle: [broken\n---\n";
    std::fs::write(file("h7j8k9"), broken).unwrap();
    let broke = told(&mut events, wait).await;
    let now = snapshot().await;
    seqs.push(now["seq"].clone());
    let broken_now = in_snapshot(&now, "h7j8k9").unwrap();
    let write = c
        .call_raw(
            "item.setStatus",
            json!({"item": "h7j8k9", "status": "running"}),
        )
        .await;

    // A deleted file.
    std::fs::remove_file(file("q3r4s5")).unwrap();
    let deleted = told(&mut events, wait).await;
    let now = snapshot().await;
    seqs.push(now["seq"].clone());
    let deleted_now = in_snapshot(&now, "q3r4s5");

    // An op right after a hand edit.
    std::fs::write(
        file("m0n1p2"),
        read("m0n1p2").replace("title: \"Write the status\"", "title: \"Written by hand\""),
    )
    .unwrap();
    c.call_raw("item.edit", json!({"item": "m0n1p2", "flags": ["risky"]}))
        .await
        .unwrap();
    let after_op = read("m0n1p2");
    seqs.push(snapshot().await["seq"].clone());
    stop(c, &root).await;

    assert_eq!(
        edited,
        Some(json!({"project": "fixt01", "items": ["r9s8t7"]}))
    );
    assert_eq!(edited_now["title"], "Accepted by hand");
    assert_eq!(
        broke,
        Some(json!({"project": "fixt01", "items": ["h7j8k9"]}))
    );
    assert!(broken_now["error"].is_string(), "{broken_now}");
    assert!(write.is_err(), "a broken file is not written: {write:?}");
    assert_eq!(read("h7j8k9"), broken, "a broken file is never overwritten");
    assert_eq!(
        deleted,
        Some(json!({"project": "fixt01", "items": ["q3r4s5"]}))
    );
    assert_eq!(deleted_now, None, "a deleted file leaves the tree");
    assert!(
        after_op.contains("\ntitle: \"Written by hand\"\n")
            && after_op.contains("\nflags: [risky]\n"),
        "{after_op}"
    );
    // The snapshot's seq, as v2 counts: 1 when first read (project.list), one more for each
    // change by hand found, none for a read or a refused write, and for the last, the hand edit
    // found before the op and the op's own write.
    assert_eq!(seqs, [json!(2), json!(2), json!(3), json!(4), json!(6)]);
}

/// A planner's drafts as v2 takes them: accepted (todo, the next `rev`, no `draft` line),
/// discarded with everything under them (files, logs, runtime entries), each logged once on the
/// item; the draft's versions kept beside the runtime file, the same one not twice, and kept
/// when the draft itself is discarded (v2 deletes no versions file); and a planner's or
/// reviewer's chat started with v2's first message and label, a done item going to toReview
/// when its review starts.
#[tokio::test(flavor = "multi_thread")]
async fn a_plan_is_accepted_discarded_and_kept_as_v2_does_it() {
    answers_as_v2(&fixture().join("plan"), 22).await;
    // Only the app takes a plan, for now: the CLI is refused each op, and nothing is written.
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out_set(&fixture().join("plan"), &base);
    let items = base.join("repo/.faustian/project/items");
    let before = std::fs::read(items.join("pe0001.md")).unwrap();
    let root = Root::from_flag(base.join("data"));
    let mut o = opts(&root, &base.join("home"));
    o.link.role = Role::Cli;
    let cli = HubClient::connect(o).await.unwrap();
    for op in [
        "plan.accept",
        "plan.discard",
        "plan.versions",
        "plan.saveVersion",
        "plan.dropVersion",
        "plan.start",
        "review.start",
    ] {
        let args = json!({"item": "pb0001", "items": [{"title": "x"}]});
        match cli.call_raw(op, args).await {
            Err(LinkError::Hub { code, detail, .. }) => {
                assert_eq!(code, Some(faustian_proto::ErrorCode::Refused), "{op}");
                let want = format!("{}_ui_only", op.replace('.', "_"));
                assert_eq!(detail.unwrap()["code"], json!(want));
            }
            other => panic!("the CLI took {op}: {other:?}"),
        }
    }
    stop(cli, &root).await;
    assert_eq!(std::fs::read(items.join("pe0001.md")).unwrap(), before);
    assert!(
        items.join("pd0001.md").exists(),
        "the CLI discarded nothing"
    );
    assert!(!base.join("home/.faustian/projects/plid01/plans").exists());
}

/// A chat's agent makes and changes items as v2 lets it (agent/: a worker, a planner and a
/// reviewer, each bound to its item by its runtime row, and a chat no row names): under its own
/// item only, with no owner and made by `agent` (a planner's by `planner`, and drafts), its name
/// in the logs; a worker only adds to its own item's description and proposes its criteria (its
/// log says them, the file keeps its own), a planner changes only its drafts, a reviewer only
/// its item's flags; more than 50 in one call refused; each refusal in v2's words, and the same
/// files after it.
#[tokio::test(flavor = "multi_thread")]
async fn an_agent_makes_and_changes_items_as_v2_lets_it() {
    answers_as_v2(&fixture().join("agent"), 19).await;
}

/// The `ITEM:` lines an item's agent ends its reply with, as v2's window takes them at the end
/// of its turn (lines/: the agent/ fixture's worker, planner and reviewer, and a chat no row
/// names): only the closing lines, each an operation on the chat's own item made as its agent
/// (`done` to review with its result, `review` with its note, `ask` the item's question,
/// `flag`), judged by its role (a reviewer's done refused, in v2's words, and logged); a
/// planner's and an unbound chat's lines do nothing; a malformed line is said; a reopened item
/// running again once its agent answered. A planner's `faustian-items` block makes its item's
/// draft: the items it had made that are no drafts (accepted, running, done) stay as they were,
/// and the user's item under a draft moves up (v3's). The same notices, files, logs and runtime
/// as v2's.
#[tokio::test(flavor = "multi_thread")]
async fn an_items_agent_acts_with_its_replys_item_lines_as_v2_reads_them() {
    answers_as_v2(&fixture().join("lines"), 29).await;
}

/// A hub whose cards wait `seconds` for the user's answer.
#[cfg(unix)]
fn asks_for(mut o: HubOpts, seconds: u64) -> HubOpts {
    o.starter.program = o
        .starter
        .program
        .map(|p| p.env("FAUSTIAN_REACH_ASK_SECONDS", seconds.to_string()));
    o
}

/// What the agent of `chat` answers to `text` (sent to it), once its chat is idle again.
#[cfg(unix)]
async fn agent_says(c: &HubClient, chat: &str, text: &str) -> String {
    c.call_raw("chat.send", json!({"chat": chat, "text": text}))
        .await
        .unwrap();
    agent_answers(c, chat, text).await
}

/// What the agent of `chat` answers to `text`, sent to it already, once its chat is idle again.
#[cfg(unix)]
async fn agent_answers(c: &HubClient, chat: &str, text: &str) -> String {
    let echo = format!("echo: {text}");
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat, "tail": 50}))
                .await
                .unwrap();
            let found = p["items"].as_array().unwrap().iter().rev().find_map(|i| {
                i["text"]
                    .as_str()
                    .filter(|t| i["kind"] == "agent" && t.starts_with(&echo))
                    .map(str::to_string)
            });
            if let (true, Some(said)) = (p["meta"]["state"] == "idle", found) {
                return said;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{chat} did not answer {text:?}"))
}

/// `create_items` and `update_items`, the team tools of a chat's agent, as its item lets it: the
/// chat `item.start` bound to its item makes items under it (no owner, made by `agent`, its
/// name in their logs); a team chat no item's runtime names is refused (`items_not_allowed`)
/// and writes nothing. Its item settings (`tool`, `model`, `effort`, `mode`, `account`,
/// `reviewModel`, `reviewAccount`) are not read in either and never written. A list of changes
/// with one the agent may not make writes none of them (v2 wrote those before it); a chat's
/// items past 200, and more than 50 in one call, are refused when the user does not answer the
/// card asking (`items_chat_limit`, `items_call_limit`, v2's words), with nothing made.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn an_items_chat_makes_items_with_the_team_tools_as_its_item_lets_it() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let repo = in_git(&base);
    let items = repo.join(".faustian/project/items");
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(asks_for(opts(&root, &base.join("home")), 1)))
        .await
        .unwrap();
    let started = c
        .call_raw("item.start", json!({"item": "m0n1p2", "account": "claude"}))
        .await
        .unwrap();
    let worker = started["chat"].as_str().unwrap().to_string();
    let free_folder = base.join("free");
    std::fs::create_dir_all(&free_folder).unwrap();
    let free = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": free_folder.to_string_lossy(),
                "prompt": "hello", "team": true}),
        )
        .await
        .unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_string();
    let call = |tool: &str, args: Value| format!("team-call {tool} {args}");
    let count = || {
        std::fs::read_dir(&items)
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .path()
                    .extension()
                    .is_some_and(|x| x == "md")
            })
            .count()
    };
    let at_first = count();
    let before = files(&items);
    let refused_free = agent_says(
        &c,
        &free,
        &call("create_items", json!({"items": [{"title": "Not mine"}]})),
    )
    .await;
    let after_free = files(&items);
    let made = agent_says(
        &c,
        &worker,
        &call(
            "create_items",
            json!({"items": [{"title": "From the agent", "tool": "deepseek", "model": "opus",
                "effort": "max", "mode": "bypassPermissions", "account": "other",
                "reviewModel": "haiku", "reviewAccount": "other"}]}),
        ),
    )
    .await;
    let noted = agent_says(
        &c,
        &worker,
        &call(
            "update_items",
            json!({"items": [{"item": "m0n1p2", "appendDescription": "Noted by the agent.",
                "tool": "deepseek", "model": "opus", "effort": "max",
                "mode": "bypassPermissions", "account": "other",
                "reviewModel": "haiku", "reviewAccount": "other"}]}),
        ),
    )
    .await;
    let mine = (
        std::fs::read_to_string(items.join("m0n1p2.md")).unwrap(),
        std::fs::read_to_string(items.join("m0n1p2.log.jsonl")).unwrap(),
    );
    let refused_list = agent_says(
        &c,
        &worker,
        &call(
            "update_items",
            json!({"items": [{"item": "m0n1p2", "flags": ["ok"]},
                {"item": "m0n1p2", "title": "Not its to rename"}]}),
        ),
    )
    .await;
    let mine_after = (
        std::fs::read_to_string(items.join("m0n1p2.md")).unwrap(),
        std::fs::read_to_string(items.join("m0n1p2.log.jsonl")).unwrap(),
    );
    let fifty = |n: &str| json!({"items": (0..50).map(|i| json!({"title": format!("{n} {i}")})).collect::<Vec<_>>()});
    for n in ["One", "Two", "Three"] {
        let said = agent_says(&c, &worker, &call("create_items", fifty(n))).await;
        assert!(said.contains("[team create_items: "), "{n}: {said}");
    }
    let made_then = count();
    let past_chat = agent_says(&c, &worker, &call("create_items", fifty("Four"))).await;
    let many = json!({"items": (0..51).map(|i| json!({"item": "m0n1p2", "flags": [format!("f{i}")]})).collect::<Vec<_>>()});
    let past_call = agent_says(&c, &worker, &call("update_items", many)).await;
    let made_after = count();
    let mine_last = std::fs::read_to_string(items.join("m0n1p2.md")).unwrap();
    stop(c, &root).await;

    assert!(
        refused_free.contains(
            "[team create_items refused: items_not_allowed: not allowed: an agent creates items \
             only under its own item]"
        ),
        "{refused_free}"
    );
    assert_eq!(after_free, before, "a free agent wrote nothing");
    let key = "[team create_items: ";
    let at = made.find(key).unwrap_or_else(|| panic!("{made}"));
    let answer: Value = serde_json::Deserializer::from_str(&made[at + key.len()..])
        .into_iter::<Value>()
        .next()
        .unwrap()
        .unwrap();
    let id = answer["items"][0]["id"].as_str().unwrap();
    let text = std::fs::read_to_string(items.join(format!("{id}.md"))).unwrap();
    for line in [
        "parent: m0n1p2",
        "createdBy: agent",
        "title: From the agent",
    ] {
        assert!(text.lines().any(|l| l == line), "{line}: {text}");
    }
    assert!(!text.lines().any(|l| l.starts_with("owner:")), "{text}");
    // An agent never sets an item's agent settings (`item.set` is the user's): the keys
    // are not read, as v2 read none it did not know, and no line of them is written.
    let settings = [
        "tool:",
        "model:",
        "effort:",
        "mode:",
        "account:",
        "reviewModel:",
        "reviewAccount:",
    ];
    for (name, text) in [("made", &text), ("its own", &mine.0)] {
        assert!(
            !text
                .lines()
                .any(|l| settings.iter().any(|k| l.starts_with(k))),
            "{name}: {text}"
        );
    }
    assert!(noted.contains("[team update_items: "), "{noted}");
    assert!(mine.0.contains("Noted by the agent."), "{}", mine.0);
    let log = std::fs::read_to_string(items.join(format!("{id}.log.jsonl"))).unwrap();
    let nickname = started["nickname"].as_str().unwrap();
    let first: Value = serde_json::from_str(log.lines().next().unwrap()).unwrap();
    assert_eq!(
        (&first["by"], &first["kind"]),
        (&json!(format!("agent {nickname}")), &json!("created")),
        "{log}"
    );
    assert!(
        refused_list.contains(
            "[team update_items refused: items_not_allowed: not allowed: an agent may only add \
             to its own item's description]"
        ),
        "{refused_list}"
    );
    assert_eq!(
        mine_after, mine,
        "the flags allowed first were not written either"
    );
    assert_eq!(
        made_then,
        at_first + 151,
        "its first item and three fifties"
    );
    assert!(
        past_chat.contains(
            "[team create_items refused: items_chat_limit: more than 200 items in this chat, and \
             the user did not allow more]"
        ),
        "{past_chat}"
    );
    assert!(
        past_call.contains(
            "[team update_items refused: items_call_limit: more than 50 items in one call, and \
             the user did not allow it]"
        ),
        "{past_call}"
    );
    assert_eq!(made_after, made_then, "nothing made past the limits");
    assert_eq!(mine_last, mine.0, "nothing changed past the limits");
}

/// The open `more_items` card in `chat`, once it is there, and the chat's state then.
#[cfg(unix)]
async fn more_card(c: &HubClient, chat: &str) -> (Value, Value) {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat, "tail": 50}))
                .await
                .unwrap();
            let card = p["items"].as_array().unwrap().iter().rev().find(|i| {
                i["kind"] == "permission" && i["code"] == "more_items" && i["state"] == "open"
            });
            if let Some(card) = card {
                return (card.clone(), p["meta"]["state"].clone());
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no more_items card in {chat}"))
}

/// A hub, an item started in a git repository, and its worker chat with its nickname: for the
/// tests of the items limits the registry holds.
#[cfg(unix)]
async fn limits_hub(base: &Path) -> (HubClient, Root, String, String) {
    in_git(base);
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(asks_for(opts(&root, &base.join("home")), 5)))
        .await
        .unwrap();
    let started = c
        .call_raw("item.start", json!({"item": "m0n1p2", "account": "claude"}))
        .await
        .unwrap();
    let chat = started["chat"].as_str().unwrap().to_string();
    let nickname = started["nickname"].as_str().unwrap().to_string();
    (c, root, chat, nickname)
}

/// An agent's team-tools call making `k` items titled `n 0`, `n 1`, ….
#[cfg(unix)]
fn items_batch(n: &str, k: usize) -> String {
    format!(
        "team-call create_items {}",
        json!({"items": (0..k).map(|i| json!({"title": format!("{n} {i}")})).collect::<Vec<_>>()})
    )
}

/// The registry's `projects.maxPerCall` (v2's `MAX_PER_CALL`, 50) as the user set it: 3, and a
/// call of 3 goes while one of 4 asks with a card saying that limit (`most: 3`), its refusal
/// naming it too; set back, a call of 4 goes. Read at each call, with no restart.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn the_items_one_call_may_make_are_the_registrys() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let (c, root, chat, nickname) = limits_hub(&base).await;
    c.call_raw(
        "limits.set",
        json!({"key": "projects.maxPerCall", "value": 3}),
    )
    .await
    .unwrap();
    let said = agent_says(&c, &chat, &items_batch("Three", 3)).await;
    assert!(said.contains("[team create_items: "), "{said}");
    let four = items_batch("Four", 4);
    c.call_raw("chat.send", json!({"chat": chat, "text": four}))
        .await
        .unwrap();
    let (card, _) = more_card(&c, &chat).await;
    assert_eq!(
        card["args"],
        json!({"what": "call", "count": 4, "most": 3, "fromName": nickname})
    );
    c.call_raw(
        "permission.answer",
        json!({"chat": chat, "item": card["id"], "option": "reject"}),
    )
    .await
    .unwrap();
    let denied = agent_answers(&c, &chat, &four).await;
    assert!(
        denied.contains("items_call_limit")
            && denied.contains("more than 3 items in one call, and the user did not allow it"),
        "{denied}"
    );
    c.call_raw("limits.reset", json!({"key": "projects.maxPerCall"}))
        .await
        .unwrap();
    let said = agent_says(&c, &chat, &items_batch("Again", 4)).await;
    assert!(said.contains("[team create_items: "), "{said}");
    stop(c, &root).await;
}

/// The registry's `projects.maxPerChat` (v2's `MAX_PER_CHAT`, 200) as the user set it: 10, and
/// ten items made in the chat go while the eleventh asks with a card saying that limit
/// (`most: 10`), its refusal naming it too.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn the_items_one_chat_may_make_are_the_registrys() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let (c, root, chat, nickname) = limits_hub(&base).await;
    c.call_raw(
        "limits.set",
        json!({"key": "projects.maxPerChat", "value": 10}),
    )
    .await
    .unwrap();
    let said = agent_says(&c, &chat, &items_batch("Ten", 10)).await;
    assert!(said.contains("[team create_items: "), "{said}");
    let one = items_batch("Eleventh", 1);
    c.call_raw("chat.send", json!({"chat": chat, "text": one}))
        .await
        .unwrap();
    let (card, _) = more_card(&c, &chat).await;
    assert_eq!(
        card["args"],
        json!({"what": "chat", "count": 11, "most": 10, "fromName": nickname})
    );
    c.call_raw(
        "permission.answer",
        json!({"chat": chat, "item": card["id"], "option": "reject"}),
    )
    .await
    .unwrap();
    let denied = agent_answers(&c, &chat, &one).await;
    assert!(
        denied.contains("items_chat_limit")
            && denied.contains("more than 10 items in this chat, and the user did not allow more"),
        "{denied}"
    );
    stop(c, &root).await;
}

/// The registry's `projects.versionsKept` (v2's `MAX_VERSIONS`, 30) as the user set it: 5, and
/// of six versions saved the last five are kept, the first gone.
#[tokio::test(flavor = "multi_thread")]
async fn the_draft_versions_kept_are_the_registrys() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out_set(&fixture().join("plan"), &base);
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    c.call_raw(
        "limits.set",
        json!({"key": "projects.versionsKept", "value": 5}),
    )
    .await
    .unwrap();
    let mut kept = Value::Null;
    for i in 0..6 {
        let r = c
            .call_raw(
                "plan.saveVersion",
                json!({"item": "pb0001", "items": [{"title": format!("Version {i}")}]}),
            )
            .await
            .unwrap();
        kept = r["versions"].clone();
    }
    let titles: Vec<&str> = kept
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["items"][0]["title"].as_str().unwrap())
        .collect();
    assert_eq!(
        titles,
        [
            "Version 1",
            "Version 2",
            "Version 3",
            "Version 4",
            "Version 5"
        ]
    );
    let read = c
        .call_raw("plan.versions", json!({"item": "pb0001"}))
        .await
        .unwrap();
    assert_eq!(read["versions"], kept);
    stop(c, &root).await;
}

/// The registry's `projects.contextChars` (v2's `contextChars`, 12000) as the user set it:
/// 1000, and an item's agent's first message is cut to it, where with the default it is longer.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn an_items_first_message_is_as_long_as_the_registry_lets_it() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let (c, root, chat, _) = limits_hub(&base).await;
    let first = |chat: String| {
        let c = &c;
        async move {
            let (snap, _events) = c.subscribe_chat(&chat).await.unwrap();
            let text = snap["items"]
                .as_array()
                .unwrap()
                .iter()
                .find(|i| i["kind"] == "user")
                .and_then(|i| i["text"].as_str())
                .unwrap()
                .to_string();
            text.encode_utf16().count()
        }
    };
    let whole = first(chat).await;
    c.call_raw(
        "limits.set",
        json!({"key": "projects.contextChars", "value": 1000}),
    )
    .await
    .unwrap();
    let again = c
        .call_raw("item.start", json!({"item": "m0n1p2", "account": "claude"}))
        .await
        .unwrap();
    let cut = first(again["chat"].as_str().unwrap().to_string()).await;
    assert!(whole > 1000 && cut <= 1000, "{whole} then {cut}");
    stop(c, &root).await;
}

/// Past v2's limits an agent's call waits for the user (v2's `askMore`, the window's
/// `moreItems`): a card in its own chat, `more_items {what, count, most, fromName}` with v2's
/// words and two answers, the chat's state `permission` meanwhile. Allowed, the call goes
/// through (51 items in one call; past 200 in the chat, whose count then starts again); denied,
/// or not answered in time, it is refused with the limit's code and v2's words and makes
/// nothing; its chat closed, the card goes (`cancelled`). Only the app answers a card, the hub's
/// proven window (`proven_window_only`).
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn an_agent_past_the_items_limits_waits_for_the_users_answer() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let repo = in_git(&base);
    let items = repo.join(".faustian/project/items");
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(asks_for(opts(&root, &base.join("home")), 5)))
        .await
        .unwrap();
    let started = c
        .call_raw("item.start", json!({"item": "m0n1p2", "account": "claude"}))
        .await
        .unwrap();
    let chat = started["chat"].as_str().unwrap().to_string();
    let nickname = started["nickname"].as_str().unwrap().to_string();
    let count = || {
        std::fs::read_dir(&items)
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .path()
                    .extension()
                    .is_some_and(|x| x == "md")
            })
            .count()
    };
    let at_first = count();
    let batch = |n: &str, k: usize| {
        format!(
            "team-call create_items {}",
            json!({"items": (0..k).map(|i| json!({"title": format!("{n} {i}")})).collect::<Vec<_>>()})
        )
    };
    let send = |text: String| {
        let c = &c;
        let chat = chat.clone();
        async move {
            c.call_raw("chat.send", json!({"chat": chat, "text": text}))
                .await
                .unwrap();
        }
    };
    let answer =
        |card: &Value, option: &str| json!({"chat": chat, "item": card["id"], "option": option});

    // 51 in one call: asked; the CLI may not answer; the user allows it.
    let big = batch("Big", 51);
    send(big.clone()).await;
    let (card, state) = more_card(&c, &chat).await;
    let mut o = opts(&root, &base.join("home"));
    o.link.role = Role::Cli;
    let cli = HubClient::connect(o).await.unwrap();
    let not_app = cli
        .call_raw("permission.answer", answer(&card, "allow"))
        .await;
    cli.close().await;
    c.call_raw("permission.answer", answer(&card, "allow"))
        .await
        .unwrap();
    let allowed = agent_answers(&c, &chat, &big).await;
    let after_allowed = count();

    // Again: denied.
    let again = batch("Again", 51);
    send(again.clone()).await;
    let (denied_card, _) = more_card(&c, &chat).await;
    c.call_raw("permission.answer", answer(&denied_card, "reject"))
        .await
        .unwrap();
    let denied = agent_answers(&c, &chat, &again).await;
    let after_denied = count();

    // 51 made: two fifties more is 151; the third would make 201 in the chat: asked, allowed.
    for n in ["One", "Two"] {
        let said = agent_says(&c, &chat, &batch(n, 50)).await;
        assert!(said.contains("[team create_items: "), "{n}: {said}");
    }
    let third = batch("Three", 50);
    send(third.clone()).await;
    let (chat_card, _) = more_card(&c, &chat).await;
    c.call_raw("permission.answer", answer(&chat_card, "allow"))
        .await
        .unwrap();
    let past_chat = agent_answers(&c, &chat, &third).await;
    // Its count started again with those fifty: 150 more go without asking.
    for n in ["Four", "Five", "Six"] {
        let said = agent_says(&c, &chat, &batch(n, 50)).await;
        assert!(said.contains("[team create_items: "), "{n}: {said}");
    }

    // No answer within its time: refused.
    let late = batch("Late", 51);
    send(late.clone()).await;
    let (late_card, _) = more_card(&c, &chat).await;
    let unanswered = agent_answers(&c, &chat, &late).await;
    let page = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 50}))
        .await
        .unwrap();
    let late_now = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == late_card["id"])
        .cloned()
        .unwrap();
    let made = count();
    // Its chat closed while it asks: the card goes, nothing is made.
    send(batch("Closing", 51)).await;
    let (closing_card, _) = more_card(&c, &chat).await;
    c.call_raw("chat.close", json!({"chat": chat, "stop": true}))
        .await
        .unwrap();
    let page = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 50}))
        .await
        .unwrap();
    let closing_now = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == closing_card["id"])
        .cloned()
        .unwrap();
    let made_closed = count();
    stop(c, &root).await;

    assert_eq!(closing_now["state"], json!("cancelled"), "{closing_now}");
    assert_eq!(made_closed, made, "closed: nothing made");
    assert_eq!(
        card["args"],
        json!({"what": "call", "count": 51, "most": 50, "fromName": nickname}),
        "{card}"
    );
    assert_eq!(
        card["title"],
        json!(format!(
            "{nickname} wants to change 51 work items in one go. Allow?"
        ))
    );
    assert_eq!(
        card["options"],
        json!([{"id": "allow", "name": "Allow", "kind": "allow_once"},
            {"id": "reject", "name": "Deny", "kind": "reject_once"}])
    );
    assert_eq!(state, json!("permission"), "the chat waits for the user");
    match not_app {
        Err(LinkError::Hub { detail, .. }) => assert_eq!(
            detail.and_then(|d| d.get("code").cloned()),
            Some(json!("proven_window_only"))
        ),
        other => panic!("the CLI answered: {other:?}"),
    }
    assert!(allowed.contains("[team create_items: "), "{allowed}");
    assert_eq!(after_allowed, at_first + 51);
    assert!(
        denied.contains(
            "[team create_items refused: items_call_limit: more than 50 items in one call, and \
             the user did not allow it]"
        ),
        "{denied}"
    );
    assert_eq!(after_denied, after_allowed, "denied: nothing made");
    assert_eq!(
        chat_card["args"],
        json!({"what": "chat", "count": 201, "most": 200, "fromName": nickname}),
        "{chat_card}"
    );
    assert_eq!(
        chat_card["title"],
        json!(format!(
            "{nickname} is about to reach 201 work items created in this chat. Let it create more?"
        ))
    );
    assert!(past_chat.contains("[team create_items: "), "{past_chat}");
    assert!(
        unanswered.contains("[team create_items refused: items_call_limit: "),
        "{unanswered}"
    );
    assert_eq!(
        (
            &late_now["state"],
            &late_now["decision"],
            &late_now["decidedBy"]
        ),
        (&json!("expired"), &json!("reject_once"), &json!("timeout")),
        "{late_now}"
    );
    assert_eq!(
        made,
        at_first + 51 + 100 + 50 + 150,
        "nothing made unanswered"
    );
}

/// The app makes a project in a folder as v2 makes one: the same refusals and words, the same
/// files (project.json, .gitattributes, the goal's item and its log, the runtime file), a
/// personal project under the home folder, and a project taken off the list brought back. The
/// user's terminal makes one too, as the user.
#[tokio::test(flavor = "multi_thread")]
async fn projects_are_made_as_v2_makes_them() {
    answers_as_v2(&fixture().join("create"), 9).await;
    // The user's terminal makes one anywhere, as the user (v2's workitems-agents: "the terminal
    // still creates a project anywhere, as the user"): its process is the user's (o29j8t; an
    // agent's is tests/agent_tree.rs').
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out_set(&fixture().join("create"), &base);
    let root = Root::from_flag(base.join("data"));
    let mut o = opts(&root, &base.join("home"));
    o.link.role = Role::Cli;
    let cli = HubClient::connect(o).await.unwrap();
    let other = base.join("home/other");
    std::fs::create_dir_all(&other).unwrap();
    let made = cli
        .call_raw(
            "project.create",
            json!({"folder": other.to_string_lossy(), "title": "Mine"}),
        )
        .await
        .unwrap_or_else(|e| panic!("the user's terminal makes a project: {e:?}"));
    assert_eq!(made["items"][0]["createdBy"], "user", "{made}");
    stop(cli, &root).await;
    assert!(other.join(".faustian/project/project.json").exists());
    assert!(
        !base.join("repo/.faustian").exists(),
        "only where it was asked"
    );
    let folder = base.join("repo").to_string_lossy().into_owned();
    // The app's refusals keep v2's words and carry a code, for the page to say them in its own.
    let app = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let refused = |r: Result<Value, LinkError>| match r {
        Err(LinkError::Hub {
            code,
            message,
            detail,
            ..
        }) => {
            assert_eq!(code, Some(faustian_proto::ErrorCode::BadArgs));
            let d = Value::Object(detail.expect("a code"));
            (message, d["code"].clone(), d["args"].clone())
        }
        other => panic!("not refused: {other:?}"),
    };
    let nope = base.join("repo/nope").to_string_lossy().into_owned();
    assert_eq!(
        refused(
            app.call_raw("project.create", json!({"folder": nope, "title": "x"}))
                .await
        ),
        (
            "the folder does not exist".to_string(),
            json!("project_folder_missing"),
            json!({"folder": nope})
        )
    );
    assert_eq!(
        refused(
            app.call_raw("project.create", json!({"folder": folder, "title": "  "}))
                .await
        ),
        (
            "a project needs a title".to_string(),
            json!("project_title_needed"),
            json!({})
        )
    );
    let made = app
        .call_raw(
            "project.create",
            json!({"folder": folder, "title": "First"}),
        )
        .await
        .unwrap();
    assert_eq!(
        refused(
            app.call_raw(
                "project.create",
                json!({"folder": folder, "title": "Again"})
            )
            .await
        ),
        (
            "this folder already has a project".to_string(),
            json!("project_exists"),
            json!({"folder": plain_text(Path::new(&folder)), "id": made["id"]})
        )
    );
    stop(app, &root).await;
}

/// A planner's and a reviewer's first message are v2's, word for word: the goal or the item,
/// where it belongs, what is under it; the criteria with what the agent said of each, its
/// summary cut from the middle, the files its branch changed, whether the verdict is applied;
/// each cut to its limit as v2 cuts it.
#[test]
fn a_planners_and_a_reviewers_context_is_what_v2_gives_them() {
    use faustiand::projects::prompt::{
        Changed, Claim, Named, Planner, Reviewer, planner, reviewer,
    };
    let cases: Vec<Value> =
        serde_json::from_slice(&std::fs::read(fixture().join("prompts.json")).unwrap()).unwrap();
    fn s<'a>(v: &'a Value, k: &str) -> &'a str {
        v[k].as_str().unwrap_or("")
    }
    let named = |v: &'static Value| Named {
        number: v["number"].as_str().unwrap_or(""),
        title: v["title"].as_str().unwrap_or(""),
        status: v["status"].as_str().unwrap_or(""),
        description: v["description"].as_str().unwrap_or(""),
        result: v["result"].as_str().unwrap_or(""),
    };
    let mut kinds = Vec::new();
    for case in cases {
        let case: &'static Value = Box::leak(Box::new(case));
        let c = &case["input"];
        let Some(kind) = c["kind"].as_str() else {
            continue;
        };
        let criteria: Vec<&str> = c["item"]["criteria"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| s(x, "text"))
            .collect();
        let item = Named {
            number: s(c, "number"),
            ..named(&c["item"])
        };
        let limit = c["limit"].as_u64().unwrap() as usize;
        let list = |k: &str| c[k].as_array().unwrap().iter();
        let got = match kind {
            "planner" => planner(&Planner {
                project_title: s(&c["project"], "title"),
                item,
                criteria,
                is_root: c["isRoot"].as_bool().unwrap(),
                ancestors: list("ancestors").map(named).collect(),
                children: list("children").map(named).collect(),
                limit,
            }),
            "reviewer" => reviewer(&Reviewer {
                project_title: s(&c["project"], "title"),
                item,
                criteria,
                claims: list("claims")
                    .map(|x| {
                        x.is_object().then(|| Claim {
                            met: x["met"].as_bool().unwrap_or(false),
                            evidence: s(x, "evidence"),
                        })
                    })
                    .collect(),
                branch: s(c, "branch"),
                base: s(c, "base"),
                files: list("files")
                    .map(|f| Changed {
                        status: s(f, "status"),
                        path: s(f, "path"),
                    })
                    .collect(),
                may_accept: c["mayAccept"].as_bool().unwrap(),
                limit,
            }),
            other => panic!("no such kind: {other}"),
        };
        let want = case["text"].as_str().unwrap();
        assert!(
            got == want,
            "{kind}, limit {limit}: v3 says\n{got}\n\nv2 says\n{want}"
        );
        kinds.push(kind);
    }
    assert_eq!(
        kinds,
        ["planner", "planner", "reviewer", "reviewer", "reviewer"]
    );
}

/// A planner's and a reviewer's chat are kept as v2's window binds them (`item.bind`): a row in
/// the item's runtime entry with its role (a reviewer's `mayAccept` too) and v3's `chat`, and
/// the item's log saying the start (`plan`, `review started`), then the chat. Each is an agent of
/// its account: past the account's limit of agents at work (`accounts.parallelPerAccount`) it is
/// refused (`account_parallel_full`), and nothing is written. (The planner's stand-in says its
/// prompt back, whose example `faustian-items` block the hub reads: its row keeps the reply read,
/// and the item's draft is replaced.)
#[tokio::test(flavor = "multi_thread")]
async fn a_planner_and_a_reviewer_are_kept_as_v2s_window_binds_them() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out_set(&fixture().join("plan"), &base);
    let root = Root::from_flag(base.join("data"));
    let mut o = ui(opts(&root, &base.join("home")));
    o.starter.program = o.starter.program.map(|p| p.env("FAUSTIAN_TEST_OPS", "1"));
    let c = HubClient::connect(o).await.unwrap();
    // The account's one place taken by an agent that never answers (the stand-in's "no-answer").
    c.call_raw(
        "test.limit",
        json!({"key": "accounts.parallelPerAccount", "value": 1}),
    )
    .await
    .unwrap();
    let held_in = base.join("no-answer");
    std::fs::create_dir_all(&held_in).unwrap();
    let held = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": held_in.to_string_lossy(), "prompt": "hello"}),
        )
        .await
        .unwrap();
    let items = base.join("repo/.faustian/project/items");
    let runtime_file = base.join("home/.faustian/projects/plid01/runtime.json");
    let files = || -> Vec<Option<Vec<u8>>> {
        ["pc0001.log.jsonl", "pb0001.log.jsonl", "pc0001.md"]
            .iter()
            .map(|f| std::fs::read(items.join(f)).ok())
            .chain([std::fs::read(&runtime_file).ok()])
            .collect()
    };
    let before = files();
    for (op, args) in [
        (
            "review.start",
            json!({"item": "pc0001", "account": "claude", "mayAccept": true}),
        ),
        ("plan.start", json!({"item": "pb0001", "account": "claude"})),
    ] {
        match c.call_raw(op, args).await {
            Err(LinkError::Hub { code, detail, .. }) => {
                assert_eq!(code, Some(faustian_proto::ErrorCode::Refused), "{op}");
                assert_eq!(
                    Value::Object(detail.unwrap()),
                    json!({"code": "account_parallel_full", "args": {"account": "claude", "most": 1}}),
                    "{op}"
                );
            }
            other => panic!("{op} past the limit: {other:?}"),
        }
    }
    assert!(before == files(), "a refused start wrote nothing");
    c.call_raw("chat.close", json!({"chat": held["chat"], "stop": true}))
        .await
        .unwrap();
    c.call_raw(
        "test.limit",
        json!({"key": "accounts.parallelPerAccount", "value": null}),
    )
    .await
    .unwrap();
    let review = c
        .call_raw(
            "review.start",
            json!({"item": "pc0001", "account": "claude", "mayAccept": true}),
        )
        .await
        .unwrap();
    let plan = c
        .call_raw("plan.start", json!({"item": "pb0001", "account": "claude"}))
        .await
        .unwrap();
    // Each prompt says Faustian sent it, with v2's label.
    for answer in [&review, &plan] {
        let (snap, _events) = c
            .subscribe_chat(answer["chat"].as_str().unwrap())
            .await
            .unwrap();
        let first = snap["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["kind"] == "user")
            .cloned()
            .unwrap();
        assert_eq!(
            (&first["text"], &first["label"]),
            (&answer["prompt"], &answer["label"])
        );
    }
    assert_eq!(review["label"], "▣ Review 3 Phase C, done");
    // The stand-in says its prompt back: the planner's ends with the example block, which the
    // hub reads as its answer (the item's draft replaced). Waited for, so nothing writes after.
    notices(&c, plan["chat"].as_str().unwrap(), "item_drafts_made").await;
    stop(c, &root).await;
    let runtime: Value = serde_json::from_slice(
        &std::fs::read(base.join("home/.faustian/projects/plid01/runtime.json")).unwrap(),
    )
    .unwrap();
    let items = base.join("repo/.faustian/project/items");
    let log = |id: &str| -> Vec<Value> {
        std::fs::read_to_string(items.join(format!("{id}.log.jsonl")))
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    };
    for (id, answer, role) in [
        ("pc0001", &review, "reviewer"),
        ("pb0001", &plan, "planner"),
    ] {
        let row = runtime["items"][id]["chats"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .as_object()
            .unwrap();
        let mut keys = vec![
            "machine",
            "account",
            "sessionId",
            "nickname",
            "role",
            "started",
            "ended",
        ];
        if role == "reviewer" {
            keys.push("mayAccept");
        }
        keys.push("chat");
        // The reply the hub read (v3's own key).
        if role == "planner" {
            keys.push("linesRead");
        }
        assert_eq!(row.keys().map(String::as_str).collect::<Vec<_>>(), keys);
        assert_eq!(row["role"], role);
        assert_eq!(row["account"], "claude");
        assert_eq!(row["chat"], answer["chat"]);
        assert_eq!(row["nickname"], answer["nickname"]);
        assert!(row["started"].is_u64() && row["ended"].is_null());
        let mut said = log(id);
        // The planner's block discarded the item's draft after the chat started.
        if role == "planner" {
            let discarded = said.pop().unwrap();
            assert_eq!(
                (&discarded["kind"], &discarded["items"]),
                (&json!("plan discarded"), &json!(2))
            );
        }
        let kinds: Vec<&str> = said.iter().map(|e| e["kind"].as_str().unwrap()).collect();
        let last = &said[said.len() - 1];
        assert_eq!(last["role"], role);
        assert_eq!(last["nickname"], answer["nickname"]);
        assert_eq!(last["account"], "claude");
        if role == "reviewer" {
            assert_eq!(row["mayAccept"], true);
            assert_eq!(
                kinds[kinds.len() - 3..],
                ["status", "review started", "chat"]
            );
            assert_eq!(
                (&said[said.len() - 3]["from"], &said[said.len() - 3]["to"]),
                (&json!("done"), &json!("toReview"))
            );
            assert_eq!(said[said.len() - 2]["mayAccept"], true);
            assert_eq!(last["mayAccept"], true);
        } else {
            assert_eq!(kinds[kinds.len() - 2..], ["plan", "chat"]);
            assert_eq!(said[said.len() - 2]["account"], "claude");
            assert!(last.get("mayAccept").is_none());
        }
    }
}

/// The chats open now, by key.
#[cfg(unix)]
async fn open_chats(c: &HubClient) -> Vec<String> {
    let list = c.call_raw("chats.list", json!({})).await.unwrap();
    list.as_array()
        .unwrap()
        .iter()
        .map(|r| r["key"].as_str().unwrap().to_string())
        .collect()
}

/// Waits (at most 15 s) until chat `key` is closed.
#[cfg(unix)]
async fn until_closed(c: &HubClient, key: &str) {
    let mut check = tokio::time::interval(Duration::from_millis(100));
    tokio::time::timeout(Duration::from_secs(15), async {
        while open_chats(c).await.iter().any(|k| k == key) {
            check.tick().await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{key} was not closed"));
}

/// Every burst of changes told, until a second passes with none: the hub has seen the files
/// as they are now.
async fn settled(events: &mut EventStream) {
    while told(events, Duration::from_secs(1)).await.is_some() {}
}

/// A finished item's chat is closed on its own, as v2's window closes it
/// (`projects.closeFinishedChats`, on by default): once its item went from working (running,
/// reopened) to finished (done, toReview) and the agent's turn is over, its row in the item's
/// runtime says when (`closed`), and the item's log says so (`chat closed`, `auto`). It stays
/// open when the user wrote to it since Faustian's last message, and while the user's switch
/// (`limits.set {key: "projects.closeFinishedChats", choice}`) is off.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_finished_items_chat_is_closed_as_v2s_window_closes_it() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let repo = in_git(&base);
    let items = repo.join(".faustian/project/items");
    let runtime_file = base.join("home/.faustian/projects/fixt01/runtime.json");
    let root = Root::from_flag(base.join("data"));
    let mut o = ui(opts(&root, &base.join("home")));
    // The watch tells each change late, as on a busy machine: the hub closes the same chats.
    o.starter.program = o.starter.program.map(|p| {
        p.env("FAUSTIAN_TEST_OPS", "1")
            .env("FAUSTIAN_TEST_PROJECT_WATCH_LATE_MS", "3000")
    });
    let c = HubClient::connect(o).await.unwrap();
    let mut kinds = serde_json::Map::new();
    kinds.insert("kinds".into(), json!(["projects.changed"]));
    let (_, mut events) = c.subscribe(Subscription::events(kinds)).await.unwrap();
    c.call_raw("project.list", json!({"folders": [repo.to_string_lossy()]}))
        .await
        .unwrap();
    let status =
        |item: &str, to: &str| c.call_raw("item.setStatus", json!({"item": item, "status": to}));
    let reopen = |item: &str, comment: &str| {
        c.call_raw("item.reopen", json!({"item": item, "comment": comment}))
    };

    // Started, its agent answered, then done: closed.
    let started = c
        .call_raw("item.start", json!({"item": "m0n1p2", "account": "claude"}))
        .await
        .unwrap();
    let a = started["chat"].as_str().unwrap().to_string();
    let (snap, mut chat_events) = c.subscribe_chat(&a).await.unwrap();
    answered(&snap, &mut chat_events, "echo: You are working on item 3.2").await;
    settled(&mut events).await;
    status("m0n1p2", "done").await.unwrap();
    until_closed(&c, &a).await;
    let runtime: Value = serde_json::from_slice(&std::fs::read(&runtime_file).unwrap()).unwrap();
    let row = runtime["items"]["m0n1p2"]["chats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["chat"] == json!(a))
        .unwrap()
        .clone();
    assert!(row["closed"].is_u64(), "{row}");
    let log = std::fs::read_to_string(items.join("m0n1p2.log.jsonl")).unwrap();
    let last: Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
    let mut last = last.as_object().unwrap().clone();
    assert!(last.remove("at").is_some());
    assert_eq!(
        Value::Object(last),
        json!({"by": "user", "kind": "chat closed", "role": "worker",
            "nickname": started["nickname"], "auto": true})
    );

    // Sent back to work (its chat opened again with the review), then the user wrote to it:
    // done, it stays open. A second item's chat, finished after it, is closed after it: the
    // first was looked at and kept.
    reopen("m0n1p2", "Show the error.").await.unwrap();
    let (snap, mut chat_events) = c.subscribe_chat(&a).await.unwrap();
    answered(&snap, &mut chat_events, "echo: Show the error.").await;
    c.call_raw("chat.send", json!({"chat": a, "text": "And the hint."}))
        .await
        .unwrap();
    answered(&snap, &mut chat_events, "echo: And the hint.").await;
    settled(&mut events).await;
    status("m0n1p2", "done").await.unwrap();
    let started_b = c
        .call_raw("item.start", json!({"item": "t6v7w8", "account": "claude"}))
        .await
        .unwrap();
    let b = started_b["chat"].as_str().unwrap().to_string();
    let (snap, mut chat_events) = c.subscribe_chat(&b).await.unwrap();
    answered(&snap, &mut chat_events, "echo: You are working on item").await;
    settled(&mut events).await;
    status("t6v7w8", "toReview").await.unwrap();
    until_closed(&c, &b).await;
    assert!(open_chats(&c).await.contains(&a), "the user wrote to it");

    // Turned off with the user's switch (`limits.set`, as Ayarlar sets it): done, it stays
    // open. Turned on again, the first item's chat, sent back and finished after it, is
    // closed: the second was looked at and kept.
    let row = c
        .call_raw(
            "limits.set",
            json!({"key": "projects.closeFinishedChats", "choice": "off"}),
        )
        .await
        .unwrap();
    assert_eq!(row["limit"]["parts"][0]["value"], json!(0), "{row}");
    reopen("t6v7w8", "Look again.").await.unwrap();
    let (snap, mut chat_events) = c.subscribe_chat(&b).await.unwrap();
    answered(&snap, &mut chat_events, "echo: Look again.").await;
    settled(&mut events).await;
    status("t6v7w8", "done").await.unwrap();
    settled(&mut events).await;
    let row = c
        .call_raw(
            "limits.set",
            json!({"key": "projects.closeFinishedChats", "choice": "on"}),
        )
        .await
        .unwrap();
    assert_eq!(row["limit"]["parts"][0]["value"], json!(1), "{row}");
    reopen("m0n1p2", "Once more.").await.unwrap();
    let (snap, mut chat_events) = c.subscribe_chat(&a).await.unwrap();
    answered(&snap, &mut chat_events, "echo: Once more.").await;
    settled(&mut events).await;
    status("m0n1p2", "done").await.unwrap();
    until_closed(&c, &a).await;
    assert!(
        open_chats(&c).await.contains(&b),
        "closed while the setting was off"
    );
    stop(c, &root).await;
}

/// The hub started again: the chat of an item it started before is closed once the item is
/// finished, as v2's window closes it after a reload. The hub's bindings went with it; the
/// item's runtime names the chat, and the hub takes it up from there.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn an_items_chat_started_before_a_restart_is_closed_once_it_is_finished() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let repo = in_git(&base);
    let runtime_file = base.join("home/.faustian/projects/fixt01/runtime.json");
    let root = Root::from_flag(base.join("data"));
    let connect = || async {
        HubClient::connect(ui(opts(&root, &base.join("home"))))
            .await
            .unwrap()
    };
    let folders = json!({"folders": [repo.to_string_lossy()]});
    let c = connect().await;
    c.call_raw("project.list", folders.clone()).await.unwrap();
    let started = c
        .call_raw("item.start", json!({"item": "m0n1p2", "account": "claude"}))
        .await
        .unwrap();
    let a = started["chat"].as_str().unwrap().to_string();
    let (snap, mut chat_events) = c.subscribe_chat(&a).await.unwrap();
    answered(&snap, &mut chat_events, "echo: You are working on item 3.2").await;
    drop(chat_events);
    stop(c, &root).await;

    // A new hub: the chat is back, open; the item is finished, and its chat is closed.
    let c = connect().await;
    let mut kinds = serde_json::Map::new();
    kinds.insert("kinds".into(), json!(["projects.changed"]));
    let (_, mut events) = c.subscribe(Subscription::events(kinds)).await.unwrap();
    c.call_raw("project.list", folders).await.unwrap();
    assert!(open_chats(&c).await.contains(&a), "the chat came back");
    settled(&mut events).await;
    c.call_raw(
        "item.setStatus",
        json!({"item": "m0n1p2", "status": "done"}),
    )
    .await
    .unwrap();
    until_closed(&c, &a).await;
    let runtime: Value = serde_json::from_slice(&std::fs::read(&runtime_file).unwrap()).unwrap();
    let row = runtime["items"]["m0n1p2"]["chats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["chat"] == json!(a))
        .unwrap()
        .clone();
    assert!(row["closed"].is_u64(), "{row}");
    stop(c, &root).await;
}

/// Item `id`'s last worker row in `project.snapshot`'s runtime (v2's `lastChat`).
#[cfg(unix)]
async fn last_worker_row(c: &HubClient, id: &str) -> Value {
    let snap = c
        .call_raw("project.snapshot", json!({"project": "fixt01"}))
        .await
        .unwrap();
    snap["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == id)
        .and_then(|i| i["runtime"]["chats"].as_array())
        .and_then(|l| l.iter().rfind(|r| r["role"] == "worker").cloned())
        .unwrap_or(Value::Null)
}

/// The projects' `projects.changed` events, from now on.
#[cfg(unix)]
async fn projects_events(c: &HubClient) -> EventStream {
    let mut kinds = serde_json::Map::new();
    kinds.insert("kinds".into(), json!(["projects.changed"]));
    c.subscribe(Subscription::events(kinds)).await.unwrap().1
}

/// v2's `live` of an item's chat row (its window's `liveState`), which v2's Projects view reads
/// with `closed` to say "sohbet kapandı" (workitems-close: "the Projects view shows the chat
/// closed and offers Open Chat", "the item no longer shows the chat closed"): the state of the
/// hub's chat the row names while it is open, null once it is closed. Sürdür (`item.continue`)
/// opens it again: `closed` stays written, `live` says it is open, and the projects' watchers
/// are told (`projects.changed`) so a page reads it again. A hub started again after that takes
/// the open chat up as its item's (its row's `closed` notwithstanding), and closes it once the
/// item is finished again (v2: "done again: to review, and the chat closes again").
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn an_items_chat_row_says_whether_its_chat_is_open_and_continuing_opens_it_again() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let repo = in_git(&base);
    let root = Root::from_flag(base.join("data"));
    let connect = || async {
        HubClient::connect(ui(opts(&root, &base.join("home"))))
            .await
            .unwrap()
    };
    let folders = json!({"folders": [repo.to_string_lossy()]});
    let c = connect().await;
    let mut events = projects_events(&c).await;
    c.call_raw("project.list", folders.clone()).await.unwrap();
    let started = c
        .call_raw("item.start", json!({"item": "m0n1p2", "account": "claude"}))
        .await
        .unwrap();
    let a = started["chat"].as_str().unwrap().to_string();
    let (snap, mut chat_events) = c.subscribe_chat(&a).await.unwrap();
    answered(&snap, &mut chat_events, "echo: You are working on item 3.2").await;
    drop(chat_events);
    // Open and its turn over: the chat's state.
    let row = last_worker_row(&c, "m0n1p2").await;
    assert_eq!(
        (&row["chat"], &row["live"], &row["closed"]),
        (&json!(a), &json!("idle"), &Value::Null),
        "an open chat's row: {row}"
    );
    // Done: closed by the hub, its row says when and that it is not open.
    settled(&mut events).await;
    c.call_raw(
        "item.setStatus",
        json!({"item": "m0n1p2", "status": "done"}),
    )
    .await
    .unwrap();
    until_closed(&c, &a).await;
    settled(&mut events).await;
    let row = last_worker_row(&c, "m0n1p2").await;
    assert!(
        row["closed"].is_u64() && row["live"].is_null(),
        "a closed chat's row: {row}"
    );
    // Sürdür: the same chat open again, said to the projects' watchers.
    let go = c
        .call_raw("item.continue", json!({"item": "m0n1p2"}))
        .await
        .unwrap();
    assert_eq!(
        (&go["chat"], &go["resumed"]),
        (&json!(a), &json!("reopened"))
    );
    let said = told(&mut events, Duration::from_secs(5)).await;
    assert!(
        said.as_ref()
            .is_some_and(|d| d["project"] == "fixt01" && d["items"] == json!(["m0n1p2"])),
        "Sürdür is told to the projects' watchers: {said:?}"
    );
    let row = last_worker_row(&c, "m0n1p2").await;
    assert!(
        row["closed"].is_u64() && row["live"].is_string(),
        "a chat open again after Sürdür: {row}"
    );
    settled(&mut events).await;
    drop(events);
    stop(c, &root).await;

    // A new hub: the chat came back open; set to work and done again, it is closed again.
    let c = connect().await;
    let mut events = projects_events(&c).await;
    c.call_raw("project.list", folders).await.unwrap();
    assert!(open_chats(&c).await.contains(&a), "the chat came back");
    settled(&mut events).await;
    for to in ["running", "done"] {
        c.call_raw("item.setStatus", json!({"item": "m0n1p2", "status": to}))
            .await
            .unwrap();
        settled(&mut events).await;
    }
    until_closed(&c, &a).await;
    stop(c, &root).await;
}

/// The notices with `code` in chat `chat`, once there is one (at most 15 s): the hub says
/// them just after the turn's end.
async fn notices(c: &HubClient, chat: &str, code: &str) -> Vec<Value> {
    let mut check = tokio::time::interval(Duration::from_millis(100));
    tokio::time::timeout(Duration::from_secs(15), async {
        loop {
            check.tick().await;
            let page = c
                .call_raw("chat.page", json!({"chat": chat, "tail": 50}))
                .await
                .unwrap();
            let said: Vec<Value> = page["items"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|i| i["code"] == code)
                .cloned()
                .collect();
            if !said.is_empty() {
                return said;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{chat} was told no {code}"))
}

/// The item `id`'s status and result now, as `item.get` gives them.
#[cfg(unix)]
async fn status_and_result(c: &HubClient, id: &str) -> (String, String) {
    let d = c.call_raw("item.get", json!({"item": id})).await.unwrap();
    let s = |k: &str| d[k].as_str().unwrap_or("").to_string();
    (s("status"), s("result"))
}

/// Waits (at most 15 s) until item `id`'s status is `to`.
#[cfg(unix)]
async fn until_status(c: &HubClient, id: &str, to: &str) {
    let mut check = tokio::time::interval(Duration::from_millis(100));
    tokio::time::timeout(Duration::from_secs(15), async {
        while status_and_result(c, id).await.0 != to {
            check.tick().await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{id} did not go to {to}"));
}

/// An item's agent says it is done with its reply's closing `ITEM: done:` line, as v2's
/// window reads it at the end of the turn: the item goes to review with its result, and its
/// chat is closed (`projects.closeFinishedChats` on), or stays open (off). Only the agent's own
/// reply is read: the user's message with an `ITEM:` line does nothing, and a line it does not
/// understand is said in the chat (`item_line_not_read`). The same reply read again (a hub
/// started again reads it from the files, with nothing in memory) does nothing.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn an_items_agent_that_says_done_closes_its_chat_as_the_switch_says() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let repo = in_git(&base);
    let items = repo.join(".faustian/project/items");
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let mut kinds = serde_json::Map::new();
    kinds.insert("kinds".into(), json!(["projects.changed"]));
    let (_, mut events) = c.subscribe(Subscription::events(kinds)).await.unwrap();
    c.call_raw("project.list", json!({"folders": [repo.to_string_lossy()]}))
        .await
        .unwrap();
    let started = c
        .call_raw("item.start", json!({"item": "m0n1p2", "account": "claude"}))
        .await
        .unwrap();
    let a = started["chat"].as_str().unwrap().to_string();
    agent_answers(&c, &a, "You are working on item 3.2").await;
    settled(&mut events).await;

    // The user's own line is not the agent's: its echo does not end with it.
    agent_says(&c, &a, "ITEM: done: Said by the user.").await;
    // One the agent ends with but v2 does not read is said in the chat.
    agent_says(&c, &a, "Hm.\nITEM: nonsense").await;
    let said = notices(&c, &a, "item_line_not_read").await;
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(
        said[0]["args"],
        json!({"problem": "not understood: ITEM: nonsense"})
    );
    assert_eq!(
        said[0]["text"],
        "Work item: not read: not understood: ITEM: nonsense"
    );
    settled(&mut events).await;
    assert_eq!(status_and_result(&c, "m0n1p2").await.0, "running");

    // Sent back by the review (Faustian's message, so the chat is not the user's), its agent
    // says done: to review, with its result, and the chat is closed.
    c.call_raw(
        "item.reopen",
        json!({"item": "m0n1p2", "comment": "Fixed.\nITEM: done: Fixed the status line."}),
    )
    .await
    .unwrap();
    until_status(&c, "m0n1p2", "toReview").await;
    assert_eq!(
        status_and_result(&c, "m0n1p2").await.1,
        "Fixed the status line."
    );
    until_closed(&c, &a).await;

    // Read again, as a hub started again would read it: nothing is done twice.
    let page = c
        .call_raw("chat.page", json!({"chat": a, "tail": 50}))
        .await
        .unwrap();
    let last = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .rfind(|i| i["kind"] == "agent")
        .unwrap()
        .clone();
    let log = || std::fs::read_to_string(items.join("m0n1p2.log.jsonl")).unwrap();
    let before = log();
    let again = tokio::task::block_in_place(|| {
        faustiand::projects::lines::turn_ended(
            Some(&base.join("home")),
            &[repo.to_string_lossy().into_owned()],
            &a,
            last["id"].as_str().unwrap(),
            last["text"].as_str().unwrap(),
            &faustiand::projects::Seqs::default(),
        )
    });
    assert_eq!(again, faustiand::projects::lines::Turn::default());
    assert_eq!(log(), before, "the reply read again changed the log");
    // Another reply is read: done again in review, its new result is written (v2 shows it at
    // once, and writes it with the item's next change).
    let other = tokio::task::block_in_place(|| {
        faustiand::projects::lines::turn_ended(
            Some(&base.join("home")),
            &[repo.to_string_lossy().into_owned()],
            &a,
            "another-turn",
            "Better.\nITEM: done: Fixed the status line twice.",
            &faustiand::projects::Seqs::default(),
        )
    });
    assert_eq!(other.was.as_deref(), Some("toReview"));
    assert_eq!(
        status_and_result(&c, "m0n1p2").await,
        ("toReview".into(), "Fixed the status line twice.".into())
    );

    // The user's switch off: the agent of another item says done, and its chat stays open.
    // On again, the first item's chat, sent back and done after it, is closed: the second was
    // looked at and kept.
    c.call_raw(
        "limits.set",
        json!({"key": "projects.closeFinishedChats", "choice": "off"}),
    )
    .await
    .unwrap();
    let started_b = c
        .call_raw("item.start", json!({"item": "t6v7w8", "account": "claude"}))
        .await
        .unwrap();
    let b = started_b["chat"].as_str().unwrap().to_string();
    agent_answers(&c, &b, "You are working on item").await;
    settled(&mut events).await;
    c.call_raw(
        "item.reopen",
        json!({"item": "t6v7w8", "comment": "Look.\nITEM: done: Looked again."}),
    )
    .await
    .unwrap();
    until_status(&c, "t6v7w8", "toReview").await;
    settled(&mut events).await;
    c.call_raw(
        "limits.set",
        json!({"key": "projects.closeFinishedChats", "choice": "on"}),
    )
    .await
    .unwrap();
    c.call_raw(
        "item.reopen",
        json!({"item": "m0n1p2", "comment": "Once more.\nITEM: done: Once more."}),
    )
    .await
    .unwrap();
    until_status(&c, "m0n1p2", "toReview").await;
    until_closed(&c, &a).await;
    assert!(
        open_chats(&c).await.contains(&b),
        "closed while the setting was off"
    );
    stop(c, &root).await;
}

/// A reviewer ends its reply with its findings and verdict (`ITEM: finding:`, `ITEM: verdict:`),
/// sent together as v2's window sends them (`review.submit`): one that may accept applies its
/// reopen, says so in its chat (`item_review_applied`), and the comment goes to the item's last
/// worker chat as Faustian's message labelled `Review → <the worker's nickname>`, as a reopen
/// the user makes does. The worker takes it up: the item is running again.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_reviewers_verdict_reopens_its_item_and_its_comment_goes_to_the_worker() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let repo = in_git(&base);
    let items = repo.join(".faustian/project/items");
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    c.call_raw(
        "limits.set",
        json!({"key": "projects.closeFinishedChats", "choice": "off"}),
    )
    .await
    .unwrap();
    let started = c
        .call_raw("item.start", json!({"item": "m0n1p2", "account": "claude"}))
        .await
        .unwrap();
    let a = started["chat"].as_str().unwrap().to_string();
    agent_answers(&c, &a, "You are working on item 3.2").await;
    c.call_raw(
        "item.setStatus",
        json!({"item": "m0n1p2", "status": "done"}),
    )
    .await
    .unwrap();
    let review = c
        .call_raw(
            "review.start",
            json!({"item": "m0n1p2", "account": "claude", "mayAccept": true}),
        )
        .await
        .unwrap();
    let r = review["chat"].as_str().unwrap().to_string();
    agent_answers(&c, &r, review["prompt"].as_str().unwrap()).await;
    assert_eq!(status_and_result(&c, "m0n1p2").await.0, "toReview");

    agent_says(
        &c,
        &r,
        "Not yet.\nITEM: finding: high src/a.rs:7 Off by one.\nITEM: verdict: reopen: Show the error.",
    )
    .await;
    let said = notices(&c, &r, "item_review_applied").await;
    assert_eq!(
        (&said[0]["args"], &said[0]["text"]),
        (
            &json!({"status": "reopened"}),
            &json!("Review applied: Reopened.")
        )
    );
    // The worker is told, and takes it up.
    agent_answers(&c, &a, "Show the error.").await;
    until_status(&c, "m0n1p2", "running").await;
    let page = c
        .call_raw("chat.page", json!({"chat": a, "tail": 50}))
        .await
        .unwrap();
    let told: Vec<(Value, Value)> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "user" && i["text"] == "Show the error.")
        .map(|i| (i["text"].clone(), i["label"].clone()))
        .collect();
    let label = format!("Review → {}", started["nickname"].as_str().unwrap());
    assert_eq!(told, [(json!("Show the error."), json!(label))]);
    stop(c, &root).await;
    let log: Vec<Value> = std::fs::read_to_string(items.join("m0n1p2.log.jsonl"))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let reviewed = log.iter().rfind(|e| e["kind"] == "review").unwrap();
    assert_eq!(
        (
            &reviewed["verdict"],
            &reviewed["comment"],
            &reviewed["applied"]
        ),
        (&json!("reopen"), &json!("Show the error."), &json!(true))
    );
    assert_eq!(
        reviewed["findings"],
        json!([{"severity": "high", "file": "src/a.rs", "line": 7, "text": "Off by one."}])
    );
}

/// A planner ends its reply with a `faustian-items` block, as v2's window reads it: the block's
/// items replace the item's draft (the drafts under it go first, as the user's discard), made as
/// the planner's own `items.create`, and its chat says how many (`item_drafts_made {count}`, v2's
/// words). Past a limit (more than 50 in it) the user is asked in the chat's card, as for
/// `create_items`, and the drafts are made once allowed. Another item's drafts and items stay as
/// they were. A reply is read once.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_planners_items_block_becomes_its_items_draft_within_the_users_limits() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out_set(&fixture().join("plan"), &base);
    let items = base.join("repo/.faustian/project/items");
    let drafts = || -> Vec<String> {
        let mut titles: Vec<String> = std::fs::read_dir(&items)
            .unwrap()
            .map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap_or_default())
            // pb0001's drafts and those under them: the fixture's others are another's, by
            // their ids (a new draft's id is random and may begin with theirs: "pd…").
            .filter(|t| {
                t.contains("\ndraft: true\n")
                    && !["pd0001", "pd0002", "pd0004"]
                        .iter()
                        .any(|id| t.contains(&format!("\nid: {id}\n")))
            })
            .map(|t| {
                t.lines()
                    .find_map(|l| l.strip_prefix("title: "))
                    .unwrap()
                    .to_string()
            })
            .collect();
        titles.sort();
        titles
    };
    assert_eq!(drafts().len(), 2, "the fixture's drafts");
    // Another item's (pa0001's): its drafts and the items not drafts, under them or beside them.
    let others = [
        "pd0001", "pd0002", "pd0004", "pk0003", "pn0005", "pa0001", "pc0001",
    ];
    let others_now = || -> Vec<Option<Vec<u8>>> {
        others
            .iter()
            .map(|id| std::fs::read(items.join(format!("{id}.md"))).ok())
            .collect()
    };
    let others_before = others_now();
    assert!(others_before.iter().all(Option::is_some));
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let plan = c
        .call_raw("plan.start", json!({"item": "pb0001", "account": "claude"}))
        .await
        .unwrap();
    let chat = plan["chat"].as_str().unwrap().to_string();
    // The stand-in says its prompt back: the example block in it is the planner's answer.
    agent_answers(&c, &chat, plan["prompt"].as_str().unwrap()).await;
    let said = notices(&c, &chat, "item_drafts_made").await;
    assert_eq!(
        (&said[0]["args"], &said[0]["text"]),
        (
            &json!({"count": 3}),
            &json!(
                "3 draft items were added to the project. Accept the plan in the Projects view."
            )
        )
    );
    assert_eq!(drafts(), ["Auth API", "Form validation", "Login page"]);

    // 51 in the block: asked in the chat's card, allowed, made.
    let steps: Vec<String> = (1..=51).map(|i| format!("- Step {i:02}")).collect();
    let many = format!("Many.\n```faustian-items\n{}\n```", steps.join("\n"));
    c.call_raw("chat.send", json!({"chat": chat, "text": many}))
        .await
        .unwrap();
    let (card, state) = more_card(&c, &chat).await;
    assert_eq!(
        (&card["args"]["what"], &card["args"]["count"], &state),
        (&json!("call"), &json!(51), &json!("permission"))
    );
    c.call_raw(
        "permission.answer",
        json!({"chat": chat, "item": card["id"], "option": "allow"}),
    )
    .await
    .unwrap();
    let mut check = tokio::time::interval(Duration::from_millis(100));
    let said = tokio::time::timeout(Duration::from_secs(15), async {
        loop {
            check.tick().await;
            let said = notices(&c, &chat, "item_drafts_made").await;
            if said.len() == 2 {
                return said;
            }
        }
    })
    .await
    .expect("the second block's drafts said");
    assert_eq!(said[1]["args"], json!({"count": 51}));
    let made = drafts();
    assert_eq!(made.len(), 51);
    assert_eq!(
        (made[0].as_str(), made[50].as_str()),
        ("Step 01", "Step 51")
    );
    // Only pb0001's draft was replaced: another item's are as they were.
    assert!(
        others_now() == others_before,
        "another item's files changed"
    );

    // Read again, as a hub started again would read it: nothing is made twice.
    let page = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 50}))
        .await
        .unwrap();
    let last = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .rfind(|i| i["kind"] == "agent")
        .unwrap()
        .clone();
    stop(c, &root).await;
    let again = tokio::task::block_in_place(|| {
        faustiand::projects::lines::turn_ended(
            Some(&base.join("home")),
            &[base.join("repo").to_string_lossy().into_owned()],
            &chat,
            last["id"].as_str().unwrap(),
            last["text"].as_str().unwrap(),
            &faustiand::projects::Seqs::default(),
        )
    });
    assert_eq!(again, faustiand::projects::lines::Turn::default());
    assert_eq!(drafts().len(), 51);
}

/// `op` `item.answer` with `args` on a team connection opened with `token`, as `faustiand mcp`
/// opens one: the hub's answer to it.
#[cfg(unix)]
async fn team_answer(root: &Root, token: &str, args: Value) -> Value {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
    let address = faustiand::team::address(root.path(), &root.address());
    let io = faustian_link::transport::Target::from(address)
        .dial()
        .await
        .unwrap()
        .io;
    let (r, mut w) = tokio::io::split(io);
    let mut r = tokio::io::BufReader::new(r);
    w.write_all(format!("{}\n", json!({"token": token})).as_bytes())
        .await
        .unwrap();
    let mut hello = String::new();
    r.read_line(&mut hello).await.unwrap();
    let call = json!({"id": 1, "op": "item.answer", "args": args});
    w.write_all(format!("{call}\n").as_bytes()).await.unwrap();
    let mut answer = String::new();
    r.read_line(&mut answer).await.unwrap();
    serde_json::from_str(&answer).unwrap_or_else(|e| panic!("{e}: {hello} {answer}"))
}

/// The user answers the question an item's agent asked (`ITEM: ask:`), as v2's `item.answer`
/// takes it: the item's question is gone from its runtime and its log says it was answered;
/// the answer goes to the item's last worker chat once, as Faustian's message labelled
/// `▣ <the item's title>`, and the answer says where (`sent`). An item with no worker chat
/// sends nothing (`sent: null`); its question is answered all the same. An empty answer is
/// refused and the question stays open. The item's agent never answers its own question: no
/// tool of its answers one, nor an `ITEM:` line, and the hub refuses `item.answer` to anyone
/// but the user (its team connection, an MCP connection) in v2's words, "not allowed: only the
/// user answers". The user answers in the hub's proven window: the CLI, and a `ui` that only read
/// the cookie, are refused `proven_window_only` (plan/19-pencere-kaniti-tr.md §3).
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn an_items_question_is_answered_and_the_answer_goes_to_its_agent_once() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let repo = in_git(&base);
    let items = repo.join(".faustian/project/items");
    let runtime_file = base.join("home/.faustian/projects/fixt01/runtime.json");
    let question = |id: &str| -> Value {
        let r: Value = serde_json::from_slice(&std::fs::read(&runtime_file).unwrap()).unwrap();
        r["items"][id]["question"].clone()
    };
    let last_log = |id: &str| -> Value {
        let log = std::fs::read_to_string(items.join(format!("{id}.log.jsonl"))).unwrap();
        let mut last: Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
        last.as_object_mut().unwrap().remove("at");
        last
    };
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    c.call_raw("project.list", json!({"folders": [repo.to_string_lossy()]}))
        .await
        .unwrap();
    let started = c
        .call_raw("item.start", json!({"item": "m0n1p2", "account": "claude"}))
        .await
        .unwrap();
    let chat = started["chat"].as_str().unwrap().to_string();
    agent_answers(&c, &chat, "You are working on item 3.2").await;
    agent_says(&c, &chat, "First this.\nITEM: ask: Which colour?").await;
    let mut check = tokio::time::interval(Duration::from_millis(100));
    tokio::time::timeout(Duration::from_secs(15), async {
        while question("m0n1p2")["text"] != "Which colour?" {
            check.tick().await;
        }
    })
    .await
    .expect("the agent's question is the item's");
    let asked = last_log("m0n1p2");
    assert_eq!(asked["kind"], "question", "{asked}");

    // An empty answer answers nothing: refused, the question stays open.
    for empty in ["", "  \n\t "] {
        let e = c
            .call_raw("item.answer", json!({"item": "m0n1p2", "answer": empty}))
            .await
            .unwrap_err();
        assert!(e.to_string().contains("an answer is needed"), "{e:?}");
        assert_eq!(question("m0n1p2")["text"], "Which colour?");
        assert_eq!(last_log("m0n1p2"), asked);
    }
    // Its agent cannot answer it: none of its tools is `item.answer`, and an `ITEM: answer:`
    // line is no line it may write; the question stays open.
    let tools = agent_says(&c, &chat, "team-tools").await;
    let names = tools
        .split_once(" [tools ")
        .and_then(|(_, t)| t.strip_suffix(']'))
        .unwrap_or_else(|| panic!("{tools}"));
    for name in names.split(',') {
        let op = faustian_proto::OPS.iter().find(|o| o.tool == Some(name));
        assert!(op.is_some_and(|o| o.name != "item.answer"), "{name}");
    }
    agent_says(&c, &chat, "Myself.\nITEM: answer: Blue.").await;
    assert_eq!(question("m0n1p2")["text"], "Which colour?");
    assert_eq!(last_log("m0n1p2"), asked);
    // Nor by a way in added later: the hub refuses `item.answer` to anyone but the user, in
    // v2's words: on its own team connection (its token, as the stand-in wrote its MCP servers
    // in its worktree), and on the hub's socket as an MCP connection.
    let token = {
        let servers: Value = serde_json::from_str(
            &std::fs::read_to_string(Path::new(started["cwd"].as_str().unwrap()).join("mcp.json"))
                .unwrap(),
        )
        .unwrap();
        servers[0]["env"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["name"] == "FAUSTIAN_TEAM_TOKEN")
            .and_then(|e| e["value"].as_str())
            .unwrap()
            .to_string()
    };
    let team = team_answer(&root, &token, json!({"item": "m0n1p2", "answer": "Blue."})).await;
    assert_eq!(
        (&team["error"]["code"], &team["error"]["message"]),
        (
            &json!("item_answer_user_only"),
            &json!("not allowed: only the user answers")
        ),
        "{team}"
    );
    let mut o = opts(&root, &base.join("home"));
    o.link.role = Role::Mcp;
    let mcp = HubClient::connect(o).await.unwrap();
    match mcp
        .call_raw("item.answer", json!({"item": "m0n1p2", "answer": "Blue."}))
        .await
    {
        Err(LinkError::Hub {
            message,
            detail: Some(d),
            ..
        }) => assert_eq!(
            (d["code"].as_str(), message.as_str()),
            (
                Some("item_answer_user_only"),
                "not allowed: only the user answers"
            )
        ),
        other => panic!("an MCP connection answered: {other:?}"),
    }
    mcp.close().await;
    for role in [Role::Cli, Role::Ui] {
        let mut o = opts(&root, &base.join("home"));
        o.link.role = role;
        let other = HubClient::connect(o).await.unwrap();
        match other
            .call_raw("item.answer", json!({"item": "m0n1p2", "answer": "Blue."}))
            .await
        {
            Err(LinkError::Hub {
                detail: Some(d), ..
            }) => assert_eq!(d["code"], "proven_window_only", "{role:?}"),
            other => panic!("{role:?} answered: {other:?}"),
        }
        other.close().await;
    }
    assert_eq!(question("m0n1p2")["text"], "Which colour?");
    assert_eq!(last_log("m0n1p2"), asked);

    let answered = c
        .call_raw("item.answer", json!({"item": "m0n1p2", "answer": "Blue."}))
        .await
        .unwrap();
    assert_eq!(
        answered,
        json!({"sent": {"chat": chat, "resumed": "open"}}),
        "{answered}"
    );
    assert_eq!(agent_answers(&c, &chat, "Blue.").await, "echo: Blue.");
    assert_eq!(question("m0n1p2"), Value::Null);
    assert_eq!(last_log("m0n1p2"), json!({"by": "user", "kind": "answer"}));
    let page = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 50}))
        .await
        .unwrap();
    let sent: Vec<&Value> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "user" && i["text"] == "Blue.")
        .collect();
    assert_eq!(sent.len(), 1, "sent once: {page}");
    assert_eq!(sent[0]["label"], "▣ Write the status");

    // An item no chat worked on: no one to tell.
    let no_chat = c
        .call_raw("item.answer", json!({"item": "a1b2c3", "answer": "Yes."}))
        .await
        .unwrap();
    assert_eq!(no_chat, json!({"sent": null}));
    assert_eq!(question("a1b2c3"), Value::Null);
    assert_eq!(last_log("a1b2c3"), json!({"by": "user", "kind": "answer"}));
    let page = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 50}))
        .await
        .unwrap();
    let users = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "user")
        .count();
    assert_eq!(users, 5, "only the answer was sent: {page}");
    stop(c, &root).await;
}

/// An item's decisions are the owner's (vcr45a, plan/19-pencere-kaniti-tr.md §3): accepting,
/// reopening and dropping it, by their own ops or by `item.setStatus` to accepted, reopened or
/// dropped. Only the hub's proven window makes them. The CLI, a `ui` that only read the cookie
/// (an agent with a shell can), an outside client and an MCP connection are refused
/// `proven_window_only` with the op, and no item file nor log changes. A status that decides
/// nothing (done, toReview, running, todo) stays open to the CLI, as before.
#[tokio::test(flavor = "multi_thread")]
async fn an_items_decisions_are_the_proven_windows_only() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out(&base);
    let items = base.join("repo/.faustian/project/items");
    let all = || {
        let mut files: Vec<(String, Vec<u8>)> = std::fs::read_dir(&items)
            .unwrap()
            .map(|e| {
                let p = e.unwrap().path();
                (
                    p.file_name().unwrap().to_string_lossy().into_owned(),
                    std::fs::read(&p).unwrap(),
                )
            })
            .collect();
        files.sort();
        files
    };
    let status = |id: &str| {
        let text = std::fs::read_to_string(items.join(format!("{id}.md"))).unwrap();
        text.lines()
            .find_map(|l| l.strip_prefix("status: "))
            .unwrap()
            .to_string()
    };
    let decisions = [
        ("item.accept", json!({"item": "t6v7w8"})),
        (
            "item.reopen",
            json!({"item": "a1b2c3", "comment": "Not yet."}),
        ),
        (
            "item.drop",
            json!({"item": "m0n1p2", "comment": "Not needed."}),
        ),
        (
            "item.setStatus",
            json!({"item": "d4e5f6", "status": "accepted"}),
        ),
        (
            "item.setStatus",
            json!({"item": "d4e5f6", "status": "dropped"}),
        ),
        (
            "item.setStatus",
            json!({"item": "d4e5f6", "status": "reopened", "comment": "Again."}),
        ),
    ];
    let root = Root::from_flag(base.join("data"));
    let app = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let before = all();
    for role in [Role::Cli, Role::Ui, Role::Client, Role::Mcp] {
        let mut o = opts(&root, &base.join("home"));
        o.link.role = role;
        let other = HubClient::connect(o).await.unwrap();
        for (op, args) in &decisions {
            match other.call_raw(op, args.clone()).await {
                Err(LinkError::Hub {
                    code,
                    detail: Some(d),
                    ..
                }) => assert_eq!(
                    (code, &d["code"], &d["args"]),
                    (
                        Some(ErrorCode::Refused),
                        &json!("proven_window_only"),
                        &json!({"op": op})
                    ),
                    "{op} {args} as {role:?}"
                ),
                other => panic!("{op} {args} as {role:?}: {other:?}"),
            }
        }
        other.close().await;
    }
    assert!(
        all() == before,
        "a refused decision changed an item's files"
    );

    // A status that decides nothing stays the CLI's.
    let mut o = opts(&root, &base.join("home"));
    o.link.role = Role::Cli;
    let cli = HubClient::connect(o).await.unwrap();
    for to in ["done", "toReview", "running"] {
        cli.call_raw("item.setStatus", json!({"item": "d4e5f6", "status": to}))
            .await
            .unwrap_or_else(|e| panic!("{to}: {e:?}"));
        assert_eq!(status("d4e5f6"), to);
    }
    cli.close().await;

    // The proven window makes each.
    for ((op, args), to) in decisions.iter().zip([
        "accepted", "reopened", "dropped", "accepted", "dropped", "reopened",
    ]) {
        app.call_raw(op, args.clone())
            .await
            .unwrap_or_else(|e| panic!("{op} {args}: {e:?}"));
        assert_eq!(status(args["item"].as_str().unwrap()), to, "{op} {args}");
    }
    stop(app, &root).await;
}

/// `project.forget`, as v2's `forget` takes a project off the list (the Projeler page's
/// "Projeyi kaldır" with its box for the files unticked): no file is deleted, its runtime file
/// says `hidden` and keeps the rest, the list no longer has it and hears so
/// (`projects.changed`), even with its folder given, nor by a hub started again. Making a
/// project in its folder again brings it back as it was (`restored`), its title and items with
/// it, never written over. The app's only (`project_forget_ui_only`, v2's words); one that is not
/// there is `project_missing`. A personal project taken off the list keeps its files too. (v2's
/// shell-leftovers test, its project.forget part: testing/oracle/units.json.)
#[tokio::test(flavor = "multi_thread")]
async fn a_project_is_taken_off_the_list_with_its_files_kept_and_comes_back_as_it_was() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out(&base);
    let (repo, home) = (base.join("repo"), base.join("home"));
    let runtime_file = home.join(".faustian/projects/fixt01/runtime.json");
    let files = || {
        let mut all = std::collections::BTreeMap::new();
        let mut dirs = vec![repo.join(".faustian/project")];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    dirs.push(p);
                } else {
                    all.insert(p.clone(), std::fs::read(&p).unwrap());
                }
            }
        }
        all
    };
    let runtime =
        || -> Value { serde_json::from_slice(&std::fs::read(&runtime_file).unwrap()).unwrap() };
    let (files_before, runtime_before) = (files(), runtime());
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &home))).await.unwrap();
    let mut kinds = serde_json::Map::new();
    kinds.insert("kinds".into(), json!(["projects.changed"]));
    let (_, mut events) = c.subscribe(Subscription::events(kinds)).await.unwrap();
    let folders = json!([repo.to_string_lossy()]);
    let listed = |c: &HubClient| {
        let c = c.clone();
        let folders = folders.clone();
        async move {
            c.call_raw("project.list", json!({"folders": folders}))
                .await
                .unwrap()
                .to_string()
                .contains("fixt01")
        }
    };
    assert!(listed(&c).await);
    let before = c
        .call_raw("project.snapshot", json!({"project": "fixt01"}))
        .await
        .unwrap();
    let (items_before, title_before) = (before["items"].clone(), before["title"].clone());
    assert!(title_before.as_str().is_some_and(|t| t != "Another"));
    settled(&mut events).await;
    let code = |r: Result<Value, LinkError>| match r {
        Err(LinkError::Hub {
            message, detail, ..
        }) => (message, detail.unwrap_or_default()["code"].clone()),
        other => panic!("not refused: {other:?}"),
    };

    // Only the app takes one off the list: the CLI, an agent's connection and another client
    // are refused, in v2's words, and nothing changes.
    for role in [Role::Cli, Role::Mcp, Role::Client] {
        let mut o = opts(&root, &home);
        o.link.role = role;
        let other = HubClient::connect(o).await.unwrap();
        let r = other
            .call_raw("project.forget", json!({"project": "fixt01"}))
            .await;
        assert_eq!(
            code(r),
            (
                "not allowed: only the user removes projects from the list".into(),
                json!("project_forget_ui_only")
            ),
            "{role:?}"
        );
        other.close().await;
    }
    assert_eq!(runtime(), runtime_before);

    // Off the list: every file kept, the runtime the same but hidden; the list hears of it.
    let gone = c
        .call_raw("project.forget", json!({"project": "fixt01"}))
        .await
        .unwrap();
    assert_eq!(
        gone,
        json!({"id": "fixt01", "folder": plain_text(&repo), "kept": true})
    );
    assert!(files() == files_before, "no project file changed");
    let mut hidden = runtime_before.clone();
    hidden["hidden"] = json!(true);
    assert_eq!(runtime(), hidden);
    let mut said = Vec::new();
    while let Some(e) = told(&mut events, Duration::from_secs(10)).await {
        said.push(e.clone());
        if e["project"] == "fixt01" {
            break;
        }
    }
    assert!(
        said.iter().any(|e| e["project"] == "fixt01"),
        "the list hears of it: {said:?}"
    );
    assert!(!listed(&c).await, "not listed, even with its folder given");
    let r = c
        .call_raw("project.forget", json!({"project": "fixt01"}))
        .await;
    assert_eq!(code(r).1, "project_missing");
    // Nor by a hub started again.
    drop(events);
    stop(c, &root).await;
    let c = HubClient::connect(ui(opts(&root, &home))).await.unwrap();
    assert!(!listed(&c).await, "not listed by a hub started again");

    // Made again in its folder: back as it was, its items with it.
    let back = c
        .call_raw(
            "project.create",
            json!({"folder": repo.to_string_lossy(), "title": "Another"}),
        )
        .await
        .unwrap();
    assert_eq!(
        (&back["id"], &back["restored"], &back["title"]),
        (&json!("fixt01"), &json!(true), &title_before),
        "back as it was, its title not written over"
    );
    assert_eq!(back["items"], items_before);
    // Its folder written again as the hub and v2 say it (on Windows without the `\\?\` the
    // fixture's was laid out with).
    let mut again = runtime_before.clone();
    again["folder"] = json!(plain_text(&repo));
    assert_eq!(runtime(), again);
    assert!(files() == files_before);
    assert!(listed(&c).await);

    // A personal project (its files in the home's .faustian/projects/<id>): taken off the list,
    // its files are kept too.
    let blog = base.join("blog");
    std::fs::create_dir_all(&blog).unwrap();
    let mine = c
        .call_raw(
            "project.create",
            json!({"folder": blog.to_string_lossy(), "title": "Blog", "personal": true}),
        )
        .await
        .unwrap();
    let id = mine["id"].as_str().unwrap().to_string();
    let own = home.join(".faustian/projects").join(&id);
    assert!(
        own.join("project.json").is_file(),
        "a personal project's files"
    );
    let kept_before: Vec<_> = std::fs::read_dir(own.join("items"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    c.call_raw("project.forget", json!({"project": id}))
        .await
        .unwrap();
    assert!(own.join("project.json").is_file(), "kept");
    let kept_after: Vec<_> = std::fs::read_dir(own.join("items"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(kept_after, kept_before, "its items kept");
    let list = c.call_raw("project.list", json!({})).await.unwrap();
    assert!(!list.to_string().contains(&id), "off the list: {list}");
    stop(c, &root).await;
}

/// `project.delete`, as v2's `remove` deletes a project after the user said yes: only its own
/// files go, its `.faustian/project` (and the `.faustian` around it when nothing else is in it),
/// or a personal project's folder in the home, and its runtime folder there; the folder's other
/// files stay, and the other projects. The app's only (`project_delete_ui_only`, v2's words);
/// one that is not there is `project_missing`; a link where its folder should be is not
/// followed. The list says it is gone (`projects.changed`).
#[tokio::test(flavor = "multi_thread")]
async fn a_project_is_deleted_as_v2_deletes_it_its_own_files_only() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out(&base);
    let (repo, home) = (base.join("repo"), base.join("home"));
    std::fs::write(repo.join("README.md"), "kept").unwrap();
    std::fs::create_dir_all(repo.join(".faustian/attachments")).unwrap();
    std::fs::write(repo.join(".faustian/attachments/a.txt"), "kept").unwrap();
    let runtimes = home.join(".faustian/projects");
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &home))).await.unwrap();
    let mut kinds = serde_json::Map::new();
    kinds.insert("kinds".into(), json!(["projects.changed"]));
    let (_, mut events) = c.subscribe(Subscription::events(kinds)).await.unwrap();
    c.call_raw("project.list", json!({"folders": [repo.to_string_lossy()]}))
        .await
        .unwrap();
    settled(&mut events).await;
    let code = |r: Result<Value, LinkError>| match r {
        Err(LinkError::Hub { detail, .. }) => detail.unwrap_or_default()["code"].clone(),
        other => panic!("not refused: {other:?}"),
    };

    // Only the app deletes one: the CLI, an agent's connection and another client are refused,
    // and nothing goes.
    for role in [Role::Cli, Role::Mcp, Role::Client] {
        let mut o = opts(&root, &home);
        o.link.role = role;
        let other = HubClient::connect(o).await.unwrap();
        let r = other
            .call_raw("project.delete", json!({"project": "fixt01"}))
            .await;
        assert_eq!(code(r), "project_delete_ui_only", "{role:?}");
        other.close().await;
    }
    assert!(repo.join(".faustian/project/project.json").is_file());

    // In the repository: its .faustian/project and its runtime folder go; the attachments, the
    // folder's own file and another project's runtime stay.
    let gone = c
        .call_raw("project.delete", json!({"project": "fixt01"}))
        .await
        .unwrap();
    assert_eq!(gone, json!({"id": "fixt01", "folder": plain_text(&repo)}));
    assert!(!repo.join(".faustian/project").exists());
    assert!(repo.join(".faustian/attachments/a.txt").is_file());
    assert_eq!(
        std::fs::read_to_string(repo.join("README.md")).unwrap(),
        "kept"
    );
    assert!(!runtimes.join("fixt01").exists());
    assert!(runtimes.join("hid001/runtime.json").is_file());
    let mut said = Vec::new();
    while let Some(e) = told(&mut events, Duration::from_secs(10)).await {
        said.push(e.clone());
        if e["project"] == "fixt01" {
            break;
        }
    }
    assert!(
        said.iter().any(|e| e["project"] == "fixt01"),
        "the list hears of it: {said:?}"
    );
    let list = c
        .call_raw("project.list", json!({"folders": [repo.to_string_lossy()]}))
        .await
        .unwrap();
    assert!(!list.to_string().contains("fixt01"), "{list}");
    let r = c
        .call_raw("project.delete", json!({"project": "fixt01"}))
        .await;
    assert_eq!(code(r), "project_missing");

    // Its .faustian made by it alone goes with it; a personal one's folder in the home goes,
    // the folder it is for stays.
    let fresh = base.join("fresh");
    let solo = base.join("solo");
    for f in [&fresh, &solo] {
        std::fs::create_dir_all(f).unwrap();
        std::fs::write(f.join("notes.txt"), "kept").unwrap();
    }
    for (folder, personal) in [(&fresh, false), (&solo, true)] {
        let made = c
            .call_raw(
                "project.create",
                json!({"folder": folder.to_string_lossy(), "title": "Made", "personal": personal}),
            )
            .await
            .unwrap();
        let id = made["id"].as_str().unwrap().to_string();
        let dir = std::path::PathBuf::from(made["dir"].as_str().unwrap());
        assert!(dir.join("project.json").is_file());
        c.call_raw("project.delete", json!({"project": id}))
            .await
            .unwrap();
        assert!(!dir.exists(), "{dir:?}");
        assert!(!runtimes.join(&id).exists());
        assert!(!folder.join(".faustian").exists(), "{folder:?}");
        assert_eq!(
            std::fs::read_to_string(folder.join("notes.txt")).unwrap(),
            "kept"
        );
    }

    // A link where its .faustian/project, or its .faustian, should be: not a project, nothing
    // where it points is deleted.
    #[cfg(unix)]
    {
        let elsewhere = base.join("elsewhere/.faustian/project");
        std::fs::create_dir_all(elsewhere.join("items")).unwrap();
        std::fs::write(
            elsewhere.join("project.json"),
            r#"{"v":1,"id":"else01","title":"Else"}"#,
        )
        .unwrap();
        let by_project = base.join("by-project");
        std::fs::create_dir_all(by_project.join(".faustian")).unwrap();
        std::os::unix::fs::symlink(&elsewhere, by_project.join(".faustian/project")).unwrap();
        let by_faustian = base.join("by-faustian");
        std::fs::create_dir_all(&by_faustian).unwrap();
        std::os::unix::fs::symlink(
            base.join("elsewhere/.faustian"),
            by_faustian.join(".faustian"),
        )
        .unwrap();
        for folder in [&by_project, &by_faustian] {
            let f = folder.to_string_lossy();
            let r = c
                .call_raw("project.delete", json!({"project": f, "folders": [f]}))
                .await;
            assert_eq!(code(r), "project_missing", "{folder:?}");
            assert!(elsewhere.join("project.json").is_file(), "{folder:?}");
        }
        assert!(by_project.join(".faustian/project").is_symlink());
        assert!(by_faustian.join(".faustian").is_symlink());
    }
    stop(c, &root).await;
}

/// `project.commit`, as v2's `commit` commits a project: only its `.faustian/project/`, with a
/// message naming what changed (an item's new status, items added), and nothing else of the
/// user's: a change they staged stays staged and out of the commit, one they did not stage
/// stays unstaged. Nothing changed is `committed: false`, no commit. Git runs as the user runs
/// it: their hooks run, and a hook that stops it, or git not knowing who commits, is refused in
/// plain words (`project_commit_refused` with git's last line as `said`,
/// `project_commit_identity`), the index left as it was. The user's only, in v2's words
/// (`proven_window_only` on a hub connection but the proven window's, `project_commit_user_only`
/// on an agent's);
/// a personal project is `project_commit_personal`, one in no repository
/// `project_commit_no_repo`. Faustian makes no commit by itself.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_projects_files_are_committed_as_v2_commits_them_and_nothing_else() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out(&base);
    let (repo, home) = (base.join("repo"), base.join("home"));
    let items = repo.join(".faustian/project/items");
    std::fs::write(repo.join("README.md"), "first\n").unwrap();
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "first"]);
    // The repository's own identity, as the user's: the hub reads no settings of the machine's.
    git(&repo, &["config", "user.email", "t@example.invalid"]);
    git(&repo, &["config", "user.name", "Tester"]);
    let commits = || git(&repo, &["rev-list", "--count", "HEAD"]);
    let staged = || git(&repo, &["diff", "--cached", "--name-only"]);
    let unstaged = || git(&repo, &["diff", "--name-only"]);
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &home))).await.unwrap();
    c.call_raw("project.list", json!({"folders": [repo.to_string_lossy()]}))
        .await
        .unwrap();
    let refused = |r: Result<Value, LinkError>| match r {
        Err(LinkError::Hub {
            message, detail, ..
        }) => (message, Value::Object(detail.unwrap_or_default())),
        other => panic!("not refused: {other:?}"),
    };
    let commit = || c.call_raw("project.commit", json!({"project": "fixt01"}));

    // Nothing changed: nothing to commit, no commit.
    assert_eq!(
        commit().await.unwrap(),
        json!({"committed": false, "message": ""})
    );
    assert_eq!(commits(), "1");

    // An item's status changed, an item added; the user staged a file of their own and changed
    // another without staging it.
    let status = items.join("m0n1p2.md");
    let text = std::fs::read_to_string(&status).unwrap();
    std::fs::write(&status, text.replace("status: done", "status: accepted")).unwrap();
    std::fs::write(
        items.join("n3w001.md"),
        "---\nid: n3w001\nparent: g0al00\norder: zz\ntitle: \"New\"\nstatus: todo\n---\n",
    )
    .unwrap();
    std::fs::write(repo.join("unrelated.txt"), "mine\n").unwrap();
    git(&repo, &["add", "unrelated.txt"]);
    std::fs::write(repo.join("README.md"), "changed\n").unwrap();

    // Only the user commits, from the proven window (plan/19-pencere-kaniti-tr.md §3): the CLI,
    // another client on the hub and a window that did not start the hub are refused
    // `proven_window_only`; an agent's MCP connection in v2's words.
    let not_the_window = "Only the Faustian window that started the hub may do this. Approve it in the Faustian \
         window.";
    for (role, code, message) in [
        (Role::Cli, "proven_window_only", not_the_window),
        (Role::Client, "proven_window_only", not_the_window),
        (Role::Ui, "proven_window_only", not_the_window),
        (
            Role::Mcp,
            "project_commit_user_only",
            "not allowed: only the user commits",
        ),
    ] {
        let mut o = opts(&root, &home);
        o.link.role = role;
        let other = HubClient::connect(o).await.unwrap();
        let (said, d) = refused(
            other
                .call_raw("project.commit", json!({"project": "fixt01"}))
                .await,
        );
        assert_eq!(
            (said.as_str(), d["code"].as_str()),
            (message, Some(code)),
            "{role:?}"
        );
        other.close().await;
    }
    assert_eq!(commits(), "1");

    // A hook of the repository's that stops it: git's own last line beside plain words, no
    // commit, the index as it was.
    let hooks = repo.join(".git/hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    let hook = hooks.join("pre-commit");
    std::fs::write(
        &hook,
        "#!/bin/sh\necho 'no commits on Fridays' >&2\nexit 1\n",
    )
    .unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (message, d) = refused(commit().await);
    assert!(
        message.starts_with("git did not commit the project's files: a hook"),
        "{message}"
    );
    assert_eq!(
        d,
        json!({"code": "project_commit_refused",
            "args": {"project": "fixt01", "said": "no commits on Fridays"}})
    );
    assert_eq!(commits(), "1");
    let before = (
        "unrelated.txt".to_string(),
        ".faustian/project/items/m0n1p2.md\nREADME.md".to_string(),
    );
    assert_eq!((staged(), unstaged()), before);

    // Git not knowing who commits: said so, the index as it was.
    std::fs::remove_file(&hook).unwrap();
    git(&repo, &["config", "user.name", ""]);
    let (message, d) = refused(commit().await);
    assert!(
        message.starts_with("git does not know who commits here"),
        "{message}"
    );
    assert_eq!(
        d,
        json!({"code": "project_commit_identity", "args": {"project": "fixt01"}})
    );
    assert_eq!(commits(), "1");
    assert_eq!((staged(), unstaged()), before);

    // Committed, its hooks run: only the project's files, with v2's message; the user's staged
    // file stays staged, their other change unstaged.
    git(&repo, &["config", "user.name", "Tester"]);
    let ran = base.join("hook-ran");
    std::fs::write(
        &hook,
        format!("#!/bin/sh\ntouch '{}'\n", ran.to_string_lossy()),
    )
    .unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    let done = commit().await.unwrap();
    assert_eq!(
        done,
        json!({"committed": true, "message": "Write the status: accepted; 1 item added\n\n\
            Work items of \"Örnek proje: v2 ile aynı okuma\", committed from Faustian.\n\n\
            - Write the status: accepted\n- 1 item added"})
    );
    assert!(ran.is_file(), "the repository's hook ran");
    assert_eq!(commits(), "2");
    assert_eq!(
        git(&repo, &["log", "-1", "--format=%B"]),
        done["message"].as_str().unwrap()
    );
    let files = git(&repo, &["show", "--name-only", "--format=", "HEAD"]);
    assert_eq!(
        files,
        ".faustian/project/items/m0n1p2.md\n.faustian/project/items/n3w001.md"
    );
    assert_eq!(
        (staged(), unstaged()),
        ("unrelated.txt".into(), "README.md".into())
    );
    assert_eq!(
        git(&repo, &["status", "--porcelain", "--", ".faustian"]),
        ""
    );

    // Again: nothing to commit.
    assert_eq!(
        commit().await.unwrap(),
        json!({"committed": false, "message": ""})
    );
    assert_eq!(commits(), "2");

    // A personal project, one in no repository: nothing to commit there, said so.
    let (solo, loose) = (base.join("solo"), base.join("loose"));
    for (folder, personal, code) in [
        (&solo, true, "project_commit_personal"),
        (&loose, false, "project_commit_no_repo"),
    ] {
        std::fs::create_dir_all(folder).unwrap();
        let made = c
            .call_raw(
                "project.create",
                json!({"folder": folder.to_string_lossy(), "title": "Made", "personal": personal}),
            )
            .await
            .unwrap();
        let id = made["id"].as_str().unwrap();
        let (_, d) = refused(c.call_raw("project.commit", json!({"project": id})).await);
        assert_eq!(d["code"], code, "{d}");
    }
    assert_eq!(commits(), "2");
    stop(c, &root).await;
}

/// The last chat row of item `id` in the runtime file `file`.
#[cfg(unix)]
fn last_row(file: &Path, id: &str) -> Value {
    let r: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    r["items"][id]["chats"]
        .as_array()
        .and_then(|l| l.last().cloned())
        .unwrap_or(Value::Null)
}

/// The stand-in agent's process id, as it wrote it in its folder.
#[cfg(unix)]
fn stub_pid(folder: &Path) -> u32 {
    std::fs::read_to_string(folder.join("stub.pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

/// Chat `chat`'s page now (its last 50 items).
#[cfg(unix)]
async fn page(c: &HubClient, chat: &str) -> Value {
    c.call_raw("chat.page", json!({"chat": chat, "tail": 50}))
        .await
        .unwrap()
}

/// v2's workitems-close, its first scene (checks 5–9, 16, 18): an item's agent says done; its
/// chat is closed no sooner than v2's 1.5 s after its last
/// words, its agent ends, and its session id stays on the item's row. Opened again (Sürdür,
/// `item.continue`), it is the same chat with the same session and waits for the user: nothing
/// is sent to it. A follow-up there does not close it, as its item did not finish again: an
/// item's chat finished after it is closed, and it stays open.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_finished_items_chat_closes_after_its_last_words_and_opens_again_waiting() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let repo = in_git(&base);
    let worktree = repo.join(".faustian/worktrees/m0n1p2");
    let runtime_file = base.join("home/.faustian/projects/fixt01/runtime.json");
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let mut kinds = serde_json::Map::new();
    kinds.insert("kinds".into(), json!(["projects.changed"]));
    let (_, mut events) = c.subscribe(Subscription::events(kinds)).await.unwrap();
    c.call_raw("project.list", json!({"folders": [repo.to_string_lossy()]}))
        .await
        .unwrap();
    let started = c
        .call_raw("item.start", json!({"item": "m0n1p2", "account": "claude"}))
        .await
        .unwrap();
    let a = started["chat"].as_str().unwrap().to_string();
    agent_answers(&c, &a, "You are working on item 3.2").await;
    let agent = stub_pid(&worktree);
    let session = last_row(&runtime_file, "m0n1p2")["sessionId"]
        .as_str()
        .unwrap_or("")
        .to_string();
    assert!(session.starts_with("stub-"), "{session:?}");
    settled(&mut events).await;

    // 5–9: its agent says done (the review's message is Faustian's, so the chat is not the
    // user's); closed a moment after its last words, its agent stopped, its session kept.
    c.call_raw(
        "item.reopen",
        json!({"item": "m0n1p2", "comment": "Fixed.\nITEM: done: Fixed it."}),
    )
    .await
    .unwrap();
    until_status(&c, "m0n1p2", "toReview").await;
    let said = page(&c, &a).await;
    let last_words = said["items"]
        .as_array()
        .unwrap()
        .iter()
        .rfind(|i| i["kind"] == "agent")
        .unwrap()
        .clone();
    assert!(
        last_words["text"]
            .as_str()
            .unwrap()
            .ends_with("ITEM: done: Fixed it."),
        "{last_words}"
    );
    until_closed(&c, &a).await;
    let row = last_row(&runtime_file, "m0n1p2");
    let (closed, spoke) = (
        row["closed"].as_u64().unwrap(),
        last_words["time"].as_u64().unwrap(),
    );
    // v2's CLOSE_AFTER_MS: the moment its last words are seen for.
    let after = 1500;
    assert!(
        closed >= spoke + after,
        "closed {} ms after its last words, before {after}",
        closed.saturating_sub(spoke)
    );
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(agent) {
            check.tick().await;
        }
    })
    .await
    .expect("its agent ends");
    assert_eq!(row["sessionId"], json!(session), "{row}");

    // 16: opened again, the same chat and session, and it waits for the user: idle, nothing
    // sent to it since the review's message.
    let opened = c
        .call_raw("item.continue", json!({"item": "m0n1p2"}))
        .await
        .unwrap();
    assert_eq!(
        (&opened["chat"], &opened["resumed"], &opened["sessionId"]),
        (&json!(a), &json!("reopened"), &json!(session)),
        "{opened}"
    );
    let mut now = Value::Null;
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            now = page(&c, &a).await;
            if now["meta"]["state"] == "idle" {
                return;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("not idle: {now}"));
    let last_user = now["items"]
        .as_array()
        .unwrap()
        .iter()
        .rfind(|i| i["kind"] == "user")
        .unwrap()
        .clone();
    assert!(
        last_user["text"].as_str().unwrap().starts_with("Fixed."),
        "something was sent to it: {last_user}"
    );

    // 18: the user's follow-up there does not close it: its item did not finish again. An
    // item's chat finished after it is closed (each is looked at a moment after its turn), and
    // it is still open.
    agent_says(&c, &a, "Bir de şunu sor: hazır mı?").await;
    let other = c
        .call_raw("item.start", json!({"item": "t6v7w8", "account": "claude"}))
        .await
        .unwrap();
    let b = other["chat"].as_str().unwrap().to_string();
    agent_answers(&c, &b, "You are working on item").await;
    settled(&mut events).await;
    c.call_raw(
        "item.reopen",
        json!({"item": "t6v7w8", "comment": "Go.\nITEM: done: Read it."}),
    )
    .await
    .unwrap();
    until_status(&c, "t6v7w8", "toReview").await;
    until_closed(&c, &b).await;
    assert!(open_chats(&c).await.contains(&a), "the follow-up closed it");
    stop(c, &root).await;
}

/// v2's workitems-close, its later scenes (checks 21–32): an item set done while its agent's
/// turn waits on a permission card is not closed (an item's chat finished after it is), and
/// is closed once the permission is answered and the turn ends; one whose agent asks the user
/// (`faustian-choices`) at the end, one the user wrote to while it finished, and one finished
/// with the setting off stay open (idle); a chat started for no item stays open though it says
/// `ITEM: done`; only the finished items' chats were closed.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_finished_items_chat_waits_for_its_turn_and_stays_open_while_it_is_the_users() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let repo = in_git(&base);
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let mut kinds = serde_json::Map::new();
    kinds.insert("kinds".into(), json!(["projects.changed"]));
    let (_, mut events) = c.subscribe(Subscription::events(kinds)).await.unwrap();
    c.call_raw("project.list", json!({"folders": [repo.to_string_lossy()]}))
        .await
        .unwrap();
    let titles = [
        "Ödeme adımı",
        "Giriş sayfası",
        "Kargo seçimi",
        "Fatura ekranı",
        "Profil sayfası",
    ];
    let made = c
        .call_raw(
            "items.create",
            json!({"project": "fixt01", "parent": "g0al00",
                "items": titles.iter().map(|t| json!({"title": t})).collect::<Vec<_>>()}),
        )
        .await
        .unwrap();
    let id = |title: &str| -> String {
        made["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["title"] == title)
            .unwrap_or_else(|| panic!("no {title}: {made}"))["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let start = |item: String| {
        let c = &c;
        async move {
            let r = c
                .call_raw("item.start", json!({"item": item, "account": "claude"}))
                .await
                .unwrap();
            let chat = r["chat"].as_str().unwrap().to_string();
            agent_answers(c, &chat, "You are working on item").await;
            chat
        }
    };
    let reopen = |item: String, comment: &'static str| {
        let c = &c;
        async move {
            c.call_raw("item.reopen", json!({"item": item, "comment": comment}))
                .await
                .unwrap();
        }
    };
    let state = |chat: String| {
        let c = &c;
        async move {
            page(c, &chat).await["meta"]["state"]
                .as_str()
                .unwrap_or("")
                .to_string()
        }
    };
    let mut check = tokio::time::interval(Duration::from_millis(50));

    // 21–23: sent back with a permission to ask, the item set done while the card is open: not
    // closed, though an item's chat finished after it is.
    let odeme = start(id("Ödeme adımı")).await;
    settled(&mut events).await;
    reopen(id("Ödeme adımı"), "permission please").await;
    tokio::time::timeout(Duration::from_secs(20), async {
        while state(odeme.clone()).await != "permission" {
            check.tick().await;
        }
    })
    .await
    .expect("its agent asks permission");
    c.call_raw(
        "item.setStatus",
        json!({"item": id("Ödeme adımı"), "status": "done"}),
    )
    .await
    .unwrap();
    until_status(&c, &id("Ödeme adımı"), "done").await;
    let giris = start(id("Giriş sayfası")).await;
    settled(&mut events).await;
    reopen(
        id("Giriş sayfası"),
        "Go.\nITEM: done: Giriş sayfası yapıldı",
    )
    .await;
    until_status(&c, &id("Giriş sayfası"), "toReview").await;
    until_closed(&c, &giris).await;
    assert!(open_chats(&c).await.contains(&odeme), "closed mid-turn");
    assert_eq!(state(odeme.clone()).await, "permission");

    // 25, 26: done with choices for the user: open.
    let kargo = start(id("Kargo seçimi")).await;
    settled(&mut events).await;
    reopen(
        id("Kargo seçimi"),
        "Hangisiyle gidelim?\n```faustian-choices\n1. Kargo firması | Yurtiçi | Aras\n```\nITEM: done: Kargo seçimi hazır",
    )
    .await;
    until_status(&c, &id("Kargo seçimi"), "toReview").await;

    // 27, 28: the user writes to it as it finishes: it is theirs, open.
    let fatura = start(id("Fatura ekranı")).await;
    settled(&mut events).await;
    reopen(
        id("Fatura ekranı"),
        "Go.\nITEM: done: Fatura ekranı yapıldı",
    )
    .await;
    c.call_raw(
        "chat.send",
        json!({"chat": fatura, "text": "Rengi de mavi olsun."}),
    )
    .await
    .unwrap();
    until_status(&c, &id("Fatura ekranı"), "toReview").await;
    agent_answers(&c, &fatura, "Rengi de mavi olsun.").await;

    // 29, 30: the setting off: it finishes, and its chat stays open.
    c.call_raw(
        "limits.set",
        json!({"key": "projects.closeFinishedChats", "choice": "off"}),
    )
    .await
    .unwrap();
    let profil = start(id("Profil sayfası")).await;
    settled(&mut events).await;
    reopen(
        id("Profil sayfası"),
        "Go.\nITEM: done: Profil sayfası yapıldı",
    )
    .await;
    until_status(&c, &id("Profil sayfası"), "toReview").await;
    settled(&mut events).await;
    c.call_raw(
        "limits.set",
        json!({"key": "projects.closeFinishedChats", "choice": "on"}),
    )
    .await
    .unwrap();

    // 31: the user's own chat, though it says ITEM: done.
    let own = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": repo.to_string_lossy(),
                "prompt": "Kendi işim\nITEM: done: kendi işim bitti"}),
        )
        .await
        .unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_string();
    agent_answers(&c, &own, "Kendi işim").await;

    // 24: the permission answered, the turn ends: closed. Every other chat finished long
    // before it, so each was looked at, and (32) only the finished items' chats were closed.
    let card = page(&c, &odeme).await["items"]
        .as_array()
        .unwrap()
        .iter()
        .rfind(|i| i["kind"] == "permission")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    c.call_raw(
        "permission.answer",
        json!({"chat": odeme, "item": card, "option": "allow"}),
    )
    .await
    .unwrap();
    until_closed(&c, &odeme).await;
    let open = open_chats(&c).await;
    for (chat, open_now) in [
        (&giris, false),
        (&odeme, false),
        (&kargo, true),
        (&fatura, true),
        (&profil, true),
        (&own, true),
    ] {
        assert_eq!(open.contains(chat), open_now, "{chat}: {open:?}");
    }
    for chat in [&kargo, &fatura, &profil, &own] {
        assert_eq!(state(chat.clone()).await, "idle", "{chat}");
    }
    stop(c, &root).await;
}

/// v2's workitems test, its progress through the service ("progress: API shows 3/5", green once
/// the last child is accepted): an item's progress is its accepted children of the counted ones
/// (a draft is not counted), read again after each change. Accepting a child moves its parent
/// on; sent back by the review, it moves back; complete once its children and its own work are
/// accepted.
#[tokio::test(flavor = "multi_thread")]
async fn an_accepted_or_reopened_item_moves_its_parents_progress() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out(&base);
    let repo = base.join("repo");
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let folders = json!([repo.to_string_lossy()]);
    let parent = || {
        let c = &c;
        let folders = folders.clone();
        async move {
            let snap = c
                .call_raw(
                    "project.snapshot",
                    json!({"project": "fixt01", "folders": folders}),
                )
                .await
                .unwrap();
            let it = snap["items"]
                .as_array()
                .unwrap()
                .iter()
                .find(|i| i["id"] == "d4e5f6")
                .unwrap()
                .clone();
            let p = &it["progress"];
            (p["done"].clone(), p["total"].clone(), p["complete"].clone())
        }
    };
    let status = |item: &str, to: &str| {
        c.call_raw(
            "item.setStatus",
            json!({"item": item, "status": to, "folders": folders}),
        )
    };
    // Its children m0n1p2 (done) and t6v7w8 (to review); h7j8k9 is a draft.
    let now = |done: u64, complete: bool| (json!(done), json!(2), json!(complete));
    assert_eq!(parent().await, now(0, false));
    status("m0n1p2", "accepted").await.unwrap();
    assert_eq!(parent().await, now(1, false));
    // The last child accepted: all its children are, but it has work of its own, still running.
    status("t6v7w8", "accepted").await.unwrap();
    assert_eq!(parent().await, now(2, false));
    c.call_raw(
        "item.reopen",
        json!({"item": "t6v7w8", "comment": "Once more.", "folders": folders}),
    )
    .await
    .unwrap();
    assert_eq!(parent().await, now(1, false));
    // Itself accepted once its children are: complete.
    status("t6v7w8", "accepted").await.unwrap();
    status("d4e5f6", "accepted").await.unwrap();
    assert_eq!(parent().await, now(2, true));
    stop(c, &root).await;
}

/// Chats on items of one work-item project are on the same work (v2's `sameWork` "project"),
/// each in its own worktree, folders side by side: each may write to the other without the user
/// being asked (`peers`, the app's "Konuşabilir").
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn chats_on_items_of_one_project_are_on_the_same_work() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    lay_out(&base);
    let repo = base.join("repo");
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "plan"]);
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let mut keys = Vec::new();
    for item in ["m0n1p2", "t6v7w8"] {
        let started = c
            .call_raw("item.start", json!({"item": item, "account": "claude"}))
            .await
            .unwrap();
        keys.push(started["chat"].as_str().unwrap().to_string());
    }
    // A chat outside the project, in another folder: the user is asked about it.
    let other = base.join("other");
    std::fs::create_dir_all(&other).unwrap();
    let far = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": other.to_string_lossy(), "prompt": "hello"}),
        )
        .await
        .unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_string();
    let peers = |rows: &Value, key: &str| -> Value {
        rows.as_array()
            .unwrap()
            .iter()
            .find(|r| r["key"] == key)
            .map_or(Value::Null, |r| r["peers"].clone())
    };
    let nick = |rows: &Value, key: &str| -> String {
        rows.as_array()
            .unwrap()
            .iter()
            .find(|r| r["key"] == key)
            .unwrap()["nickname"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let mut last = Value::Null;
    let got = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let rows = c.call_raw("chats.list", json!({})).await.unwrap();
            let want = json!([
                {"nick": nick(&rows, &keys[1]), "ask": false},
                {"nick": nick(&rows, &far), "ask": true},
            ]);
            last = peers(&rows, &keys[0]);
            if last == want {
                return;
            }
        }
    })
    .await;
    stop(c, &root).await;
    got.unwrap_or_else(|_| panic!("the first item's chat's peers are {last}"));
}

/// An item whose chat waits on a permission needs the user, as v2's `needsYou` says
/// (workitems-hub: "a chat waiting for permission makes its item need you"): its `needsYou`, one
/// more in its parent's `needYou`, and `projects.changed` for it as the chat starts and stops
/// waiting. Answered, it needs the user no more.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_chat_waiting_for_permission_makes_its_item_need_you() {
    let dir = scratch();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let repo = in_git(&base);
    // No question of its own: only its chat can make it need the user.
    let runtime_file = base.join("home/.faustian/projects/fixt01/runtime.json");
    let text = std::fs::read_to_string(&runtime_file).unwrap();
    let asked = r#""question": {"text": "Which branch?", "at": "2026-12-25T09:00:00Z"}"#;
    assert!(text.contains(asked));
    std::fs::write(&runtime_file, text.replace(asked, r#""question": null"#)).unwrap();
    let root = Root::from_flag(base.join("data"));
    let c = HubClient::connect(ui(opts(&root, &base.join("home"))))
        .await
        .unwrap();
    let mut events = projects_events(&c).await;
    c.call_raw("project.list", json!({"folders": [repo.to_string_lossy()]}))
        .await
        .unwrap();
    let started = c
        .call_raw("item.start", json!({"item": "m0n1p2", "account": "claude"}))
        .await
        .unwrap();
    let a = started["chat"].as_str().unwrap().to_string();
    let (snap, mut chat_events) = c.subscribe_chat(&a).await.unwrap();
    answered(&snap, &mut chat_events, "echo: You are working on item").await;
    drop(chat_events);
    settled(&mut events).await;
    let needs = || async {
        let snap = c
            .call_raw("project.snapshot", json!({"project": "fixt01"}))
            .await
            .unwrap();
        let of = |id: &str| {
            snap["items"]
                .as_array()
                .unwrap()
                .iter()
                .find(|i| i["id"] == id)
                .cloned()
                .unwrap()
        };
        let (item, parent) = (of("m0n1p2"), of("d4e5f6"));
        (
            item["needsYou"].clone(),
            parent["progress"]["needYou"].as_u64().unwrap(),
        )
    };
    let (was, above) = needs().await;
    assert_eq!(was, json!(false), "a chat at rest: the item needs no one");

    c.call_raw("chat.send", json!({"chat": a, "text": "permission please"}))
        .await
        .unwrap();
    let said = told(&mut events, Duration::from_secs(10)).await;
    assert!(
        said.as_ref()
            .is_some_and(|d| d["project"] == "fixt01" && d["items"] == json!(["m0n1p2"])),
        "the chat waiting is told: {said:?}"
    );
    assert_eq!(
        needs().await,
        (json!(true), above + 1),
        "waiting on a permission: the item needs you, and its parent counts it"
    );

    let mut check = tokio::time::interval(Duration::from_millis(50));
    let perm = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": a, "tail": 20}))
                .await
                .unwrap();
            let open = p["items"]
                .as_array()
                .unwrap()
                .iter()
                .rev()
                .find(|i| i["kind"] == "permission" && i["state"] == "open");
            if let Some(i) = open {
                return i["id"].clone();
            }
        }
    })
    .await
    .expect("the permission question");
    c.call_raw(
        "permission.answer",
        json!({"chat": a, "item": perm, "option": "allow"}),
    )
    .await
    .unwrap();
    let said = told(&mut events, Duration::from_secs(10)).await;
    assert!(
        said.as_ref()
            .is_some_and(|d| d["project"] == "fixt01" && d["items"] == json!(["m0n1p2"])),
        "the chat no longer waiting is told: {said:?}"
    );
    assert_eq!(
        needs().await,
        (json!(false), above),
        "answered: the item needs no one"
    );
    drop(events);
    stop(c, &root).await;
}
