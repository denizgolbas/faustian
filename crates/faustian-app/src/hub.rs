//! The app's hub connection (Ü0): `faustian_hub_client::AppHub` on a tokio runtime of its
//! own thread, so the window's thread never waits on the hub. What happens there comes to the
//! window as [`FromHub`] (it polls [`HubThread::try_recv`] on its timer).
//!
//! The hub is the real faustiand. `cargo run -p faustian-app` builds no `faustiand` binary,
//! so the app starts the hub from its own executable (`faustian-app --hubd`, which runs
//! `faustiand::daemon`), unless `FAUSTIAN_HUBD` names another program. The data root is
//! `FAUSTIAN_HOME`, else `~/.faustian-preview`; v2's `~/.faustian` is refused
//! (`AppHub::opts`).

use crate::last;
use fa_chat_pane::{Call, HubIn};
use faustian_hub_client::{Account, AppHub, ConnectError, HubOpts, HubProgram};
use faustian_link::{StreamItem, Subscription};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use tokio::sync::mpsc as tmpsc;

/// The argument that makes this executable the hub.
pub const HUBD_ARG: &str = "--hubd";

/// What the hub thread tells the window.
#[derive(Debug, Clone)]
pub enum FromHub {
    /// Connected (the hub was started if none ran); its accounts.
    Ready { accounts: Vec<Account> },
    /// No connection: the CLI word (`not-running`, `failed`, …) and the reason.
    Failed { word: String, why: String },
    /// `agent.start` made this chat ([`ToHub::StartChat`]).
    Chat { chat: String },
    /// `agent.start` failed.
    StartFailed { why: String },
    /// For the chat pane ([`fa_chat_pane::ChatPane::on_hub`]).
    Pane(HubIn),
    /// [`ToHub::Reopen`]: the hub no longer has the last chat (or none was kept).
    NothingToReopen,
    /// [`ToHub::Close`] is done: the hub was asked to stop if idle, the connection closed.
    Closed,
}

/// What the window asks of the hub thread.
#[derive(Debug, Clone)]
pub enum ToHub {
    /// `agent.start {account, folder}`, answered with [`FromHub::Chat`].
    StartChat { account: String, folder: PathBuf },
    /// A chat pane's call ([`fa_chat_pane::Out::Hub`]); its answers come as [`FromHub::Pane`].
    Pane(Call),
    /// The last chat ([`crate::last`]) if the hub still has it: [`FromHub::Chat`], else
    /// [`FromHub::NothingToReopen`].
    Reopen,
    /// The window is closing: `hub.stop {ifIdle}` (the hub ends now unless an agent is at work
    /// or another client is connected), then close; answered with [`FromHub::Closed`].
    Close,
}

pub struct HubThread {
    rx: mpsc::Receiver<FromHub>,
    tx: tmpsc::UnboundedSender<ToHub>,
}

impl HubThread {
    /// Asks the hub thread for something; its answer comes through [`HubThread::try_recv`].
    pub fn ask(&self, what: ToHub) {
        let _ = self.tx.send(what);
    }

    /// What the hub thread said since the last call, if anything.
    pub fn try_recv(&self) -> Option<FromHub> {
        self.rx.try_recv().ok()
    }

    /// Waits for the next message (the headless checks).
    pub fn recv(&self) -> Option<FromHub> {
        self.rx.recv().ok()
    }

    /// Waits at most `limit` for the next message.
    pub fn recv_timeout(&self, limit: std::time::Duration) -> Option<FromHub> {
        self.rx.recv_timeout(limit).ok()
    }
}

/// The app's hub options: `AppHub::opts` (root, the `~/.faustian` guard, may start), and this
/// executable with [`HUBD_ARG`] as the hub unless `FAUSTIAN_HUBD` is set.
pub fn opts() -> Result<HubOpts, ConnectError> {
    let mut o = AppHub::opts()?;
    let named =
        std::env::var_os(faustian_hub_client::start::HUBD_ENV).is_some_and(|p| !p.is_empty());
    if !named && let Ok(exe) = std::env::current_exe() {
        o.starter.program = Some(HubProgram::new(exe).arg(HUBD_ARG));
    }
    Ok(o)
}

/// Starts the hub thread: connect (starting the hub when none answers), list accounts, then
/// carry out what the window asks ([`ToHub`]).
pub fn spawn(opts: Result<HubOpts, ConnectError>) -> HubThread {
    let (tx, rx) = mpsc::channel();
    let (ask, mut asks) = tmpsc::unbounded_channel::<ToHub>();
    std::thread::Builder::new()
        .name("hub".into())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    let _ = tx.send(FromHub::Failed {
                        word: "failed".into(),
                        why: e.to_string(),
                    });
                    return;
                }
            };
            rt.block_on(async move {
                let opts = match opts {
                    Ok(o) => o,
                    Err(e) => return drop(tx.send(failed(&e))),
                };
                let root = opts.root.path().to_path_buf();
                let app = match AppHub::open_with(opts).await {
                    Ok(a) => a,
                    Err(e) => return drop(tx.send(failed(&e))),
                };
                let msg = match app.accounts().await {
                    Ok(accounts) => FromHub::Ready { accounts },
                    Err(e) => failed(&e),
                };
                if tx.send(msg).is_err() {
                    return;
                }
                // Each request on its own task: a slow call never holds up the next one.
                while let Some(what) = asks.recv().await {
                    if let ToHub::Close = what {
                        let _ = app
                            .hub()
                            .call_raw("hub.stop", json!({"ifIdle": true}))
                            .await;
                        app.close().await;
                        let _ = tx.send(FromHub::Closed);
                        return;
                    }
                    let (app, tx, root) = (app.clone(), tx.clone(), root.clone());
                    tokio::spawn(async move { carry_out(&app, &root, what, &tx).await });
                }
            });
        })
        .expect("a thread can be spawned");
    HubThread { rx, tx: ask }
}

fn failed(e: &dyn ErrorWord) -> FromHub {
    FromHub::Failed {
        word: e.word(),
        why: e.to_string(),
    }
}

/// The pane's `chat.subscribe` args as a subscription, every arg kept (`chat`, `tail`, …) and
/// `form: "full"`, so the page carries what v2's chat draws.
pub(crate) fn chat_subscription(args: &Value) -> Subscription {
    let mut s = Subscription::chat(args.get("chat").and_then(Value::as_str).unwrap_or_default());
    if let Some(m) = args.as_object() {
        for (k, v) in m {
            s.args.insert(k.clone(), v.clone());
        }
    }
    s.arg("form", "full")
}

/// One request: `agent.start`, or a chat pane's call as `fa_chat_pane`'s table says
/// (`chat.subscribe` → `open_chat_with(full)` and its deltas; `chat.send`; `chat.stop`;
/// `chat.page`, `permission.answer` → `call_raw`).
async fn carry_out(app: &AppHub, root: &Path, what: ToHub, tx: &mpsc::Sender<FromHub>) {
    let call = match what {
        ToHub::StartChat { account, folder } => {
            let msg = match app.start_chat(&account, &folder, None).await {
                Ok(c) => {
                    let kept = last::Last {
                        chat: c.chat.clone(),
                        account,
                        folder: folder.display().to_string(),
                    };
                    if let Err(e) = last::save(root, &kept) {
                        eprintln!("faustian-app: the last chat was not kept: {e}");
                    }
                    FromHub::Chat { chat: c.chat }
                }
                Err(e) => FromHub::StartFailed { why: e.to_string() },
            };
            let _ = tx.send(msg);
            return;
        }
        ToHub::Pane(call) => call,
        ToHub::Reopen => {
            let found = match last::load(root) {
                Some(kept) => match app.hub().call_raw("chats.list", json!({})).await {
                    Ok(chats) if kept.find(&chats) => Some(kept.chat),
                    _ => None,
                },
                None => None,
            };
            let _ = tx.send(match found {
                Some(chat) => FromHub::Chat { chat },
                None => FromHub::NothingToReopen,
            });
            return;
        }
        // The ask loop handles it.
        ToHub::Close => return,
    };
    let pane = |h: HubIn| tx.send(FromHub::Pane(h)).is_ok();
    let fail = |msg: String| {
        pane(HubIn::Failed {
            op: call.op.to_string(),
            tag: call.tag,
            msg,
        })
    };
    let chat = call
        .args
        .get("chat")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match call.op {
        "chat.subscribe" => {
            // Raw, not `open_chat_with`: the typed `ChatPage` would drop v2's extra fields.
            let (page, mut events) = match app.hub().subscribe(chat_subscription(&call.args)).await
            {
                Ok(o) => o,
                Err(e) => {
                    fail(e.to_string());
                    return;
                }
            };
            if !pane(HubIn::Page(page)) {
                return;
            }
            while let Some(item) = events.next().await {
                let ok = match item {
                    StreamItem::Event(e) if e.event == "chat.delta" => {
                        pane(HubIn::Delta(Value::Object(e.data)))
                    }
                    StreamItem::Reset(page)
                    | StreamItem::Resumed {
                        exact: false,
                        data: page,
                    } => pane(HubIn::Page(page)),
                    StreamItem::End(_) => break,
                    _ => true,
                };
                if !ok {
                    break;
                }
            }
        }
        "chat.send" => {
            let text = call
                .args
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if let Err(e) = app.send(chat, text).await {
                fail(e.to_string());
            }
        }
        "chat.stop" => {
            if let Err(e) = app.stop(chat).await {
                fail(e.to_string());
            }
        }
        op => match app.hub().call_raw(op, call.args.clone()).await {
            Ok(page) => {
                if let Some(tag) = call.tag {
                    pane(HubIn::Paged { tag, page });
                }
            }
            Err(e) => {
                fail(e.to_string());
            }
        },
    }
}

/// The two error types' CLI word and text.
trait ErrorWord: std::fmt::Display {
    fn word(&self) -> String;
}

impl ErrorWord for ConnectError {
    fn word(&self) -> String {
        ConnectError::word(self)
    }
}

impl ErrorWord for faustian_link::LinkError {
    fn word(&self) -> String {
        faustian_link::LinkError::word(self)
    }
}

/// The top bar's hub text.
pub fn status_text(msg: Option<&FromHub>) -> String {
    match msg {
        None => "hub: bağlanıyor".into(),
        Some(FromHub::Ready { accounts }) => match accounts.as_slice() {
            [] => "hub: hazır · hesap yok".into(),
            [one] => format!("hub: hazır · {}", one.label.as_deref().unwrap_or(&one.id)),
            many => format!("hub: hazır · {} hesap", many.len()),
        },
        Some(FromHub::Failed { word, .. }) => format!("hub: {word}"),
        Some(_) => "hub: hazır".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn account(id: &str, label: Option<&str>) -> Account {
        Account {
            id: id.into(),
            label: label.map(str::to_string),
            tool: None,
            raw: json!({}),
        }
    }

    #[test]
    fn the_chat_subscription_keeps_the_panes_args_and_asks_for_the_full_page() {
        let s = chat_subscription(&json!({"chat": "hub:3", "tail": 50, "form": "lite"}));
        assert_eq!(s.op, "chat.subscribe");
        assert_eq!(s.args.get("chat"), Some(&json!("hub:3")));
        assert_eq!(s.args.get("tail"), Some(&json!(50)));
        assert_eq!(s.args.get("form"), Some(&json!("full")));
    }

    #[test]
    fn the_top_bar_says_where_the_hub_is() {
        assert_eq!(status_text(None), "hub: bağlanıyor");
        assert_eq!(
            status_text(Some(&FromHub::Ready { accounts: vec![] })),
            "hub: hazır · hesap yok"
        );
        assert_eq!(
            status_text(Some(&FromHub::Ready {
                accounts: vec![account("w", Some("İş"))]
            })),
            "hub: hazır · İş"
        );
        assert_eq!(
            status_text(Some(&FromHub::Ready {
                accounts: vec![account("a", None), account("b", None)]
            })),
            "hub: hazır · 2 hesap"
        );
        let failed = FromHub::Failed {
            word: "not-running".into(),
            why: "x".into(),
        };
        assert_eq!(status_text(Some(&failed)), "hub: not-running");
    }

    #[test]
    fn a_refused_root_comes_back_as_failed() {
        let e = ConnectError::Folder {
            path: "/x".into(),
            why: "no".into(),
        };
        let want = e.to_string();
        let t = spawn(Err(e));
        assert!(
            matches!(t.recv(), Some(FromHub::Failed { word, why }) if word == "failed" && why == want)
        );
    }
}
