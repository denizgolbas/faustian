//! The shell pane against a live hub: [`run`] drives a [`fa_shell_pane::ShellPane`] on the
//! caller's tokio runtime (never the UI thread). The chat list is `events.subscribe` as a
//! stream. What the user does (rename, mark, close, send, a status written…) reaches the hub in
//! the order it was done, one call after the other ([`in_order`]); the reads and the starts are
//! each their own task, so neither the page nor the hub waits on another.
//!
//! The host wires it so:
//!
//! ```text
//! let (to_shell, shell_rx) = mpsc::unbounded_channel();   // ShellIn
//! let (out_tx, mut out_rx) = mpsc::unbounded_channel();   // ToWindow
//! tokio::spawn(fa_shell_live::run(app.clone(), folder, LOGO_BASE.into(), shell_rx, out_tx));
//! // the shell island's Inbound::Ready  → to_shell.send(ShellIn::Ready)
//! // its Inbound::App(env)              → to_shell.send(ShellIn::App(env))
//! // the island gone                    → to_shell.send(ShellIn::Gone)
//! // the app shows or starts a chat     → ShellIn::Show(chat) / ShellIn::Start(start)
// … closes, deletes, renames, reopens, marks → ShellIn::Close / Forget / Rename / Resume / Flag
//! // out_rx: ToWindow::Post(env)        → post it to the shell island (env.to_page_script())
//! //         ToWindow::App(app)         → show the chat over the slot, keep the started one,
//                                       drop a hidden one's island, say a failed call, …
//! ```

use fa_shell_pane::{App, Call, Flag, HubIn, Out, ShellPane, Start};
use faustian_hub_client::AppHub;
use faustian_link::{EventStream, LinkError, StreamItem, Subscription};
use faustian_proto::ErrorCode;
use s1_bridge::envelope::Envelope;
use serde_json::{Map, Value};
use tokio::sync::mpsc;

/// What the window tells the shell pane.
#[derive(Debug)]
pub enum ShellIn {
    /// The shell page's `sys.ready`.
    Ready,
    /// A shell message from the page (`Inbound::App`).
    App(Envelope),
    /// The shell island is gone.
    Gone,
    /// The app shows this chat (one it reopened).
    Show(String),
    /// The app starts an agent (its own buttons).
    Start(Start),
    /// The app closes a chat (`stop`: also when at work).
    Close { chat: String, stop: bool },
    /// The app deletes a chat.
    Forget(String),
    /// The app gives a chat another nickname (v2's page has no place for it).
    Rename { chat: String, nickname: String },
    /// The app opens a closed chat again and shows it.
    Resume(String),
    /// The app sets or clears a mark on a chat.
    Flag { chat: String, flag: Flag, on: bool },
    /// The app goes on with a chat's interrupted turn.
    Continue(String),
    /// A sign-in was done (after `App::SignIn`): the accounts are read again.
    Accounts,
    /// The folder the picker gave after `App::PickFolder` (none when the user gave up): the
    /// new agent dialog lists it first and picks it.
    Folder(Option<String>),
    /// The paths the picker gave after `App::PickFiles`, each with what is there
    /// (`fa_chat_pane::attach::found`): files for the new agent dialog's first message.
    Files(Vec<(String, fa_chat_pane::attach::Found)>),
    /// Chats in panes (in their order), the one at work and how they are laid out, or one
    /// again (`chats` empty): the page lays them out ([`ShellPane::panes`]).
    Panes {
        chats: Vec<String>,
        focused: Option<String>,
        layout: fa_shell_pane::Layout,
    },
}

/// What the shell pane asks of the window.
#[derive(Debug, Clone, PartialEq)]
pub enum ToWindow {
    /// Post to the shell island.
    Post(Envelope),
    App(App),
}

enum Done {
    Opened(Result<(Value, EventStream), String>),
    Hub(HubIn),
}

/// The `list` of an `events.subscribe` answer or of a `chat.list` event.
fn list(v: &Value) -> Vec<Value> {
    v["list"].as_array().cloned().unwrap_or_default()
}

/// Runs the shell pane until `input` closes (or the window's side of `out` does).
pub async fn run(
    app: AppHub,
    folder: String,
    logo_base: String,
    mut input: mpsc::UnboundedReceiver<ShellIn>,
    out: mpsc::UnboundedSender<ToWindow>,
) {
    // The sign-in command on screen says the home folder as `$HOME`.
    let home = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).ok();
    // This computer's name: the page says "Bu <name>".
    let host = gethostname::gethostname();
    let mut pane = ShellPane::new(&folder, &logo_base)
        .with_home(home)
        .with_host(&host.to_string_lossy());
    let (done_tx, mut done_rx) = mpsc::unbounded_channel::<Done>();
    // What the user does reaches the hub in the order it was done, one call after the other:
    // each was its own task, and two done one right after another (marked then unmarked,
    // renamed twice) could reach the hub the other way round and leave the first. The hub
    // answers these at once; the reads, the subscription and the starts ([`in_order`]) still go
    // side by side.
    let (acts_tx, mut acts_rx) = mpsc::unbounded_channel::<Call>();
    tokio::spawn({
        let (app, done) = (app.clone(), done_tx.clone());
        async move {
            while let Some(call) = acts_rx.recv().await {
                carry(app.clone(), call, done.clone()).await;
            }
        }
    });
    let mut events: Option<EventStream> = None;
    let mut outs = pane.start();
    loop {
        // What the pane reads on its own after the step (the shown chat's changed files).
        outs.extend(pane.background());
        for o in outs.drain(..) {
            let to = match o {
                Out::Page(env) => ToWindow::Post(env),
                Out::App(a) => ToWindow::App(a),
                Out::Hub(call) => {
                    if call.op == "events.subscribe" {
                        events = None;
                    }
                    if in_order(call.op) {
                        let _ = acts_tx.send(call);
                    } else {
                        tokio::spawn(carry(app.clone(), call, done_tx.clone()));
                    }
                    continue;
                }
            };
            if out.send(to).is_err() {
                return;
            }
        }
        tokio::select! {
            got = input.recv() => match got {
                Some(ShellIn::Ready) => outs = pane.on_page_ready(),
                Some(ShellIn::App(env)) => outs = pane.on_page(&env),
                Some(ShellIn::Gone) => pane.on_page_gone(),
                Some(ShellIn::Show(chat)) => outs = pane.show(&chat),
                Some(ShellIn::Start(s)) => outs = pane.start_agent(s),
                Some(ShellIn::Close { chat, stop }) => outs = pane.close(&chat, stop),
                Some(ShellIn::Forget(chat)) => outs = pane.forget(&chat),
                Some(ShellIn::Rename { chat, nickname }) => outs = pane.rename(&chat, &nickname),
                Some(ShellIn::Resume(chat)) => outs = pane.resume(&chat),
                Some(ShellIn::Flag { chat, flag, on }) => outs = pane.flag(&chat, flag, on),
                Some(ShellIn::Continue(chat)) => outs = pane.go_on(&chat),
                Some(ShellIn::Accounts) => outs = pane.read_accounts(),
                Some(ShellIn::Folder(path)) => {
                    // Whether it is in a git repository, and its real path (a look on the disk,
                    // off this task).
                    let (git, real) = match path.clone() {
                        Some(p) => tokio::task::spawn_blocking(move || (in_git(&p), real_path(&p)))
                            .await
                            .unwrap_or((false, None)),
                        None => (false, None),
                    };
                    outs = pane.folder_picked_real(path, git, real)
                }
                Some(ShellIn::Files(files)) => outs = pane.files_picked(&files),
                Some(ShellIn::Panes {
                    chats,
                    focused,
                    layout,
                }) => outs = pane.panes(chats, focused, layout),
                None => return,
            },
            Some(done) = done_rx.recv() => match done {
                Done::Opened(Ok((first, stream))) => {
                    events = Some(stream);
                    outs = pane.on_hub(HubIn::List(list(&first)));
                    outs.extend(pane.on_hub(HubIn::Subscribed));
                }
                // No list (the hub refused): the page shows none; nothing to retry here.
                Done::Opened(Err(_)) => {}
                Done::Hub(h) => outs = pane.on_hub(h),
            },
            Some(item) = next(&mut events) => match item {
                StreamItem::Event(ev) if ev.event == "chat.list" => {
                    outs = pane.on_hub(HubIn::List(list(&Value::Object(ev.data))));
                }
                StreamItem::Event(ev) if ev.event == "chat.gone" => {
                    if let Some(chat) = ev.data.get("chat").and_then(Value::as_str) {
                        outs = pane.on_hub(HubIn::Gone(chat.to_string()));
                    }
                }
                StreamItem::Event(ev) if ev.event == "projects.changed" => {
                    if let Some(p) = ev.data.get("project").and_then(Value::as_str) {
                        outs = pane.on_hub(HubIn::ProjectChanged(p.to_string()));
                    }
                }
                StreamItem::Event(ev) if ev.event == "projects.created" => {
                    outs = pane.on_hub(HubIn::ProjectCreated(Value::Object(ev.data)));
                }
                StreamItem::Event(ev) if ev.event == "reach.changed" => {
                    outs = pane.on_hub(HubIn::ReachChanged);
                }
                StreamItem::Event(ev) if ev.event == "mcpServers.changed" => {
                    outs = pane.on_hub(HubIn::ServersChanged);
                }
                StreamItem::Event(ev) if ev.event == "owner.card" => {
                    outs = pane.on_hub(HubIn::OwnerCard(Value::Object(ev.data)));
                }
                StreamItem::Event(ev) if ev.event == "chat.mcpChanged" => {
                    if let Some(h) = mcp_changed(&ev.data) {
                        outs = pane.on_hub(h);
                    }
                }
                // A new hub, or missed changes: its answer is the list from the start.
                StreamItem::Reset(data) | StreamItem::Resumed { exact: false, data } => {
                    outs = pane.on_hub(HubIn::List(list(&data)));
                    outs.extend(pane.on_hub(HubIn::Subscribed));
                }
                StreamItem::End(_) => events = None,
                _ => {}
            },
        }
    }
}

async fn next(events: &mut Option<EventStream>) -> Option<StreamItem> {
    match events {
        Some(s) => s.next().await,
        None => std::future::pending().await,
    }
}

/// `chat.mcpChanged {chat}`: that chat's MCP servers are to be read again. None without a chat.
fn mcp_changed(data: &Map<String, Value>) -> Option<HubIn> {
    let chat = data.get("chat").and_then(Value::as_str)?;
    Some(HubIn::McpChanged(chat.to_string()))
}

/// Whether `op` is something the user did, to reach the hub in order. Not a read, nor the
/// subscription, nor an owner card's answer (its card expires); and not a start (`agent.start`, `item.start`, `chat.handover`, and
/// `item.continue`, which may start a chat taking the item's session up): the hub answers one
/// once its agent started (up to its start limit), and a stop, a mark or a message must not
/// wait behind an agent that is slow to.
fn in_order(op: &str) -> bool {
    !matches!(
        op,
        "events.subscribe"
            | "accounts.list"
            | "chat.page"
            | "chats.history"
            | "chats.search"
            | "usage.history"
            | "places.list"
            | "project.list"
            | "project.snapshot"
            | "reach.get"
            | "chat.mcp"
            | "owner.cards"
            | "owner.answer"
            | "agent.start"
            | "item.start"
            | "item.continue"
            | "chat.handover"
    )
}

/// One hub call.
async fn carry(app: AppHub, call: Call, done: mpsc::UnboundedSender<Done>) {
    let Call { op, args, tag } = call;
    if op == "events.subscribe" {
        let args: Map<String, Value> = args.as_object().cloned().unwrap_or_default();
        let opened = app
            .hub()
            .subscribe(Subscription::events(args))
            .await
            .map_err(|e| e.to_string());
        let _ = done.send(Done::Opened(opened));
        return;
    }
    let got = app.hub().call_raw(op, args).await;
    if let Some(tag) = tag {
        let reply = match got {
            Ok(v) => HubIn::Reply { tag, result: Ok(v) },
            Err(e) => {
                let text = e.to_string();
                match e {
                    // Only when confirmed (closing a chat at work): the pane asks the page.
                    LinkError::Hub { .. } if e.word() == "needs-confirmation" => {
                        HubIn::NeedsConfirm { tag, text }
                    }
                    // Why, by name: the pane says it in the page's language.
                    LinkError::Hub {
                        detail: Some(detail),
                        ..
                    } if detail.contains_key("code") => HubIn::Refused {
                        tag,
                        text,
                        detail: Value::Object(detail),
                    },
                    // A CONFLICT with no code of its own (an item written over a newer one, its
                    // `current` beside): the pane knows it by the word.
                    LinkError::Hub { detail, .. } if e.word() == "conflict" => {
                        let mut detail = detail.unwrap_or_default();
                        detail.insert("code".into(), Value::from("conflict"));
                        HubIn::Refused {
                            tag,
                            text,
                            detail: Value::Object(detail),
                        }
                    }
                    // What was asked for is not there (a chat deleted meanwhile): the pane knows
                    // it by the code, and says it where it means something (opening a chat
                    // again); elsewhere the hub's words stay.
                    LinkError::Hub { detail, .. } if e.code() == Some(ErrorCode::NotFound) => {
                        let mut detail = detail.unwrap_or_default();
                        detail.insert("code".into(), Value::from("not_found"));
                        HubIn::Refused {
                            tag,
                            text,
                            detail: Value::Object(detail),
                        }
                    }
                    _ => HubIn::Reply {
                        tag,
                        result: Err(text),
                    },
                }
            }
        };
        let _ = done.send(Done::Hub(reply));
    }
}

/// Whether `folder` is in a git repository: it or a folder above it has `.git` (a folder, or the
/// file a worktree or submodule has).
pub fn in_git(folder: &str) -> bool {
    std::path::Path::new(folder)
        .ancestors()
        .any(|a| a.join(".git").exists())
}

/// `folder`'s real path, links resolved (git names a repository so: the hub's worktrees say
/// theirs that way); none when it cannot be read.
pub fn real_path(folder: &str) -> Option<String> {
    std::fs::canonicalize(folder)
        .ok()
        .map(|p| p.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::{in_git, in_order, mcp_changed, real_path};
    use fa_shell_pane::HubIn;
    use serde_json::json;

    #[test]
    fn a_chats_mcp_change_reads_its_servers_again_and_the_read_does_not_wait_in_order() {
        let data = |v: serde_json::Value| v.as_object().unwrap().clone();
        assert!(matches!(
            mcp_changed(&data(json!({"chat": "c1"}))),
            Some(HubIn::McpChanged(c)) if c == "c1"
        ));
        assert!(mcp_changed(&data(json!({}))).is_none());
        assert!(mcp_changed(&data(json!({"chat": 1}))).is_none());
        assert!(!in_order("chat.mcp"), "a read goes at once");
        assert!(
            in_order("chat.mcpSet"),
            "a choice goes in the order it was made"
        );
        assert!(in_order("chat.mcpRefresh"));
    }

    #[test]
    fn a_folder_through_a_link_has_its_real_path() {
        let dir = tempfile::tempdir().unwrap();
        let real = std::fs::canonicalize(dir.path()).unwrap().join("repo");
        std::fs::create_dir(&real).unwrap();
        assert_eq!(
            real_path(&real.display().to_string()),
            Some(real.display().to_string())
        );
        // A link needs no rights on Unix (on Windows it does), so the link part runs there.
        #[cfg(unix)]
        {
            let link = dir.path().join("link");
            std::os::unix::fs::symlink(&real, &link).unwrap();
            assert_eq!(
                real_path(&link.display().to_string()),
                Some(real.display().to_string())
            );
        }
        assert_eq!(
            real_path(&dir.path().join("gone").display().to_string()),
            None
        );
    }

    #[test]
    fn a_folder_in_a_repository_is_in_git_and_one_outside_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("repo");
        let deep = repo.join("src").join("deep");
        std::fs::create_dir_all(&deep).unwrap();
        let plain = dir.path().join("plain");
        std::fs::create_dir_all(&plain).unwrap();
        assert!(!in_git(&repo.display().to_string()));
        std::fs::create_dir(repo.join(".git")).unwrap();
        assert!(in_git(&repo.display().to_string()));
        // A folder under its top too (the worktree is made of the repository).
        assert!(in_git(&deep.display().to_string()));
        assert!(!in_git(&plain.display().to_string()));
        // A worktree's `.git` is a file.
        let wt = dir.path().join("wt");
        std::fs::create_dir_all(&wt).unwrap();
        std::fs::write(wt.join(".git"), "gitdir: /x").unwrap();
        assert!(in_git(&wt.display().to_string()));
    }
}
