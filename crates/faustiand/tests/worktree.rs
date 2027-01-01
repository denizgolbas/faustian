//! `agent.start` with `worktree: true`: the agent works in a new git worktree of the folder's
//! repository, whose place and branch the hub picks (under its data root; `faustian/<repo>-<n>`
//! from HEAD). The repository itself is left as it was: its working tree, its branch, and its
//! hooks (they do not run). A folder in no repository is refused, and nothing is made.
//! `places.list` says the worktrees the hub made, chat or none, and whether they keep work.
//!
//! Everything is in a scratch folder: the repository is made here, HOME is an empty folder,
//! and git reads no user or system configuration.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fw")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

/// What keeps git off the user's own configuration, for the test's git and the hub's.
fn git_env(home: &Path) -> [(&'static str, std::ffi::OsString); 4] {
    let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
    [
        (
            if cfg!(windows) { "USERPROFILE" } else { "HOME" },
            home.into(),
        ),
        ("GIT_CONFIG_GLOBAL", null.into()),
        ("GIT_CONFIG_NOSYSTEM", "1".into()),
        ("XDG_CONFIG_HOME", home.into()),
    ]
}

/// Runs git in `dir`; its output.
fn git(home: &Path, dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .envs(git_env(home))
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_chat_can_work_in_a_new_worktree_the_hub_picks() {
    let dir = scratch();
    let home = dir.path().join("home");
    let repo = dir.path().join("my repo");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(repo.join("app")).unwrap();
    std::fs::write(repo.join("app/main.txt"), "hello\n").unwrap();
    // What the stand-in agent may write where it works is not the user's work.
    std::fs::write(
        repo.join(".gitignore"),
        "stub.pid\nstub.ppid\nloaded\nmcp.json\n",
    )
    .unwrap();
    git(&home, &repo, &["init", "-q"]);
    git(&home, &repo, &["add", "."]);
    git(&home, &repo, &["commit", "-q", "-m", "first"]);
    // A hook that would say it ran: it must not.
    let ran = dir.path().join("hook-ran");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let hook = repo.join(".git/hooks/post-checkout");
        std::fs::write(&hook, format!("#!/bin/sh\ntouch '{}'\n", ran.display())).unwrap();
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let plain = dir.path().join("plain");
    std::fs::create_dir_all(&plain).unwrap();

    let root = Root::from_flag(dir.path().join("h"));
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(
        git_env(&home).into_iter().fold(
            HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
                .own_home()
                .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
            |p, (k, v)| p.env(k, v),
        ),
    );
    let c = HubClient::connect(o).await.unwrap();
    let start = |folder: &Path, worktree: bool| {
        let c = &c;
        let args = json!({"account": "claude", "folder": folder.to_string_lossy(),
            "worktree": worktree});
        async move { c.call_raw("agent.start", args).await }
    };

    // In a folder of the repository: the same folder in a new worktree, on a new branch.
    let r = start(&repo.join("app"), true).await.unwrap();
    let made = root.path().join("worktrees").join("my-repo-1");
    assert_eq!(r["branch"], "faustian/my-repo-1", "{r}");
    assert_eq!(
        r["folder"].as_str().unwrap(),
        made.join("app").to_string_lossy(),
        "{r}"
    );
    assert_eq!(
        std::fs::read_to_string(made.join("app/main.txt")).unwrap(),
        "hello\n"
    );
    assert_eq!(
        git(&home, &made, &["branch", "--show-current"]),
        "faustian/my-repo-1"
    );
    let chat = r["chat"].as_str().unwrap();
    let page = c
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(page["meta"]["cwd"], r["folder"], "the agent works there");

    // The repository is as it was: on its branch, nothing changed in its working tree, no
    // hook ran.
    assert_eq!(git(&home, &repo, &["branch", "--show-current"]), "main");
    assert_eq!(git(&home, &repo, &["status", "--porcelain"]), "");
    assert!(!ran.exists(), "the repository's hooks do not run");

    // A second one: its own place and branch.
    let r = start(&repo, true).await.unwrap();
    assert_eq!(r["branch"], "faustian/my-repo-2", "{r}");
    assert_eq!(
        Path::new(r["folder"].as_str().unwrap()),
        root.path().join("worktrees").join("my-repo-2")
    );

    let second = r["chat"].as_str().unwrap().to_string();

    // Without it: the folder itself, and no worktree in the answer.
    let r = start(&repo, false).await.unwrap();
    assert!(
        r.get("folder").is_none() && r.get("branch").is_none(),
        "{r}"
    );

    // chats.list says each chat's project: the repository, the same for the chats in its
    // worktrees (however the path was reached), each with the branch it works on.
    let plain_chat = r["chat"].as_str().unwrap().to_string();
    let list = c.call_raw("chats.list", json!({})).await.unwrap();
    let project = |key: &str| {
        list.as_array()
            .unwrap()
            .iter()
            .find(|row| row["key"] == key)
            .unwrap_or_else(|| panic!("{key} listed: {list}"))
            .clone()
    };
    let (one, two, three) = (project(chat), project(&second), project(&plain_chat));
    assert_eq!(one["project"], "my repo", "{list}");
    assert_eq!(
        (&one["projectPath"], &two["projectPath"]),
        (&three["projectPath"], &three["projectPath"]),
        "{list}"
    );
    assert_eq!(
        (&one["branch"], &two["branch"], &three["branch"]),
        (
            &json!("faustian/my-repo-1"),
            &json!("faustian/my-repo-2"),
            &json!("main")
        ),
        "{list}"
    );

    // places.list says the worktrees the hub made, and whether they keep work; it removes none.
    let kept = || {
        let c = &c;
        async move {
            let p = c.call_raw("places.list", json!({})).await.unwrap();
            p["worktrees"].as_array().expect("worktrees").clone()
        }
    };
    let real = |p: &Path| std::fs::canonicalize(p).unwrap();
    let w = kept().await;
    assert_eq!(w.len(), 2, "{w:?}");
    for (row, n) in w.iter().zip([1, 2]) {
        let folder = root.path().join("worktrees").join(format!("my-repo-{n}"));
        assert_eq!(row["folder"], json!(folder.to_string_lossy()), "{row}");
        assert_eq!(row["branch"], format!("faustian/my-repo-{n}"), "{row}");
        assert_eq!(real(Path::new(row["repo"].as_str().unwrap())), real(&repo));
        assert_eq!(
            (&row["chats"], &row["uncommitted"], &row["unmerged"]),
            (&json!(1), &json!(false), &json!(0)),
            "{row}"
        );
    }
    let one = root.path().join("worktrees/my-repo-1");
    let two = root.path().join("worktrees/my-repo-2");
    std::fs::write(one.join("app/new.txt"), "draft\n").unwrap();
    std::fs::write(two.join("done.txt"), "done\n").unwrap();
    git(&home, &two, &["add", "done.txt"]);
    git(&home, &two, &["commit", "-q", "-m", "work"]);
    c.call_raw("chat.forget", json!({"chat": second}))
        .await
        .unwrap();
    let w = kept().await;
    assert_eq!(
        (&w[0]["uncommitted"], &w[0]["unmerged"]),
        (&json!(true), &json!(0)),
        "a file not committed: {}",
        w[0]
    );
    assert_eq!(
        (&w[1]["chats"], &w[1]["uncommitted"], &w[1]["unmerged"]),
        (&json!(0), &json!(false), &json!(1)),
        "its chat forgotten, a commit only its branch has: {}",
        w[1]
    );
    assert!(two.join("done.txt").is_file(), "nothing is removed");

    // In no repository: refused with a code, and no chat and no worktree made.
    let before = c.call_raw("chats.list", json!({})).await.unwrap();
    match start(&plain, true).await {
        Err(faustian_link::LinkError::Hub {
            code: Some(faustian_proto::ErrorCode::BadArgs),
            detail,
            ..
        }) => assert_eq!(
            Value::Object(detail.expect("a detail")),
            json!({"code": "worktree_no_repo",
                "args": {"folder": plain.to_string_lossy()}})
        ),
        other => panic!("refused as BAD_ARGS, not {other:?}"),
    }
    let after = c.call_raw("chats.list", json!({})).await.unwrap();
    assert_eq!(
        before.as_array().unwrap().len(),
        after.as_array().unwrap().len()
    );
    let mut places: Vec<String> = std::fs::read_dir(root.path().join("worktrees"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    places.sort();
    assert_eq!(places, ["my-repo-1", "my-repo-2"]);
    stop(c, &root).await;
}
