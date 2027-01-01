//! The app's hub connection (Ü0): `faustian_hub_client::AppHub` on a tokio runtime of its
//! own thread, so the window's thread never waits on the hub. What happens there comes to the
//! window as [`FromHub`] (it polls [`HubThread::try_recv`] on its timer).
//!
//! The hub is the real faustiand. `cargo run -p faustian-app` builds no `faustiand` binary,
//! so the app starts the hub from its own executable (`faustian-app --hubd`, which runs
//! `faustiand::daemon`), unless `FAUSTIAN_HUBD` names another program. The data root is
//! `FAUSTIAN_HOME`, else `~/.faustian-preview`; v2's `~/.faustian` is refused
//! (`AppHub::opts`).

use crate::{kept, last};
use fa_chat_live::PageIn;
use fa_shell_live::{ShellIn, ToWindow};
use faustian_hub_client::{
    Account, AppHub, ConnectError, HubOpts, HubProgram, StartError, Starter,
};
use faustian_link::{EventStream, StreamItem, Subscription};
use s1_bridge::envelope::Envelope;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use tokio::sync::mpsc as tmpsc;
use tokio::sync::watch;

/// The argument that makes this executable the hub.
pub const HUBD_ARG: &str = "--hubd";

/// What the hub thread tells the window.
#[derive(Debug, Clone)]
pub enum FromHub {
    /// Connected (the hub was started if none ran); its accounts, and whether the hub counts
    /// this connection its proven window ([`proven_ui`]).
    Ready {
        accounts: Vec<Account>,
        proven_ui: bool,
    },
    /// No connection: the CLI word (`not-running`, `failed`, …) and the reason.
    Failed { word: String, why: String },
    /// The connection dropped after it was made (the hub died or stopped); the link is
    /// connecting again, starting a hub that crashed ([`watch`]). `why`: the link's reason.
    Lost { why: String },
    /// Dialling again because the proven window's place is free (`ui.free`, ehv13x): this window
    /// was let in unproven while it was taken. Not [`FromHub::Lost`]: the hub did not go. Until
    /// [`FromHub::Back`] the window says neither that it did not start the hub nor that it is
    /// lost; `Back` says whether it is the proven window now.
    Rejoining,
    /// Connected again after [`FromHub::Lost`] or [`FromHub::Rejoining`]; the accounts read anew, and whether the hub
    /// counts this connection its proven window (a hub this app started again does). The panes'
    /// streams come back on their own (faustian-link re-opens them; a new hub answers `reset`).
    Back {
        accounts: Vec<Account>,
        proven_ui: bool,
    },
    /// An account was signed in or out (in a terminal, say), as the hub saw it happen
    /// (`accounts.changed`): the accounts as they are now.
    Accounts { accounts: Vec<Account> },
    /// `agent.start` made this chat ([`ToHub::StartChat`]).
    Chat { chat: String },
    /// `agent.start` failed.
    StartFailed { why: String },
    /// [`ToHub::Reopen`]: the panes as they were ([`crate::kept`]), those the hub still has,
    /// in the layout's order; their layout; the focused one if it is among them.
    Panes {
        chats: Vec<String>,
        layout: crate::panes::Layout,
        focused: Option<String>,
    },
    /// [`ToHub::KeepPanes`] is done: these chats (those `chats.list` had) and layout are on
    /// disk.
    Kept {
        chats: Vec<String>,
        layout: crate::panes::Layout,
    },
    /// [`ToHub::Reopen`]: the hub no longer has the last chat (or none was kept).
    NothingToReopen,
    /// [`ToHub::Reopen`] found no panes to lay out, said before the last chat (or
    /// [`FromHub::NothingToReopen`]): why, as [`kept::Unread::word`] or `gone` (none of their
    /// chats is in the hub) or `no_list` (`chats.list` did not answer). No path, no chat.
    NoPanes { why: &'static str },
    /// [`ToHub::Close`] is done: the hub was asked to stop if idle, the connection closed.
    /// What `hub.stop` answered (`{stopping}`, and when it stays up `clients`, `working`,
    /// `terminals`: counts only), none when it was not answered.
    Closed(Option<serde_json::Value>),
    /// [`ToHub::Restart`] was asked: what `hub.stop` answered (`{stopping: true}`), none when it
    /// was not answered. The connection drops next and comes back to the new hub
    /// ([`FromHub::Lost`], [`FromHub::Back`]).
    Restarting(Option<serde_json::Value>),
    /// [`ToHub::Shown`]: the chat's project and branch (none when the hub does not list it).
    Shown {
        chat: String,
        shown: Option<crate::crumb::Shown>,
    },
}

/// What the window asks of the hub thread.
#[derive(Debug)]
pub enum ToHub {
    /// `agent.start {account, folder, prompt?, nickname?}`, answered with [`FromHub::Chat`].
    StartChat {
        account: String,
        folder: PathBuf,
        prompt: Option<String>,
        nickname: Option<String>,
    },
    /// Runs the shell page's pane against the hub (`fa_shell_live::run`, g3y7t7's
    /// `fa-shell-pane`) until `input` closes: what the shell island says and what the window
    /// asks go in on `input`, what to post to the island and what only the window can do come
    /// out on `out`. `folder` is where a new agent works when the page names none.
    Shell {
        folder: String,
        input: tmpsc::UnboundedReceiver<ShellIn>,
        out: tmpsc::UnboundedSender<ToWindow>,
    },
    /// Keeps this chat as the last one ([`crate::last`]): one the shell pane started.
    KeepLast(last::Last),
    /// Keeps the window's panes (in the layout's order), their layout and the focused one
    /// ([`crate::kept`]), each chat with its account and folder as `chats.list` has them.
    KeepPanes {
        chats: Vec<String>,
        layout: crate::panes::Layout,
        focused: Option<String>,
    },
    /// Runs `chat`'s pane against the hub (`fa_chat_live::run`) until `page` closes: what its
    /// island says goes in on `page`, the envelopes to post to it come out on `post`.
    Live {
        chat: String,
        page: tmpsc::UnboundedReceiver<PageIn>,
        post: tmpsc::UnboundedSender<Envelope>,
    },
    /// Runs the terminal drawer's island against the hub ([`crate::term::run`]) until `page`
    /// closes: the user's running terminal, or a new one in `folder`.
    Term {
        folder: String,
        page: tmpsc::UnboundedReceiver<crate::term::PageIn>,
        post: tmpsc::UnboundedSender<Envelope>,
    },
    /// The panes as they were ([`crate::kept`]), those the hub still has: [`FromHub::Panes`];
    /// with none of them, the last chat ([`crate::last`]) if the hub still has it:
    /// [`FromHub::Chat`]; else [`FromHub::NothingToReopen`].
    Reopen,
    /// The window is closing: `hub.stop {ifIdle}` (the hub ends now unless an agent is at work
    /// or another client is connected), then close; answered with [`FromHub::Closed`]. Asking
    /// it closes the hub starter at once ([`HubThread::ask`]).
    Close,
    /// As [`ToHub::Close`], but `hub.stop` without `ifIdle`: the hub stops now and its agents
    /// with it, turns at work too (the close question's "Durdur ve çık").
    CloseStopping,
    /// "Ajanları durdurup hub'ı yeniden başlat", asked in a window the hub does not take as its
    /// proven one (plan/19-pencere-kaniti-tr.md §2c): `hub.stop` without `ifIdle` on the app's
    /// connection, which stays open. The hub stops now with its agents, turns at work too; the
    /// connection then starts a new hub, as for one lost ([`HubOpts::keep_hub`]), and that hub
    /// gets this app's window key on its stdin. Nothing else is asked: it only stops. Answered
    /// with [`FromHub::Restarting`].
    ///
    /// [`HubOpts::keep_hub`]: faustian_hub_client::HubOpts::keep_hub
    Restart,
    /// How many agents are at work (`hub.status`'s `working`), on `reply`; none is sent when
    /// the hub does not answer.
    Working(mpsc::Sender<usize>),
    /// This chat is shown: its project and branch for the top bar (`chats.list`'s row, its
    /// folder's git head), answered with [`FromHub::Shown`].
    Shown(String),
}

/// Asks the hub thread how many agents are at work, from any thread (the macOS terminate
/// hook's too).
#[derive(Clone)]
pub struct Asker(tmpsc::UnboundedSender<ToHub>);

impl Asker {
    /// How many agents are at work, as the hub says within `wait`; none when it does not.
    pub fn working(&self, wait: std::time::Duration) -> Option<usize> {
        let (reply, answer) = mpsc::channel();
        self.0.send(ToHub::Working(reply)).ok()?;
        answer.recv_timeout(wait).ok()
    }
}

pub struct HubThread {
    rx: mpsc::Receiver<FromHub>,
    tx: tmpsc::UnboundedSender<ToHub>,
    /// The connection's hub starter (its clones share what it spawned and whether it is
    /// closed).
    starter: Option<Starter>,
}

impl HubThread {
    /// Asks the hub thread for something; its answer comes through [`HubThread::try_recv`].
    ///
    /// [`ToHub::Close`] first closes the hub starter, here and now: a closing app starts no
    /// hub behind it, though the hub thread reads the ask only once it is connected (a first
    /// start still waiting for its hub) or after other work.
    pub fn ask(&self, what: ToHub) {
        if let (ToHub::Close | ToHub::CloseStopping, Some(starter)) = (&what, &self.starter) {
            starter.close();
        }
        let _ = self.tx.send(what);
    }

    /// An [`Asker`] of this thread.
    pub fn asker(&self) -> Asker {
        Asker(self.tx.clone())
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
/// executable with [`HUBD_ARG`] as the hub unless `FAUSTIAN_HUBD` is set. A hub this app starts
/// gets the app's language (`FAUSTIAN_LANG`: `tr` or `en`): it names a new chat in it ("Sohbet
/// N", "Chat N"), and that name is the chat's own, one no other chat may take. A hub that is
/// running already keeps its own.
pub fn opts() -> Result<HubOpts, ConnectError> {
    let mut o = AppHub::opts()?;
    let named =
        std::env::var_os(faustian_hub_client::start::HUBD_ENV).is_some_and(|p| !p.is_empty());
    if !named && let Ok(exe) = std::env::current_exe() {
        o.starter.program = Some(HubProgram::new(exe).arg(HUBD_ARG));
    }
    let lang = crate::chat::language();
    o.starter.program = o.starter.program.take().map(|p| p.env(LANG_ENV, lang));
    Ok(o)
}

/// The variable a hub reads its language from (faustiand's `LANG_ENV`).
const LANG_ENV: &str = "FAUSTIAN_LANG";

/// Starts the hub thread: connect (starting the hub when none answers), list accounts, then
/// carry out what the window asks ([`ToHub`]).
pub fn spawn(opts: Result<HubOpts, ConnectError>) -> HubThread {
    let starter = opts.as_ref().ok().map(|o| o.starter.clone());
    let (tx, rx) = mpsc::channel();
    let tx = WindowTx(tx);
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
                // The connection is followed before the window hears it is ready: a hub that
                // dies right after the ready is said as lost too. (Followed after, a hub dying
                // between the two was never said: the stream then opened on a redial.)
                let events = follow(&app).await;
                let proven = proven_ui(&app).await;
                let msg = match app.accounts().await {
                    Ok(accounts) => FromHub::Ready {
                        accounts,
                        proven_ui: proven,
                    },
                    Err(e) => failed(&e),
                };
                if tx.send(msg).is_err() {
                    return;
                }
                // The connection from now on: dropped, back, or gone for good.
                if let Some(events) = events {
                    tokio::spawn(watch(app.clone(), events, tx.clone(), proven));
                }
                // Where each chat's page was when it went: one for the app's life, so a chat
                // shown again is put back there (`fa_chat_pane::views`).
                let views = fa_chat_live::Views::default();
                // A chat closed or deleted loses its place there, so they do not pile up.
                tokio::spawn(fa_chat_live::follow_views(
                    app.clone(),
                    views.clone(),
                    |_| {},
                ));
                // The last chat is kept by one task, the latest asked ([`keep_last`]): the
                // window's (`ToHub::KeepLast`) and a started chat's, in the order asked.
                let (last_keep, last_keeping) = watch::channel(None);
                tokio::spawn(keep_last(root.clone(), last_keeping));
                // The panes are kept by one task, one ask at a time ([`keep_panes`]).
                let (keep, keeping) = watch::channel(None);
                let lister = app.clone();
                tokio::spawn(keep_panes(
                    root.clone(),
                    keeping,
                    move || {
                        let app = lister.clone();
                        async move { app.hub().call_raw("chats.list", json!({})).await.ok() }
                    },
                    tx.clone(),
                ));
                // Each other request on its own task: a slow call never holds up the next one.
                while let Some(what) = asks.recv().await {
                    if let ToHub::KeepPanes {
                        chats,
                        layout,
                        focused,
                    } = what
                    {
                        keep.send_replace(Some((chats, layout, focused)));
                        continue;
                    }
                    if let ToHub::KeepLast(kept) = what {
                        last_keep.send_replace(Some(kept));
                        continue;
                    }
                    if let ToHub::Close | ToHub::CloseStopping = what {
                        let if_idle = matches!(what, ToHub::Close);
                        // Asked on the app's own connection, then it is closed: the hub counts
                        // the asker out, and only the asker. A connection closed just before
                        // is still counted for a moment (its writer gets up to 2 s), and the
                        // hub would stay up with its agents for its idle time. The starter is
                        // closed already ([`HubThread::ask`]): the hub stopping starts none.
                        let answer = app
                            .hub()
                            .call_raw("hub.stop", json!({"ifIdle": if_idle}))
                            .await
                            .ok();
                        app.close().await;
                        let _ = tx.send(FromHub::Closed(answer));
                        return;
                    }
                    let (app, tx, root) = (app.clone(), tx.clone(), root.clone());
                    let (views, keep_last) = (views.clone(), last_keep.clone());
                    tokio::spawn(async move {
                        carry_out(&app, &root, &views, what, &tx, &keep_last).await;
                    });
                }
            });
        })
        .expect("a thread can be spawned");
    HubThread {
        rx,
        tx: ask,
        starter,
    }
}

/// What [`ToHub::KeepPanes`] asks to keep: the chats in the layout's order, the layout and the
/// focused one.
type Panes = (Vec<String>, crate::panes::Layout, Option<String>);

/// Keeps the panes asked ([`ToHub::KeepPanes`]), each chat with its account and folder from
/// `list` (`chats.list`), one ask at a time and, when one is done, the latest asked (those asked
/// while it was kept are passed over). Each ask on its own task, one whose `chats.list` came back
/// late was written over a later one: the older panes were on disk. [`FromHub::Kept`] says each
/// one on disk.
async fn keep_panes<L, F>(
    root: PathBuf,
    mut asked: watch::Receiver<Option<Panes>>,
    list: L,
    tx: WindowTx,
) where
    L: Fn() -> F,
    F: std::future::Future<Output = Option<serde_json::Value>>,
{
    while asked.changed().await.is_ok() {
        let Some((chats, layout, focused)) = asked.borrow_and_update().clone() else {
            continue;
        };
        let Some(list) = list().await else {
            continue;
        };
        let panes = kept::of(&chats, layout, focused.as_deref(), &list);
        match kept::save(&root, &panes) {
            Ok(()) => {
                let chats = panes.panes.into_iter().map(|p| p.chat).collect();
                let _ = tx.send(FromHub::Kept { chats, layout });
            }
            Err(e) => crate::errln!("faustian-app: the panes were not kept: {e}"),
        }
    }
}

/// Keeps the last chat asked ([`crate::last`]), one at a time, the latest asked when one is done:
/// each on its own task, the files were written in no set order, and an older one could stay.
async fn keep_last(root: PathBuf, mut asked: watch::Receiver<Option<last::Last>>) {
    while asked.changed().await.is_ok() {
        let Some(kept) = asked.borrow_and_update().clone() else {
            continue;
        };
        if let Err(e) = last::save(&root, &kept) {
            crate::errln!("faustian-app: the last chat was not kept: {e}");
        }
    }
}

/// The hub thread's messages to the window: each one sent wakes the window's tick
/// ([`crate::wake`]), which reads them.
#[derive(Clone)]
struct WindowTx(mpsc::Sender<FromHub>);

impl WindowTx {
    fn send(&self, msg: FromHub) -> Result<(), mpsc::SendError<FromHub>> {
        let sent = self.0.send(msg);
        crate::wake::wake();
        sent
    }
}

/// A pane's way to the window whose posts wake the window's tick ([`crate::wake`]): a task on
/// the hub thread hands each one on, then wakes it. It ends with the pane (or the window).
fn waking<T: Send + 'static>(out: tmpsc::UnboundedSender<T>) -> tmpsc::UnboundedSender<T> {
    let (tx, mut posts) = tmpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Some(post) = posts.recv().await {
            if out.send(post).is_err() {
                break;
            }
            crate::wake::wake();
        }
    });
    tx
}

/// The hub event [`watch`] subscribes to: an account signed in or out.
const ACCOUNTS_CHANGED: &str = "accounts.changed";

/// The hub event [`watch`] subscribes to: the proven window's place is free (ehv13x).
const UI_FREE: &str = "ui.free";

/// The stream [`watch`] follows: `accounts.changed` and `ui.free` only (`events.subscribe`).
/// None (said on stderr) if it could not be opened.
async fn follow(app: &AppHub) -> Option<EventStream> {
    let mut args = serde_json::Map::new();
    args.insert("kinds".into(), json!([ACCOUNTS_CHANGED, UI_FREE]));
    match app.hub().subscribe(Subscription::events(args)).await {
        Ok((_, events)) => Some(events),
        Err(e) => {
            crate::errln!("faustian-app: the connection is not followed: {e}");
            None
        }
    }
}

/// Follows the connection while the app runs: its stream ([`follow`]) gives each sign-in or
/// sign-out as it happens ([`FromHub::Accounts`]), and says when the link drops
/// ([`FromHub::Lost`]) and when it is back, to the same hub or to a new one ([`FromHub::Back`],
/// the accounts read again). It ends when the stream does: the link closed (the window is
/// closing) or reconnecting gave up ([`FromHub::Failed`]).
///
/// ehv13x: a window let in unproven (`proven`: as the hub said at [`FromHub::Ready`]) because
/// the proven window's place was taken dials again, once, when the hub says it is free
/// (`ui.free`, [`redials`]): [`FromHub::Rejoining`], then [`FromHub::Back`] with what the hub
/// says now. The hub seats it only by its proof or the verifier, as any window.
async fn watch(app: AppHub, mut events: EventStream, tx: WindowTx, mut proven: bool) {
    let mut lost = false;
    // The `ui.free` dialled again for, and whether that dial is under way.
    let mut redialled: Option<u64> = None;
    let mut rejoining = false;
    while let Some(item) = events.next().await {
        let msg = match item {
            StreamItem::Event(e) if e.event == UI_FREE => {
                if !redials(&mut redialled, e.seq, proven || rejoining) {
                    continue;
                }
                rejoining = true;
                app.hub().link().redial();
                FromHub::Rejoining
            }
            // A dial asked for: not a lost hub.
            StreamItem::Disconnected(_) if !lost && rejoining => {
                lost = true;
                continue;
            }
            StreamItem::Disconnected(e) if !lost => {
                lost = true;
                FromHub::Lost { why: e.to_string() }
            }
            StreamItem::Resumed { .. } | StreamItem::Reset(_) if lost => {
                lost = false;
                rejoining = false;
                proven = proven_ui(&app).await;
                match app.accounts().await {
                    Ok(accounts) => FromHub::Back {
                        accounts,
                        proven_ui: proven,
                    },
                    Err(e) => failed(&e),
                }
            }
            StreamItem::Event(e) if e.event == ACCOUNTS_CHANGED => FromHub::Accounts {
                accounts: faustian_hub_client::app::accounts_of(&serde_json::Value::Object(e.data)),
            },
            StreamItem::End(e) => {
                // The window's own close ends the link too; it no longer listens by then.
                let _ = tx.send(failed(&e));
                return;
            }
            _ => continue,
        };
        if tx.send(msg).is_err() {
            return;
        }
    }
}

/// Whether `ui.free` number `seq` makes this window dial again (ehv13x): not when it is the
/// proven window already, or is dialling again (`proven_or_dialling`); once for each `ui.free`
/// (`seen`: the last one it dialled for), so the same one said again (a replay) dials no more.
fn redials(seen: &mut Option<u64>, seq: Option<u64>, proven_or_dialling: bool) -> bool {
    if proven_or_dialling || seq.is_none() || *seen == seq {
        return false;
    }
    *seen = seq;
    true
}

/// `why`: what happened and what to do, in a sentence the window shows, then the detail.
fn failed(e: &dyn ErrorWord) -> FromHub {
    FromHub::Failed {
        word: e.word(),
        why: format!("{}\n{e}", e.what_to_do()),
    }
}

/// One request: `agent.start` (the chat is kept as the last one), a chat's pane, or the last
/// chat again.
async fn carry_out(
    app: &AppHub,
    root: &Path,
    views: &fa_chat_live::Views,
    what: ToHub,
    tx: &WindowTx,
    keep_last: &watch::Sender<Option<last::Last>>,
) {
    match what {
        ToHub::StartChat {
            account,
            folder,
            prompt,
            nickname,
        } => {
            let mut args = json!({"account": account, "folder": folder.display().to_string()});
            if let Some(p) = prompt {
                args["prompt"] = json!(p);
            }
            if let Some(n) = nickname {
                args["nickname"] = json!(n);
            }
            let started = match app.hub().call_raw("agent.start", args).await {
                Ok(v) => faustian_hub_client::app::started_of(v),
                Err(e) => Err(e),
            };
            let msg = match started {
                Ok(c) => {
                    let kept = last::Last {
                        chat: c.chat.clone(),
                        account,
                        folder: folder.display().to_string(),
                    };
                    keep_last.send_replace(Some(kept));
                    FromHub::Chat { chat: c.chat }
                }
                Err(e) => FromHub::StartFailed { why: e.to_string() },
            };
            let _ = tx.send(msg);
        }
        ToHub::Shell { folder, input, out } => {
            let logo_base = crate::shell::LOGO_BASE.to_string();
            fa_shell_live::run(app.clone(), folder, logo_base, input, waking(out)).await;
        }
        ToHub::Live { chat, page, post } => {
            // Its draft on disk, under the data root (`fa_chat_pane::drafts`).
            let drafts = Some(fa_chat_live::Drafts::under(root));
            let views = Some(views.clone());
            fa_chat_live::run_keeping(app.clone(), chat, page, waking(post), drafts, views).await;
        }
        ToHub::Term { folder, page, post } => {
            crate::term::run(app.clone(), Some(folder), page, waking(post)).await;
        }
        ToHub::Reopen => {
            let panes = kept::loaded(root);
            let last = last::load(root);
            let list = if panes.is_ok() || last.is_some() {
                app.hub().call_raw("chats.list", json!({})).await.ok()
            } else {
                None
            };
            let found = match (&panes, &list) {
                (Ok(panes), Some(list)) => Some(panes.found(list)).filter(|f| !f.0.is_empty()),
                _ => None,
            };
            let msg = if let Some((chats, layout, focused)) = found {
                FromHub::Panes {
                    chats,
                    layout,
                    focused,
                }
            } else {
                let why = match (panes, &list) {
                    (Err(unread), _) => unread.word(),
                    (Ok(_), None) => "no_list",
                    (Ok(_), Some(_)) => "gone",
                };
                let _ = tx.send(FromHub::NoPanes { why });
                match (list, last) {
                    (Some(list), Some(last)) if last.find(&list) => {
                        FromHub::Chat { chat: last.chat }
                    }
                    _ => FromHub::NothingToReopen,
                }
            };
            let _ = tx.send(msg);
        }
        ToHub::Working(reply) => {
            if let Ok(status) = app.hub().call_raw("hub.status", json!({})).await {
                let n = status["working"].as_u64().unwrap_or(0);
                let _ = reply.send(usize::try_from(n).unwrap_or(usize::MAX));
            }
        }
        ToHub::Restart => {
            let answer = app
                .hub()
                .call_raw("hub.stop", json!({"ifIdle": false}))
                .await
                .ok();
            let _ = tx.send(FromHub::Restarting(answer));
        }
        ToHub::Shown(chat) => {
            let shown = match app.hub().call_raw("chats.list", json!({})).await {
                Ok(chats) => chats.as_array().and_then(|rows| {
                    let row = rows.iter().find(|r| r["key"] == chat.as_str())?;
                    crate::crumb::shown(row)
                }),
                Err(_) => None,
            };
            let _ = tx.send(FromHub::Shown { chat, shown });
        }
        // The ask loop handles them.
        ToHub::Close | ToHub::CloseStopping | ToHub::KeepPanes { .. } | ToHub::KeepLast(_) => {}
    }
}

/// The two error types' CLI word and text, and what the window says of them.
trait ErrorWord: std::fmt::Display {
    fn word(&self) -> String;
    fn what_to_do(&self) -> String;
}

const SERVICE: &str = "Faustian'ın arka plan hizmeti";
const SERVICE_EN: &str = "Faustian's background service";

impl ErrorWord for ConnectError {
    fn word(&self) -> String {
        ConnectError::word(self)
    }

    /// In the user's language ([`crate::lang`]).
    fn what_to_do(&self) -> String {
        let tr = crate::lang::turkish();
        match self {
            ConnectError::NotAnswering { pid: Some(p), .. } => {
                let kill = if cfg!(windows) {
                    format!("taskkill /PID {p} /F")
                } else {
                    format!("kill {p}")
                };
                if tr {
                    format!(
                        "{SERVICE} yanıt vermiyor: eski bir süreç takılı kalmış (pid {p}). Onu \
                         kapatın ({kill}), sonra uygulamayı yeniden açın."
                    )
                } else {
                    format!(
                        "{SERVICE_EN} does not answer: an old process is stuck (pid {p}). End \
                         it ({kill}), then open the app again."
                    )
                }
            }
            ConnectError::NotAnswering { pid: None, .. } => {
                if tr {
                    format!(
                        "{SERVICE}nin adresini yanıt vermeyen bir süreç tutuyor. Uygulamayı \
                         kapatıp yeniden açın; sürerse bilgisayarı yeniden başlatın."
                    )
                } else {
                    format!(
                        "A process that does not answer holds the address of {SERVICE_EN}. \
                         Close the app and open it again; if it goes on, restart the computer."
                    )
                }
            }
            ConnectError::V2HubRunning { .. } => crate::lang::pick(
                tr,
                "Eski bir Faustian (sürüm 2) çalışıyor. Önce onu kapatın, sonra uygulamayı \
                 yeniden açın.",
                "An old Faustian (version 2) is running. Close it first, then open the app \
                 again.",
            )
            .into(),
            ConnectError::Start(StartError::NoProgram | StartError::Spawn { .. }) => {
                if tr {
                    format!("{SERVICE} çalıştırılamadı. Uygulamayı yeniden kurun.")
                } else {
                    format!("{SERVICE_EN} could not be run. Install the app again.")
                }
            }
            ConnectError::Folder { path, .. }
            | ConnectError::Start(StartError::Folder { path, .. }) => {
                if tr {
                    format!(
                        "Faustian'ın veri klasörü kullanılamıyor ({}). Ayrıntı aşağıda.",
                        path.display()
                    )
                } else {
                    format!(
                        "Faustian's data folder cannot be used ({}). The detail is below.",
                        path.display()
                    )
                }
            }
            ConnectError::Start(_) | ConnectError::NotRunning(_) => {
                if tr {
                    format!(
                        "{SERVICE} başlamadı. Uygulamayı yeniden açmayı deneyin; neden aşağıda, \
                         günlüğün son satırlarıyla."
                    )
                } else {
                    format!(
                        "{SERVICE_EN} did not start. Try opening the app again; why is below, \
                         with the last lines of its log."
                    )
                }
            }
            ConnectError::Link(_) => {
                if tr {
                    format!("{SERVICE}ne bağlanılamadı. Ayrıntı aşağıda.")
                } else {
                    format!("Could not connect to {SERVICE_EN}. The detail is below.")
                }
            }
        }
    }
}

impl ErrorWord for faustian_link::LinkError {
    fn word(&self) -> String {
        faustian_link::LinkError::word(self)
    }

    fn what_to_do(&self) -> String {
        if crate::lang::turkish() {
            format!("{SERVICE} hesapları vermedi. Uygulamayı yeniden açmayı deneyin.")
        } else {
            format!("{SERVICE_EN} did not give the accounts. Try opening the app again.")
        }
    }
}

/// Whether the hub counts `app`'s connection its proven window: `provenUi` of its own row in
/// `hub.metrics` (plan/19-pencere-kaniti-tr.md). No answer counts as not.
async fn proven_ui(app: &AppHub) -> bool {
    let me = app.hub().welcome().client.clone();
    let Ok(m) = app.hub().call_raw("hub.metrics", json!({})).await else {
        return false;
    };
    m["clients"]
        .as_array()
        .and_then(|c| c.iter().find(|r| r["id"] == me.as_str()))
        .and_then(|r| r["provenUi"].as_bool())
        .unwrap_or(false)
}

/// Where the hub is, as the shell page's rail draws it: `{type: "hubStatus", state, note?}`,
/// `state` being `starting` (connecting at first), `ready` (also once it is back) or `lost`
/// (the connection dropped and it is connecting again, or the hub could not be reached), with
/// `note` only when lost: the short words the rail says then ([`lost_note`]).
pub fn hub_status(msg: Option<&FromHub>) -> serde_json::Value {
    match msg {
        Some(FromHub::Ready { .. } | FromHub::Back { .. }) => {
            json!({"type": "hubStatus", "state": "ready"})
        }
        Some(FromHub::Lost { .. } | FromHub::Failed { .. }) => {
            json!({"type": "hubStatus", "state": "lost", "note": lost_note(msg)})
        }
        _ => json!({"type": "hubStatus", "state": "starting"}),
    }
}

/// [`hub_status`] for the shell page: `shell.pageMsg {page: "hub", msg}`, which the page hears
/// as a `faustian-page` event (`assets/shell/compat.js`).
pub fn hub_status_msg(status: &serde_json::Value) -> Envelope {
    Envelope::event("shell.pageMsg", Some(json!({"page": "hub", "msg": status})))
}

/// The rail's words while the hub is lost (`note` in [`hub_status`]): that the connection
/// dropped and is being made again, or what happened when the hub could not be reached (its
/// first line; the detail is under the top bar). Nothing otherwise.
pub fn lost_note(msg: Option<&FromHub>) -> Option<String> {
    lost_note_in(crate::lang::turkish(), msg)
}

/// [`lost_note`] in Turkish or in English.
pub fn lost_note_in(turkish: bool, msg: Option<&FromHub>) -> Option<String> {
    match msg {
        // Said until the connection is back, which needs nothing from the user.
        Some(FromHub::Lost { .. }) => Some(
            crate::lang::pick(
                turkish,
                "hub bağlantısı koptu, yeniden bağlanıyor…",
                "the hub connection dropped, connecting again…",
            )
            .into(),
        ),
        Some(FromHub::Failed { why, .. }) => Some(why.lines().next().unwrap_or("").into()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// ehv13x: a window let in unproven dials again once for each `ui.free`, never for the same
    /// one twice (a replay), never while it dials already or once it is proven; a later one gives
    /// it one more try.
    #[test]
    fn one_dial_for_each_ui_free_and_none_once_proven() {
        let mut seen = None;
        assert!(redials(&mut seen, Some(7), false), "the first");
        assert!(!redials(&mut seen, Some(7), false), "the same one again");
        assert!(!redials(&mut seen, Some(8), true), "dialling, or proven");
        assert!(
            redials(&mut seen, Some(8), false),
            "a later one: one more try"
        );
        assert!(!redials(&mut seen, Some(8), false));
        assert!(
            !redials(&mut seen, None, false),
            "no seq: not one of the hub's"
        );
        assert_eq!(seen, Some(8));
    }

    #[tokio::test]
    async fn the_panes_are_kept_one_ask_at_a_time_and_the_latest_asked_stays_on_disk() {
        use crate::panes::Layout;
        let dir = tempfile::tempdir().unwrap();
        let (keep, keeping) = watch::channel(None);
        let (tx, rx) = mpsc::channel();
        // The first ask's chats.list comes back only when let go (`go`), once the later asks
        // were made and the runtime had its turn: on a task of its own each, the later ask was
        // on disk by then and the first one went over it.
        let calls = Arc::new(AtomicUsize::new(0));
        let go = Arc::new(tokio::sync::Notify::new());
        let list = {
            let (calls, go) = (calls.clone(), go.clone());
            move || {
                let first = calls.fetch_add(1, Ordering::SeqCst) == 0;
                let go = go.clone();
                async move {
                    if first {
                        go.notified().await;
                    }
                    let row = |k: &str| json!({"key": k, "account": "claude", "folder": "/a"});
                    Some(json!([row("hub:1"), row("hub:2"), row("hub:3")]))
                }
            }
        };
        let keeper = tokio::spawn(keep_panes(
            dir.path().to_path_buf(),
            keeping,
            list,
            WindowTx(tx),
        ));
        let ask = |chats: &[&str], layout| {
            Some((
                chats.iter().map(|c| (*c).to_string()).collect::<Vec<_>>(),
                layout,
                None,
            ))
        };
        keep.send_replace(ask(&["hub:1"], Layout::Grid));
        while calls.load(Ordering::SeqCst) == 0 {
            tokio::task::yield_now().await;
        }
        keep.send_replace(ask(&["hub:1", "hub:2"], Layout::Grid));
        keep.send_replace(ask(&["hub:1", "hub:2", "hub:3"], Layout::Stack));
        // The test's runtime has one thread: each yield lets every task that can go on run
        // (an ask on a task of its own: its chats.list, its file and its word, without a wait).
        for _ in 0..16 {
            tokio::task::yield_now().await;
        }
        go.notify_one();
        drop(keep);
        keeper.await.unwrap();
        let on_disk = kept::load(dir.path()).expect("kept");
        assert_eq!(on_disk.layout, "stack");
        assert_eq!(on_disk.panes.len(), 3);
        // Each one on disk said, in the order asked; the one passed over not.
        let said: Vec<(Vec<String>, Layout)> = rx
            .try_iter()
            .filter_map(|m| match m {
                FromHub::Kept { chats, layout } => Some((chats, layout)),
                _ => None,
            })
            .collect();
        assert_eq!(
            said,
            [
                (vec!["hub:1".to_string()], Layout::Grid),
                (
                    vec!["hub:1".to_string(), "hub:2".into(), "hub:3".into()],
                    Layout::Stack
                ),
            ]
        );
        // Two asks there.
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    fn account(id: &str, label: Option<&str>) -> Account {
        Account {
            id: id.into(),
            label: label.map(str::to_string),
            tool: None,
            raw: json!({}),
        }
    }

    /// The rail hears the hub starting, ready (also once it is back), or lost (dropped, or not
    /// reached) with [`lost_note`] as its note; as a page message the shell page
    /// dispatches.
    #[test]
    fn the_rail_hears_where_the_hub_is() {
        assert_eq!(
            hub_status(None),
            json!({"type": "hubStatus", "state": "starting"})
        );
        let ready = FromHub::Ready {
            accounts: vec![],
            proven_ui: false,
        };
        assert_eq!(
            hub_status(Some(&ready)),
            json!({"type": "hubStatus", "state": "ready"})
        );
        assert_eq!(
            hub_status(Some(&FromHub::Back {
                accounts: vec![],
                proven_ui: false,
            })),
            json!({"type": "hubStatus", "state": "ready"})
        );
        let lost = FromHub::Lost { why: "gone".into() };
        assert_eq!(
            hub_status(Some(&lost)),
            json!({"type": "hubStatus", "state": "lost",
                "note": "hub bağlantısı koptu, yeniden bağlanıyor…"})
        );
        let failed = FromHub::Failed {
            word: "x".into(),
            why: "y".into(),
        };
        let down = hub_status(Some(&failed));
        assert_eq!(down["state"], "lost");
        assert_eq!(down["note"], "y");
        let env = hub_status_msg(&hub_status(Some(&ready)));
        assert_eq!(env.t, "shell.pageMsg");
        assert_eq!(
            env.b,
            Some(json!({"page": "hub", "msg": {"type": "hubStatus", "state": "ready"}}))
        );
    }

    #[test]
    fn the_top_bar_says_where_the_hub_is() {
        // Nothing while it starts or is ready: the rail says those.
        assert_eq!(lost_note(None), None);
        assert_eq!(
            lost_note(Some(&FromHub::Ready {
                accounts: vec![],
                proven_ui: true,
            })),
            None
        );
        assert_eq!(
            lost_note(Some(&FromHub::Back {
                accounts: vec![account("w", Some("İş"))],
                proven_ui: true,
            })),
            None
        );
        let lost = FromHub::Lost {
            why: "disconnected: eof".into(),
        };
        assert_eq!(
            lost_note(Some(&lost)).as_deref(),
            Some("hub bağlantısı koptu, yeniden bağlanıyor…")
        );
        // In English for a user whose language is not Turkish.
        assert_eq!(
            lost_note_in(false, Some(&lost)).as_deref(),
            Some("the hub connection dropped, connecting again…")
        );
        let failed = FromHub::Failed {
            word: "not-running".into(),
            why: "Hizmet başlamadı.\nthe detail".into(),
        };
        assert_eq!(
            lost_note(Some(&failed)).as_deref(),
            Some("Hizmet başlamadı."),
            "what happened, without the detail"
        );
    }

    #[test]
    fn a_refused_root_comes_back_as_failed() {
        let e = ConnectError::Folder {
            path: "/x".into(),
            why: "no".into(),
        };
        let want = e.to_string();
        let t = spawn(Err(e));
        assert!(matches!(t.recv(), Some(FromHub::Failed { word, why })
                if word == "failed" && why.starts_with("Faustian'ın veri klasörü kullanılamıyor (/x)")
                    && why.ends_with(&format!("\n{want}"))));
    }

    /// Each way the hub cannot be reached says what happened and what to do, then the detail.
    #[test]
    fn each_start_failure_says_what_to_do() {
        let says = |e: ConnectError| match failed(&e) {
            FromHub::Failed { why, .. } => {
                assert!(why.ends_with(&e.to_string()), "the detail stays: {why}");
                why.lines().next().unwrap().to_string()
            }
            _ => unreachable!(),
        };
        let hung = says(ConnectError::NotAnswering {
            pid: Some(4321),
            why: "no welcome".into(),
        });
        assert!(hung.contains("takılı kalmış (pid 4321)"), "{hung}");
        assert!(
            hung.contains("4321 /F)") || hung.contains("kill 4321"),
            "{hung}"
        );
        assert!(hung.ends_with("uygulamayı yeniden açın."), "{hung}");
        let held = says(ConnectError::NotAnswering {
            pid: None,
            why: "x".into(),
        });
        assert!(held.contains("yanıt vermeyen bir süreç tutuyor"), "{held}");
        let v2 = says(ConnectError::V2HubRunning { protocol: 3 });
        assert!(v2.starts_with("Eski bir Faustian (sürüm 2)"), "{v2}");
        let crashed = says(ConnectError::Start(StartError::Failed {
            status: "exit status: 1".into(),
            log_tail: "faustiand: cannot start: lock".into(),
        }));
        assert!(crashed.contains("başlamadı"), "{crashed}");
        let slow = says(ConnectError::Start(StartError::Timeout {
            waited: std::time::Duration::from_secs(10),
            log_tail: String::new(),
        }));
        assert!(slow.contains("başlamadı"), "{slow}");
        let missing = says(ConnectError::Start(StartError::NoProgram));
        assert!(missing.contains("yeniden kurun"), "{missing}");
        let folder = says(ConnectError::Start(StartError::Folder {
            path: "/data".into(),
            error: "permission denied".into(),
        }));
        assert!(
            folder.contains("veri klasörü kullanılamıyor (/data)"),
            "{folder}"
        );
        let link = says(ConnectError::Link(
            faustian_link::LinkError::Unauthenticated("cookie".into()),
        ));
        assert!(link.contains("bağlanılamadı"), "{link}");
    }
}
