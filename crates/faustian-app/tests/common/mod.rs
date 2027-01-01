//! A scratch data root for runs of the app: its hub (a `faustian-app --hubd` process the app
//! started) is stopped and gone when the root is dropped, so a test leaves nothing running.
//! Each test file uses part of it.
#![allow(dead_code)]

use faustian_hub_client::{HubClient, HubOpts};
use faustian_hub_life::Root;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::Duration;

pub struct Scratch {
    pub dir: tempfile::TempDir,
}

impl Scratch {
    pub fn new() -> Scratch {
        // A short path: a Unix socket path has a length limit.
        #[cfg(unix)]
        let dir = tempfile::Builder::new()
            .prefix("fapp")
            .tempdir_in("/tmp")
            .unwrap();
        #[cfg(not(unix))]
        let dir = tempfile::tempdir().unwrap();
        Scratch { dir }
    }

    pub fn home(&self) -> PathBuf {
        self.dir.path().join("h")
    }

    /// A home folder of the test's own.
    pub fn user(&self) -> PathBuf {
        let user = self.dir.path().join("user");
        std::fs::create_dir_all(&user).unwrap();
        user
    }

    /// The environment of every process a test starts, so that nothing of the machine it runs
    /// on decides how it ends:
    /// - the language: Turkish (`LC_ALL`, `LC_MESSAGES`, `LANG`), whatever the machine speaks;
    ///   a test for another language gives its own after this;
    /// - the home: [`Scratch::user`] (`HOME`, `USERPROFILE`), and git kept off the user's and
    ///   the system's settings: nothing of who runs the test is looked at (the adapter v2
    ///   installed in `~/.faustian`, `~/.gitconfig`, the folders under the home);
    /// - the programs: nothing an agent runs on is installed (an empty program search and an
    ///   empty adapters folder), whatever the machine has; a test that needs them gives
    ///   [`Scratch::tools`] after this. The stand-in agent needs none.
    ///
    /// The app's hub, and the hub's git, inherit it.
    pub fn own_env(&self) -> Vec<(&'static str, std::ffi::OsString)> {
        let user = self.user();
        let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
        let none = self.dir.path().join("none");
        for dir in ["bin", "adapters"] {
            std::fs::create_dir_all(none.join(dir)).unwrap();
        }
        vec![
            ("LC_ALL", "tr_TR.UTF-8".into()),
            ("LC_MESSAGES", "tr_TR.UTF-8".into()),
            ("LANG", "tr_TR.UTF-8".into()),
            ("HOME", user.clone().into()),
            ("USERPROFILE", user.clone().into()),
            ("XDG_CONFIG_HOME", user.join(".config").into()),
            ("GIT_CONFIG_GLOBAL", null.into()),
            ("GIT_CONFIG_NOSYSTEM", "1".into()),
            ("FAUSTIAN_TEST_PROGRAM_DIRS", none.join("bin").into()),
            ("FAUSTIAN_ACP_ADAPTERS", none.join("adapters").into()),
        ]
    }

    /// What an agent runs on, as installed for this test, and the environment that makes the
    /// hub find it there and nowhere else: files the program search takes for `node` and
    /// `claude` (`.exe` on Windows, where the search asks for that; `node` is the stand-in
    /// agent where the test has it, `claude` is never run) and the adapter's entry point, as
    /// npm puts it. For a test on the real agent's path (no stand-in)
    /// that is not about what is missing.
    pub fn tools(&self) -> Vec<(&'static str, std::ffi::OsString)> {
        let bin = self.dir.path().join("bin");
        let adapters = self.dir.path().join("adapters");
        let dist = adapters.join("node_modules/@agentclientprotocol/claude-agent-acp/dist");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&dist).unwrap();
        std::fs::write(dist.join("index.js"), "").unwrap();
        for name in ["node", "claude"] {
            let p = bin.join(if cfg!(windows) {
                format!("{name}.exe")
            } else {
                name.to_string()
            });
            // `node` runs the adapter: the stand-in agent, where it is built, answers as the
            // adapter does (a folder Claude Code was run with but not signed in is refused).
            if let Some(stand_in) = option_env!("CARGO_BIN_EXE_faustian-app-acp-stub")
                && name == "node"
            {
                std::fs::copy(stand_in, &p).unwrap();
                continue;
            }
            std::fs::write(&p, "#!/bin/sh\n").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
        vec![
            ("FAUSTIAN_TEST_PROGRAM_DIRS", bin.into()),
            ("FAUSTIAN_ACP_ADAPTERS", adapters.into()),
        ]
    }

    /// A computer with nothing an agent runs on: the environment that makes the hub look for
    /// `node`, `claude` and the adapter in this test's own folders and nowhere else, which are
    /// empty until [`Scratch::install`] puts something there. For a test of what a first start
    /// says is missing, on the real agent's path.
    pub fn bare(&self) -> Vec<(&'static str, std::ffi::OsString)> {
        let bin = self.dir.path().join("bin");
        let adapters = self.dir.path().join("adapters");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&adapters).unwrap();
        vec![
            ("FAUSTIAN_TEST_PROGRAM_DIRS", bin.into()),
            ("FAUSTIAN_ACP_ADAPTERS", adapters.into()),
        ]
    }

    /// Installs one of the things an agent runs on in the folders of [`Scratch::bare`], as its
    /// owner would between two tries: `claude` (a file the program search takes for it, never
    /// run), `adapter` (its entry point, as npm puts it, of an older version, 0.100.0, than
    /// Faustian is tried with) or `node`. `node` is a copy of
    /// `stand_in`, the stand-in agent's program: the hub runs "node <the adapter>", which is
    /// then the stand-in agent, so a start on the real agent's path ends with an agent that
    /// answers.
    pub fn install(&self, what: &str, stand_in: &std::path::Path) {
        let bin = self.dir.path().join("bin");
        let program = |name: &str| {
            bin.join(if cfg!(windows) {
                format!("{name}.exe")
            } else {
                name.to_string()
            })
        };
        match what {
            "adapter" => {
                let dist = self
                    .dir
                    .path()
                    .join("adapters/node_modules/@agentclientprotocol/claude-agent-acp/dist");
                std::fs::create_dir_all(&dist).unwrap();
                std::fs::write(dist.join("index.js"), "").unwrap();
                // An older one than Faustian is tried with: the hub says so as a chat starts.
                std::fs::write(
                    dist.parent().unwrap().join("package.json"),
                    r#"{"name": "@agentclientprotocol/claude-agent-acp", "version": "0.100.0"}"#,
                )
                .unwrap();
            }
            "node" => {
                std::fs::copy(stand_in, program("node")).unwrap();
            }
            name => {
                let p = program(name);
                std::fs::write(&p, "#!/bin/sh\n").unwrap();
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
                }
            }
        }
    }

    /// Whether `folder` (a chat's, as the hub says it) is a worktree the hub made of the
    /// repository named `repo`: a folder `<repo>-…` under this root's `worktrees`. Compared as
    /// paths the system resolves, not as text: a path's separators and a home's short name
    /// differ from one system to another.
    pub fn is_worktree_of(&self, folder: &str, repo: &str) -> bool {
        let real = |p: &std::path::Path| std::fs::canonicalize(p).unwrap_or(p.to_path_buf());
        let folder = std::path::Path::new(folder);
        let named = folder
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with(&format!("{repo}-")));
        named && real(folder).parent() == Some(real(&self.home().join("worktrees")).as_path())
    }

    /// Ends the process `pid` at once, as a crash would (the hub of a test that looks at what
    /// the window does then). True if the system took the order.
    pub fn kill(pid: u32) -> bool {
        let pid = pid.to_string();
        let order = if cfg!(windows) {
            Command::new("taskkill").args(["/F", "/PID", &pid]).output()
        } else {
            Command::new("kill").args(["-9", &pid]).output()
        };
        order.is_ok_and(|done| done.status.success())
    }

    /// Runs git in `dir` with [`Scratch::own_env`] (and a name to commit with); its output.
    pub fn git(&self, dir: &std::path::Path, args: &[&str]) -> String {
        let done = Command::new("git")
            .envs(self.own_env())
            // (Git's own words as it writes them everywhere.)
            .env("LC_ALL", "C")
            .arg("-C")
            .arg(dir)
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "init.defaultBranch=main",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(done.status.success(), "git {args:?}: {done:?}");
        String::from_utf8_lossy(&done.stdout).to_string()
    }

    /// The folder the app runs in, so a chat's agent works there (the stand-in agent writes
    /// its `stub.pid` in it).
    pub fn work(&self) -> PathBuf {
        self.dir.path().join("w")
    }

    /// The stand-in agent's pid, from its `stub.pid` in the folder its chat works in: the
    /// test's home ([`Scratch::user`]) for a chat the window started with no folder picked,
    /// [`Scratch::work`] for `--chat-check`'s.
    pub fn stub_pid(&self) -> Option<u32> {
        [self.user(), self.work()].iter().find_map(|dir| {
            std::fs::read_to_string(dir.join("stub.pid"))
                .ok()?
                .trim()
                .parse()
                .ok()
        })
    }

    /// Connects to this root's hub as another client (it keeps an idle hub running).
    pub fn client(&self, rt: &tokio::runtime::Runtime) -> HubClient {
        rt.block_on(HubClient::connect(HubOpts::new(
            Root::new(self.home()),
            "test",
        )))
        .expect("the hub answers")
    }

    /// The user's terminal (the faustian command, a `cli` connection of the user's) asking the hub
    /// `op` on a thread of its own: the hub answers it only once the owner's card ended (98k3ly).
    /// What it got: the answer, or the refusal's code.
    pub fn terminal_asks(
        &self,
        op: &'static str,
        args: serde_json::Value,
    ) -> std::sync::mpsc::Receiver<Result<serde_json::Value, String>> {
        let home = self.home();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            let got = rt.block_on(async {
                let mut o = faustian_hub_client::HubOpts::new(
                    faustian_hub_life::Root::new(home),
                    "faustian-cli",
                );
                o.link.role = faustian_proto::Role::Cli;
                let cli = faustian_hub_client::HubClient::connect(o)
                    .await
                    .map_err(|e| format!("connect: {e}"))?;
                let got = match cli.call_raw(op, args).await {
                    Ok(v) => Ok(v),
                    Err(faustian_link::LinkError::Hub {
                        detail: Some(d), ..
                    }) => Err(d["code"].as_str().unwrap_or_default().to_string()),
                    Err(e) => Err(e.to_string()),
                };
                cli.close().await;
                got
            });
            let _ = tx.send(got);
        });
        rx
    }

    /// Runs the app with this root (and no `FAUSTIAN_HUBD`: the app is its own hub).
    pub fn app(&self, args: &[&str]) -> Output {
        self.app_with(args, &[])
    }

    /// [`Scratch::app`] with more environment (the hub it starts inherits it).
    pub fn app_with(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        self.app_child(args, env).wait_with_output().unwrap()
    }

    /// [`Scratch::app_with`], running: its pid is known while it runs, its output read at the end.
    pub fn app_child(&self, args: &[&str], env: &[(&str, &str)]) -> std::process::Child {
        self.program_child(env!("CARGO_BIN_EXE_faustian-app").as_ref(), args, env)
    }

    /// [`Scratch::app_child`] for the app at `exe` (a copy of the build, or an install of it).
    pub fn program_child(
        &self,
        exe: &std::path::Path,
        args: &[&str],
        env: &[(&str, &str)],
    ) -> std::process::Child {
        self.program(exe, args, env).spawn().unwrap()
    }

    /// The command [`Scratch::program_child`] runs (stdin empty, stdout and stderr read), for a
    /// test that changes it before it starts.
    pub fn program(&self, exe: &std::path::Path, args: &[&str], env: &[(&str, &str)]) -> Command {
        std::fs::create_dir_all(self.work()).unwrap();
        let mut c = Command::new(exe);
        c.args(args)
            .current_dir(self.work())
            .env("FAUSTIAN_HOME", self.home())
            .envs(self.own_env())
            .env_remove("FAUSTIAN_HUBD")
            .env_remove("FAUSTIAN_TEST_ACP");
        for (k, v) in env {
            c.env(k, v);
        }
        c.stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        c
    }

    /// Marks `account` (a folder under `<root>/accounts`) as signed in to Claude Code, as
    /// `accounts.list` reads it, so the new agent dialog offers "Başlat", not "Giriş yap".
    pub fn sign_in(&self, account: &str) {
        let dir = self.home().join("accounts").join(account);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(".claude.json"),
            r#"{"oauthAccount": {"accountUuid": "test"}}"#,
        )
        .unwrap();
    }

    /// The hub process `hub.json` names, if it runs.
    /// Waits (at most `limit`) until this root's hub says it is ready; its pid.
    pub fn hub_ready(&self, limit: Duration) -> u32 {
        let end = std::time::Instant::now() + limit;
        loop {
            if let Some(j) = faustian_hub_life::hub_json::read(&Root::new(self.home()).hub_json())
                .ok()
                .flatten()
                && faustian_hub_life::liveness::same_process(j.pid, j.pid_start)
                && j.state == faustian_hub_life::hub_json::HubState::Ready
            {
                return j.pid;
            }
            assert!(std::time::Instant::now() < end, "no hub ready in {limit:?}");
            // sleep-ok: polling another process's hub.json, there is no event to wait on
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Whether this root's hub takes a `ui` connection made with `key` (or none) as its proven
    /// window: `provenUi` of the connection's own row in `hub.metrics`.
    pub fn proven_ui_with(&self, key: Option<faustian_link::auth::UiKey>) -> bool {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let root = Root::new(self.home());
            let mut c = faustian_link::ConnectOpts::local(root.data_root(), "faustian-app");
            c.role = faustian_proto::Role::Ui;
            c.timeout = Duration::from_secs(10);
            c.ui_key = key;
            let l = faustian_link::Link::connect(c)
                .await
                .expect("the hub lets it in");
            let me = l.hub().client.clone();
            let m = l
                .call_raw("hub.metrics", serde_json::json!({}), None)
                .await
                .unwrap();
            l.close().await;
            m["clients"]
                .as_array()
                .and_then(|c| c.iter().find(|r| r["id"] == me.as_str()))
                .and_then(|r| r["provenUi"].as_bool())
                .expect("its own row says provenUi")
        })
    }

    pub fn hub_pid(&self) -> Option<u32> {
        faustian_hub_life::hub_json::read(&Root::new(self.home()).hub_json())
            .ok()
            .flatten()
            .filter(|j| faustian_hub_life::liveness::same_process(j.pid, j.pid_start))
            .map(|j| j.pid)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let home = self.home();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let mut tick = tokio::time::interval(Duration::from_millis(50));
            // An app that quit early may have spawned a hub that is still starting (`run/` is
            // there, `hub.json` not ready yet): wait until it is ready, so that it can be
            // stopped and is not left behind.
            // `Some(Some(pid))`: ready; `Some(None)`: its hub has ended (the window stopped
            // it); `None`: not there yet.
            let ready = || {
                let j = faustian_hub_life::hub_json::read(&Root::new(&home).hub_json())
                    .ok()
                    .flatten()?;
                if !faustian_hub_life::liveness::same_process(j.pid, j.pid_start) {
                    return Some(None);
                }
                (j.state == faustian_hub_life::hub_json::HubState::Ready).then_some(Some(j.pid))
            };
            let wait = if home.join("run").exists() {
                Duration::from_secs(10)
            } else {
                Duration::ZERO
            };
            let (pid, found) = match tokio::time::timeout(wait, async {
                loop {
                    if let Some(pid) = ready() {
                        return pid;
                    }
                    tick.tick().await;
                }
            })
            .await
            {
                Ok(Some(pid)) => (pid, "ready"),
                Ok(None) => return,
                Err(_) => match self.hub_pid() {
                    Some(pid) => (pid, "not ready in 10 s"),
                    None => return,
                },
            };
            // What the stop was told, for a red to say: whether the hub was reached at all.
            let told = match HubClient::connect(HubOpts::new(Root::new(&home), "test")).await {
                Ok(c) => match c.call_raw("hub.stop", serde_json::json!({})).await {
                    Ok(v) => format!("hub.stop answered {v}"),
                    Err(e) => format!("hub.stop failed: {e}"),
                },
                Err(e) => format!("not connected, no hub.stop sent: {e}"),
            };
            let asked = std::time::Instant::now();
            let _ = tokio::time::timeout(Duration::from_secs(10), async {
                while faustian_hub_life::liveness::pid_alive(pid) {
                    tick.tick().await;
                }
            })
            .await;
            let runs = faustian_hub_life::liveness::pid_alive(pid);
            // Only on a red (the green way is not made longer): how long it took to end, up to
            // 30 s more, its `hub.json` as it is then and the last lines of its own log.
            let why = if runs {
                let ended = tokio::time::timeout(Duration::from_secs(30), async {
                    while faustian_hub_life::liveness::pid_alive(pid) {
                        tick.tick().await;
                    }
                })
                .await
                .is_ok();
                let after = asked.elapsed().as_millis();
                let ends = if ended {
                    format!("it ended {after} ms after the stop")
                } else {
                    format!("it had not ended {after} ms after the stop")
                };
                let json = match faustian_hub_life::hub_json::read(&Root::new(&home).hub_json()) {
                    Ok(Some(j)) => format!("pid {} {:?}", j.pid, j.state),
                    Ok(None) => "none".to_string(),
                    Err(e) => format!("unread: {e}"),
                };
                let log = faustian_hub_client::start::log_tail(&Root::new(&home));
                format!(
                    " (found {found}; {told}; {ends}; hub.json: {json}); its log's last lines:\n{log}"
                )
            } else {
                String::new()
            };
            assert!(!runs, "the test's hub {pid} still runs{why}");
        });
    }
}

/// Whether `pid` ends within `limit` (checked every 50 ms).
pub fn ends_within(pid: u32, limit: Duration) -> bool {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let mut tick = tokio::time::interval(Duration::from_millis(50));
        tokio::time::timeout(limit, async {
            while faustian_hub_life::liveness::pid_alive(pid) {
                tick.tick().await;
            }
        })
        .await
        .is_ok()
    })
}

/// The JSON event lines of a run's stdout.
pub fn events(out: &Output) -> Vec<serde_json::Value> {
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

/// The pages' shared scene (UI-1.18: each page of the shell opens with its own data), laid in
/// a scratch root before the app starts, as the hub and the app find it on disk:
/// - Hesaplar: two accounts signed in, `claude` and `claude-2`;
/// - Projeler: the hub's fixture project "Tasarım sistemi" with its items, in the home's
///   `.faustian` (the app's folder);
/// - Geçmiş: two closed chats ([`SCENE_CHATS`]: `hub:1` "Sepet hesabı" on `claude`, `hub:2`
///   "Giriş sayfası" on `claude-2`), each with a message and its agent's answer, and a turn of
///   each in the hub's token log, today ([`SCENE_COST`] dollars in all);
/// - Ayarlar: whom agents may reach is "linked", the two closed chats are let reach each
///   other for good, and agents may not start agents (`reach.json`).
///
/// A new chat of the test's own is `hub:3` (the hub numbers on from the saved chats).
pub fn scene(s: &Scratch) {
    s.sign_in("claude");
    s.sign_in("claude-2");
    copy_tree(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../faustiand/tests/fixtures/projects/repo/.faustian"),
        &s.user().join(".faustian"),
    );
    let chats = s.home().join("chats");
    std::fs::create_dir_all(&chats).unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let today = jiff::Zoned::now();
    for (n, (nickname, account, asked, answered, cost)) in SCENE_CHATS.iter().enumerate() {
        let n = n + 1;
        let saved = serde_json::json!({
            "v": 1, "key": format!("hub:{n}"), "nickname": nickname, "account": account,
            "folder": s.user(), "lastActivity": now - (n as u64) * 60_000, "closed": true,
            "items": [
                {"kind": "user", "id": "u1", "text": asked},
                {"kind": "agent", "id": "a1", "n": 1, "text": answered},
            ],
        });
        std::fs::write(chats.join(format!("{n}.json")), saved.to_string()).unwrap();
        faustiand::usage::record(
            &s.home(),
            &faustiand::usage::Turn {
                account: account.to_string(),
                chat: format!("hub:{n}"),
                stop: "end_turn".into(),
                tokens: Some(serde_json::json!({"input": 1000, "output": 200, "total": 1200})),
                cost: Some((*cost, "USD".into())),
            },
            &today,
        )
        .unwrap();
    }
    std::fs::write(
        s.home().join("reach.json"),
        serde_json::json!({"v": 1, "reach": "linked", "always": [["hub:1", "hub:2"]],
            "mayStart": false})
        .to_string(),
    )
    .unwrap();
}

/// The scene's closed chats: nickname, account, the message, its answer, what the turn cost.
pub const SCENE_CHATS: [(&str, &str, &str, &str, f64); 2] = [
    (
        "Sepet hesabı",
        "claude",
        "sepet toplamını düzelt",
        "toplam tek yerde yuvarlanıyor",
        1.25,
    ),
    (
        "Giriş sayfası",
        "claude-2",
        "giriş formunu sadeleştir",
        "form iki alana indi",
        0.5,
    ),
];

/// What the scene's turns cost, in dollars.
pub const SCENE_COST: f64 = 1.75;

/// A project's view as the shell pane gives it (`areaData.projects`: the hub's `project.list`
/// and `project.snapshot`): three phases, the seven statuses, an item that could not be read.
pub const PROJECTS: &str = include_str!("project.json");

/// Copies `from` into `to`, folders and files (a fixture into a test's folder).
pub fn copy_tree(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_tree(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), &dest).unwrap();
        }
    }
}

/// What the terminal got, once it got it.
pub fn terminal_got(
    rx: &std::sync::mpsc::Receiver<Result<serde_json::Value, String>>,
) -> Result<Result<serde_json::Value, String>, String> {
    rx.recv_timeout(std::time::Duration::from_secs(30))
        .map_err(|e| format!("the terminal got no answer: {e}"))
}

/// Leaves a test that shows the app's window out where that window would come up on a person's
/// desk, saying so with the test's name (orm6oj). Used at the top of such a test.
#[macro_export]
macro_rules! not_on_the_desk {
    () => {
        if $crate::common::left_off_the_desk() {
            return;
        }
    };
}

/// Whether a test that shows the app's window is left out here; if so, it says why on stderr,
/// with the test's name. On Linux and Windows a hidden run still shows its window, without the
/// keyboard (WebKitGTK and WebView2 draw only in a shown window, and GPUI 0.3 has no offscreen
/// window there, 615h7m): such a test runs on CI (`CI=true`), on Linux in an Xvfb server (the
/// `DISPLAY` an `Xvfb` process serves, as `xvfb-run` gives), or anywhere with
/// `FAUSTIAN_TEST_ON_DESK=1`. On macOS the window is never shown (`ci/window-watch.swift` counts
/// that on CI), so nothing is left out.
pub fn left_off_the_desk() -> bool {
    let Some(why) = desk() else {
        return false;
    };
    let current = std::thread::current();
    let name = current.name().unwrap_or("a test");
    eprintln!(
        "{name}: left out, it would show the app's window on this desk: {why}. \
         It runs on CI, in Xvfb on Linux (xvfb-run), or with FAUSTIAN_TEST_ON_DESK=1."
    );
    true
}

/// Why a window test must not run here, or `None` ([`left_off_the_desk`]).
fn desk() -> Option<String> {
    if cfg!(target_os = "macos")
        || std::env::var("CI").is_ok_and(|v| v == "true")
        || std::env::var("FAUSTIAN_TEST_ON_DESK").is_ok_and(|v| v == "1")
    {
        return None;
    }
    #[cfg(target_os = "linux")]
    {
        let display = std::env::var("DISPLAY").unwrap_or_default();
        if display.is_empty() {
            return Some("no DISPLAY (no X server)".into());
        }
        if xvfb_serves(&display) {
            return None;
        }
        Some(format!(
            "DISPLAY {display} is not an Xvfb server and CI is not set"
        ))
    }
    #[cfg(not(target_os = "linux"))]
    {
        Some("CI is not set".into())
    }
}

/// Whether an `Xvfb` process on this machine serves `display` (`:99`, `:99.0`, `unix:99`):
/// one whose arguments name that display, or give none for display 0.
#[cfg(target_os = "linux")]
fn xvfb_serves(display: &str) -> bool {
    let Some((host, rest)) = display.rsplit_once(':') else {
        return false;
    };
    if !(host.is_empty() || host == "unix") {
        return false;
    }
    let number = rest.split('.').next().unwrap_or_default();
    let Ok(dirs) = std::fs::read_dir("/proc") else {
        return false;
    };
    dirs.flatten().any(|d| {
        let Ok(cmdline) = std::fs::read(d.path().join("cmdline")) else {
            return false;
        };
        let mut args = cmdline
            .split(|b| *b == 0)
            .map(|a| String::from_utf8_lossy(a).into_owned());
        let Some(program) = args.next() else {
            return false;
        };
        if program.rsplit('/').next() != Some("Xvfb") {
            return false;
        }
        let named: Vec<String> = args.filter(|a| a.starts_with(':')).collect();
        match named.first() {
            Some(n) => n[1..] == *number,
            None => number == "0",
        }
    })
}
