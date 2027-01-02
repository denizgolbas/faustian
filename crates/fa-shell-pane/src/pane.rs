//! The shell pane's state machine: what the page and the hub said in, what to post, call and
//! do out (as faustian-app's window did with `shell_state`: `on_shell`, `show_chat`,
//! `push_shell`, `start_agent`).
//!
//! Page side (bridge v1, shell kind): `sys.ready` asks for the state (`shell.state {page:
//! "v2", data}`); `shell.openChat {chat}` and a row's `show` show a chat; `shell.newChat` and
//! the area's `newAgent` open the new agent dialog (`shell.pageMsg {page: "v2", msg}` with its
//! data); its `newStart` becomes `agent.start`, answered `newDone`; `shell.pageMsg {page:
//! "layout", msg: {slot}}` says where the chat's island goes. A row's `close` becomes
//! `chat.close`, `forget` `chat.forget`, `rename` `chat.rename` (both by key or by name),
//! `flag` `chat.flag`, `act: "continue"` `chat.send "Devam et"`; each answered call is said to
//! the window ([`App::Called`]); `route: "history"` fetches
//! `chats.history` and draws it, `historyPick` / `historyDays` redraw it, `historySearch`
//! asks `chats.search` for the history's search box (the answer for its latest text), `resume` opens a
//! closed chat again (`chat.resume`) and shows it. Hub side: the chat list and the accounts
//! redraw the page; `chat.gone` takes a shown chat that closed away (the open chat that did
//! something last is shown instead, [`App::Show`]; [`App::Hide`] when none is left).

use crate::state::{
    self, Account, Ask, Flag, Layout, MAX_PANES, PaneOp, Panes, Route, Shell, Start,
};
use fa_chat_pane::attach::Attachments;
use s1_bridge::envelope::Envelope;
use serde_json::{Value, json};

/// What the dialog says when an agent is already starting.
/// How many picked folders the dialog lists (v2 kept a short list of recent ones).
const PICKED_MAX: usize = 8;
/// How many ended owner cards the pane remembers ([`ShellPane`]'s `owner_ended`).
const OWNER_ENDED: usize = 32;

/// The limit registry's key of "Biten maddenin sohbeti kapansın" (v2's
/// `faustian.projects.closeFinishedChats`).
const CLOSE_FINISHED: &str = "projects.closeFinishedChats";
/// The limit registry's "Yazı boyutu" (px; design/'s `faustian ui font-size`).
const FONT_SIZE: &str = "ui.fontSize";

pub const BUSY: &str = "Başka bir ajan başlıyor; biraz sonra yeniden dene.";

/// A hub call: `op` with `args`; a tagged one is answered as [`HubIn::Reply`] with its tag.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub op: &'static str,
    pub args: Value,
    pub tag: Option<u32>,
}

/// Where the chat's island goes: the page's middle column, in the page's CSS pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slot {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Slot {
    /// The layout message's `slot` (`{x, y, w, h}`); none, or one under a pixel, is no place.
    pub fn of(v: &Value) -> Option<Slot> {
        let n = |k: &str| v[k].as_f64();
        let slot = Slot {
            x: n("x")?,
            y: n("y")?,
            w: n("w")?,
            h: n("h")?,
        };
        (slot.w >= 1.0 && slot.h >= 1.0).then_some(slot)
    }
}

/// What only the window can do.
#[derive(Debug, Clone, PartialEq)]
pub enum App {
    /// Show this chat over the slot (its chat island; another chat's goes).
    Show(String),
    /// The chat's place changed: there, or none (said once per change, not for the first
    /// "none yet").
    Slot(Option<Slot>),
    /// Chats in panes: their places as the page laid them out, in the panes' order (none for
    /// one it does not show: a stack's strip, the others in "Odak"), or none (fewer than two
    /// again); said once per change.
    Slots(Option<Vec<Option<Slot>>>),
    /// A pane's head asked this of the window, for this chat (one in a pane).
    Pane { op: PaneOp, chat: String },
    /// The layout bar's "Izgara", "Yığın" or "Odak".
    Layout(Layout),
    /// The layout bar's "Böl": what ⌘\\ does.
    Split,
    /// The new agent dialog opened.
    Dialog,
    /// The page asked for the command bar ([`crate::state::Ask::Palette`]): the window runs the
    /// key table's `palette.open` for it, with this `prefix`, as for ⌘K or ⌘⇧P.
    Palette(Option<String>),
    /// "Giriş yap" was pressed for this account: the dialog shows how to sign it in (the hub's
    /// command, to copy into a terminal; the app starts nothing itself). The window may report
    /// it, and sends `ShellIn::Accounts` when the accounts should be read again.
    SignIn(String),
    /// The shell page asked for a shell in this container, as this user when given: the window
    /// opens the drawer on the hub's terminal for it (`docker.shell`).
    DockerShell {
        container: String,
        user: Option<String>,
    },
    /// "Klasör seç…" was pressed in the new agent dialog: the window opens its folder picker
    /// and sends what was picked back ([`ShellPane::folder_picked`], `ShellIn::Folder`).
    PickFolder,
    /// "+ Dosya ya da görsel ekle" was pressed in the new agent dialog: the window opens its
    /// file picker and sends what was picked back ([`ShellPane::files_picked`],
    /// `ShellIn::Files`).
    PickFiles,
    /// Show this item of the shown chat (a file row of the right panel clicked: the card of its
    /// last change). The window asks the chat's pane (`fa_chat_live::PageIn::Reveal`).
    Reveal { chat: String, item: String },
    /// "MCP sunucuları"'s "Klasörde göster": this settings file (`~/` for the home, as
    /// `mcpServers.list` gives it), selected in the computer's file manager (Finder, Explorer,
    /// the desktop's); its content is not opened.
    ShowInFolder(String),
    /// `agent.start` made this chat (it is shown too: an [`App::Show`] follows).
    Started { chat: String, start: Start },
    /// `agent.start` failed.
    StartFailed(String),
    /// The shown chat closed or was deleted and no other chat is open: its island goes (nothing
    /// is shown over the slot). With another open, that one is shown instead ([`App::Show`]).
    Hide(String),
    /// "Yazı boyutu" (the limit registry's `ui.fontSize`, px) as the hub keeps it, read at the
    /// start or when the settings open, or just set from them; said when it changes. The window
    /// draws every page at it over 13 (the registry's default), the shell page with them.
    FontSize(i64),
    /// A call on a chat was answered (`method`: `chat.close`, `chat.forget`, `chat.rename`,
    /// `chat.flag`, `chat.resume`, `chat.send` for "Devam et", `chat.handover` with the chat
    /// handed over; the new one is shown, an [`App::Show`] follows): `error` as the hub said, none
    /// when it was done (`NEEDS_CONFIRM` for a chat at work closed without `stop`). The window
    /// reports it (`chat_call`) and shows an error in its status.
    Called {
        method: &'static str,
        chat: String,
        error: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    Page(Envelope),
    Hub(Call),
    App(App),
}

/// What the hub said.
#[derive(Debug, Clone, PartialEq)]
pub enum HubIn {
    /// The chat list now: `events.subscribe`'s answer's `list`, a `chat.list` event's, a
    /// reset's.
    List(Vec<Value>),
    /// A chat left the open list (`chat.gone`: closed or deleted, by anyone).
    Gone(String),
    /// A project's files changed (`projects.changed {project, items}`: in v2, by hand, by git
    /// or by the hub's own status write): its id.
    ProjectChanged(String),
    /// The user's reach setting or its pairs allowed for good changed (`reach.changed`: from
    /// the settings, a card's "Her zaman izin ver", a chat deleted).
    ReachChanged,
    /// An MCP server's choices changed, or one was added or taken away (`mcpServers.changed
    /// {key}`: from the settings, of this window or another).
    ServersChanged,
    /// A chat's own MCP choices changed (`chat.mcpChanged {chat}`: a choice in its head's panel,
    /// of this window or another): its key.
    McpChanged(String),
    /// The event stream is open, anew or again after a reset: what it may have missed is read
    /// (the owner's open cards, `owner.cards`).
    Subscribed,
    /// An owner card (98k3ly, `owner.card {card, state, op, by, what, openedMs, expiresMs}`, to
    /// the proven window only): opened, armed or ended. The page's owner layer draws it
    /// (`assets/shell/owner.js`).
    OwnerCard(Value),
    /// An agent made a work-item project (`projects.created {project, title, folder,
    /// personal, by: {chat, nickname}}`, to the app only): the user is told, as v2 tells
    /// ([`state::made_by_agent`]).
    ProjectCreated(Value),
    /// A tagged call's answer, or why it failed.
    Reply {
        tag: u32,
        result: Result<Value, String>,
    },
    /// A tagged call the hub refused with a code and args beside its message (`text`): its
    /// error's `detail {code, args}`. As a failed [`HubIn::Reply`], said in the page's language
    /// when the pane knows the code ([`state::refusal`]).
    Refused {
        tag: u32,
        text: String,
        detail: Value,
    },
    /// A tagged call the hub makes only when it is confirmed (its NEEDS_CONFIRM: `chat.close`
    /// of a chat at work, the hub's `text` why). A close asks the page ("Durdur ve kapat");
    /// anything else is a failed [`HubIn::Reply`].
    NeedsConfirm { tag: u32, text: String },
}

/// A tagged call waiting for its answer.
#[derive(Debug, Clone)]
enum Waiting {
    /// `dialog`: the new agent dialog is told the accounts too (`newAccounts`).
    Accounts {
        dialog: bool,
    },
    /// The dialog's images went with it: they go once the agent started and stay if it did not
    /// (the dialog's "Başlat" may be pressed again).
    Start {
        start: Start,
        dialog: bool,
    },
    Close(String),
    /// A made project's notice (its id): where its files are, for its "Sil"'s question.
    MadeDir(String),
    /// A made project's "Sil" (its id).
    MadeDelete(String),
    /// An answer given in Bekleyenler: its chat and its question's item.
    Decide {
        chat: String,
        item: String,
    },
    Forget(String),
    Rename {
        chat: String,
        nickname: String,
    },
    Flag {
        chat: String,
        flag: Flag,
        on: bool,
    },
    Continue(String),
    /// `chat.stop` for this chat.
    Stop(String),
    /// `chat.team {on: false}` for this chat.
    TeamOff(String),
    /// `team.stop` for this chat.
    TeamStop(String),
    /// `chat.mcp` of this chat, the shown one, read at its state `at`.
    McpRead {
        chat: String,
        at: Value,
    },
    /// `chat.mcpSet` of this server for this chat.
    McpSet {
        chat: String,
        key: String,
    },
    /// `chat.mcpRefresh` of this chat.
    McpRefresh(String),
    /// `owner.cards`: the owner's open cards.
    OwnerCards,
    /// `owner.answer` of this card.
    OwnerAnswer(String),
    History,
    /// `project.list` for the projects view.
    Projects,
    /// `accounts.add` for the accounts view's "Hesap ekle".
    AccountAdd,
    /// `accounts.remove` of this account for the accounts view's "Kaldır".
    AccountRemove(String),
    /// `project.snapshot` of this project for the projects view.
    Snapshot(String),
    /// A status written for an item of this project (`item.setStatus`, `item.accept`,
    /// `item.reopen`, `item.drop`).
    ItemStatus(String),
    /// `item.start` for an item of this project ("Ajan başlat").
    ItemStart(String),
    /// `item.edit` for an item of this project (its title, description or criteria).
    ItemEdit(String),
    /// `item.set` for an item of this project (its agent settings).
    ItemSet(String),
    /// `item.continue` for an item of this project ("Sürdür", "Sohbete git").
    ItemContinue(String),
    /// `items.create` of an item in this project ("Yeni madde", "Alt iş ekle").
    ItemAdd(String),
    /// `item.delete` of an item of this project ("Sil").
    ItemDelete(String),
    /// `item.move` of an item of this project ("Şunun altına taşı…", "Yukarı", "Aşağı").
    ItemMove(String),
    /// `project.create` ("Yeni proje"'s "Oluştur").
    ProjectCreate,
    /// `project.commit` of this project ("Proje değişikliklerini işle").
    ProjectCommit(String),
    /// `project.forget` (`files` false) or `project.delete` (true) of this project ("Projeyi
    /// kaldır").
    ProjectRemove {
        project: String,
        files: bool,
    },
    /// `plan.accept` or `plan.discard` of the drafts under an item of this project.
    Plan(String),
    /// `plan.versions` of an item (project, item).
    PlanVersions(String, String),
    /// `plan.saveVersion` of an item (project, item).
    PlanSave(String, String),
    /// "Geri al" on an item's drafts, at its `step`: 0 `plan.discard`, 1 `items.create` of
    /// `back` (the version they go back to), 2 `plan.dropVersion` (when `drop`).
    PlanUndo {
        project: String,
        item: String,
        back: Value,
        drop: bool,
        step: u8,
    },
    /// `reach.get` for the settings.
    Reach,
    /// `limits.list {key: "projects.closeFinishedChats"}` for the settings.
    CloseFinished,
    /// `limits.set` of it from the settings.
    CloseFinishedSet,
    /// `limits.list {key: "ui.fontSize"}`: at the start and when the settings open.
    FontSize,
    /// `limits.set` of it from the settings.
    FontSizeSet,
    /// `reach.set` from the settings.
    ReachSet,
    /// `reach.unlink` of this pair from the settings.
    ReachUnlink([String; 2]),
    /// `accounts.update {id, defaultModel}` from the settings, for this account.
    AccountModel(String),
    /// `mcpClients.list` for the settings' "MCP istemcileri".
    Clients,
    /// `mcpClients.add` from the settings.
    ClientAdd,
    /// `mcpClients.update` of this client from the settings.
    ClientGrants(String),
    /// `mcpClients.remove` of a client (its name) from the settings.
    ClientRemove(String),
    /// `mcpServers.list` for the settings' "MCP sunucuları".
    Servers,
    /// `mcpServers.set` of a server from the settings.
    ServersSet,
    /// `mcpServers.add` of a server (its name) from the settings.
    ServersAdd(String),
    /// `mcpServers.remove` of a server (its name) from the settings.
    ServersRemove(String),
    /// `usage.history` for the history's figures, for this period.
    Usage(u32),
    /// `chats.search` for the history's search box, for this text.
    Search(String),
    /// `then`: then hand it to this account (`chat.handover`).
    /// A chat opened again; then handed to this account, in this way (`chat.handover`).
    Resume(String, Option<(String, Option<String>)>),
    /// `accounts.list` for the hand-over menu of this chat.
    HandoverMenu(String),
    Handover(String),
    /// `chats.history` for the dialog's "Şuradan devam" menu.
    Earlier {
        account: String,
        cwd: String,
    },
    /// `chat.resume` from the new agent dialog; then `prompt` goes to the chat, with `images`.
    ResumeWith {
        chat: String,
        prompt: Option<String>,
        images: Vec<String>,
    },
    /// `places.list`: the new agent dialog's folders, for the next time it opens.
    Places,
    /// `chat.page`s of the shown chat, newest first, for its changed files: the items with
    /// diffs and the subagents so far, the pages read, and the chat's `[lastActivity, subagents]`
    /// when the reading began.
    Changes {
        chat: String,
        items: Vec<Value>,
        pages: u32,
        at: Value,
    },
    /// `chat.page`s of an open chat for the review, newest first: the items with diffs and the
    /// commands run so far, the pages read, and the chat's `lastActivity` when it began.
    Review {
        chat: String,
        items: Vec<Value>,
        pages: u32,
        at: u64,
    },
    /// `project.list` for the review: the projects whose items its chats' agents may work on.
    ReviewProjects,
    /// `project.snapshot` of this project for the review.
    ReviewSnapshot(String),
    /// The review's `item.accept` or `item.reopen` for this chat's item, in this project (the
    /// hub sends a reopening's comment to the item's chat).
    ReviewDecide {
        chat: String,
        project: String,
    },
    /// Bekleyenler's `item.answer` for this item's question, in this project.
    Answer {
        project: String,
        item: String,
    },
}

/// The most projects the review reads for the open chats' work items.
pub const REVIEW_PROJECTS_MAX: usize = 10;

/// The most `chat.page`s (of 200 items) read for a chat's changed files.
pub const CHANGES_PAGES_MAX: u32 = 50;

#[derive(Debug)]
pub struct ShellPane {
    shell: Shell,
    /// The folder a new agent works in when the dialog names none (the app's).
    folder: String,
    page_ready: bool,
    /// The slot last said ([`App::Slot`]); none before the page said one.
    slot: Option<Option<Slot>>,
    /// The panes' places last said ([`App::Slots`]): none before the page said them.
    slots: Option<Option<Vec<Option<Slot>>>>,
    /// An `agent.start` is out.
    starting: bool,
    waiting: Vec<(u32, Waiting)>,
    next_tag: u32,
    /// The user's home folder: the sign-in command says it as `$HOME` ([`state::from_home`]).
    home: Option<String>,
    /// Folders picked for a new agent ("Klasör seç…"), newest first: the dialog lists them.
    picked: Vec<String>,
    /// The window's folder picker is open for a new project ("Yeni proje"'s "Klasör seç…"):
    /// what it gives is that project's folder.
    folder_for_project: bool,
    /// The chat whose changed files were read last, with its `[lastActivity, subagents]` then.
    changes_read: Option<(String, Value)>,
    /// A changes reading is due ([`ShellPane::background`]): `Some(true)` for a chat just
    /// shown, `Some(false)` to read again if the shown chat changed since.
    changes_due: Option<bool>,
    /// The accounts are to be read again once the read out now is answered: something may
    /// have come since it went (the models a chat's agent offered, a turn's use).
    accounts_again: bool,
    /// `places.list` is due ([`ShellPane::background`]): at the start, after each dialog, after
    /// each agent started and when a new chat is listed.
    places_due: bool,
    /// Images pasted or dropped in the new agent dialog ([`fa_chat_pane::attach`]): v2 has each
    /// as a file whose path is its token, and its `newStart {files}` names them.
    attachments: Attachments,
    /// The new agent dialog is open (from its `newAgent` until v2's `newClosed`): files dropped
    /// on the shell page go to it, and to nothing while it is closed.
    dialog_open: bool,
    /// The owner's open cards (98k3ly), each as `owner.card` says it (`state` "open" or
    /// "armed"): a page made again gets them.
    owner: Vec<Value>,
    /// The cards that ended lately (their ids, the last [`OWNER_ENDED`]): an `owner.cards`
    /// answer read before one ended may come after its event, and does not open it again.
    owner_ended: Vec<Value>,
}

fn called(method: &'static str, chat: &str, error: Option<String>) -> Out {
    Out::App(App::Called {
        method,
        chat: chat.to_string(),
        error,
    })
}

/// The key the hub answered with, else what was asked (a key or a name).
fn key_in(v: &Value, asked: &str) -> String {
    v["chat"].as_str().unwrap_or(asked).to_string()
}

fn post(t: &str, b: Value) -> Out {
    Out::Page(Envelope::event(t, Some(b)))
}

impl ShellPane {
    /// `folder`: where a new agent works unless the dialog says; `logo_base`: where the host
    /// serves the tools' logos.
    pub fn new(folder: &str, logo_base: &str) -> Self {
        ShellPane {
            shell: Shell {
                logo_base: logo_base.into(),
                ..Shell::default()
            },
            folder: folder.into(),
            page_ready: false,
            slot: None,
            slots: None,
            starting: false,
            waiting: Vec::new(),
            next_tag: 1,
            home: None,
            picked: Vec::new(),
            folder_for_project: false,
            changes_read: None,
            changes_due: None,
            accounts_again: false,
            attachments: Attachments::default(),
            dialog_open: false,
            places_due: true,
            owner: Vec::new(),
            owner_ended: Vec::new(),
        }
    }

    /// Chats in panes as the window has them (`chats`: in the panes' order, at most
    /// [`MAX_PANES`]; `focused`: the one at work, else the first; `layout`), or one (fewer than
    /// two): the page lays them out, each under its own head, and says where ([`App::Slots`]).
    pub fn panes(
        &mut self,
        mut chats: Vec<String>,
        focused: Option<String>,
        layout: Layout,
    ) -> Vec<Out> {
        chats.truncate(MAX_PANES);
        let panes = (chats.len() >= 2).then(|| Panes {
            focused: focused
                .filter(|f| chats.contains(f))
                .unwrap_or_else(|| chats[0].clone()),
            chats,
            layout,
        });
        if self.shell.panes == panes {
            return vec![];
        }
        self.shell.panes = panes;
        self.state().into_iter().collect()
    }

    /// The paths the window's file picker gave ("+ Dosya ya da görsel ekle"), each with what is
    /// there ([`fa_chat_pane::attach::found`]): the files are kept by their path for the
    /// dialog's first message, and v2 is given them as its files (`newFiles`, each path the
    /// file's token), which it draws as chips; the shell page hears why one was not taken
    /// (`attach.added`'s `refused`, said under the dialog's files). Nothing picked, nothing said;
    /// with no dialog open (files dropped on the shell page then), nothing is kept.
    pub fn files_picked(&mut self, files: &[(String, fa_chat_pane::attach::Found)]) -> Vec<Out> {
        if !self.dialog_open {
            return vec![];
        }
        let Some(added) = self.attachments.add_paths(files) else {
            return vec![];
        };
        let b = added.b.clone().unwrap_or(Value::Null);
        let chips: Vec<Value> = b["files"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|f| json!({ "name": f["name"], "path": f["token"] }))
            .collect();
        let mut out = vec![Out::Page(added)];
        if !chips.is_empty() {
            out.extend(self.to_page(state::area_msg(json!({ "op": "newFiles", "files": chips }))));
        }
        out
    }

    /// The folder the window's picker gave ("Klasör seç…"; none when the user gave up): the
    /// open dialog lists it first and picks it (v2's `newPlace`), so the agent starts there;
    /// the next dialog lists it too.
    pub fn folder_picked(&mut self, path: Option<String>) -> Vec<Out> {
        self.folder_picked_in(path, false)
    }

    /// [`Self::folder_picked`], the host having looked whether the folder is in a git repository
    /// (`git`): one that is offers a new worktree in the dialog.
    pub fn folder_picked_in(&mut self, path: Option<String>, git: bool) -> Vec<Out> {
        self.folder_picked_real(path, git, None)
    }

    /// [`Self::folder_picked_in`], with the folder's real path too, as the host read it (`real`:
    /// links resolved, as git names the repository of the hub's worktrees): the worktrees still
    /// standing of its repository are found by either path.
    pub fn folder_picked_real(
        &mut self,
        path: Option<String>,
        git: bool,
        real: Option<String>,
    ) -> Vec<Out> {
        // Picked for a new project: its folder, not a new agent's.
        if std::mem::take(&mut self.folder_for_project) {
            let Some(path) = path.filter(|p| !p.trim().is_empty()) else {
                return vec![];
            };
            self.shell.projects.folder = Some(path);
            self.shell.projects.create_note = None;
            self.shell.projects.create_exists = None;
            return self.state().into_iter().collect();
        }
        let Some(path) = path.filter(|p| !p.trim().is_empty()) else {
            return vec![];
        };
        self.shell.real_paths.retain(|(p, _)| *p != path);
        if let Some(real) = real.filter(|r| *r != path && !r.is_empty()) {
            self.shell.real_paths.insert(0, (path.clone(), real));
            self.shell.real_paths.truncate(PICKED_MAX);
        }
        self.shell.git_picked.retain(|p| *p != path);
        if git {
            self.shell.git_picked.insert(0, path.clone());
            self.shell.git_picked.truncate(PICKED_MAX);
        }
        self.picked.retain(|p| *p != path);
        self.picked.insert(0, path.clone());
        self.picked.truncate(PICKED_MAX);
        // The home has one card, v2's "Ev klasörü": that one is picked (`assets/shell/dialog.js`).
        let home = self.home.as_deref().map(state::path_key);
        let msg = match home == Some(state::path_key(&path)) {
            true => json!({ "op": "newPlace", "home": true }),
            false => json!({ "op": "newPlace", "place": self.shell.place_card(&path) }),
        };
        self.to_page(state::area_msg(msg)).into_iter().collect()
    }

    /// This computer's host name: the page says "Bu `<name>`" ([`state::machine_name`]).
    pub fn with_host(mut self, host: &str) -> Self {
        self.shell.here = state::machine_name(host);
        self
    }

    /// The user's home folder, so the sign-in command on screen says `$HOME` for it.
    pub fn with_home(mut self, home: Option<String>) -> Self {
        self.home = home.filter(|h| !h.is_empty());
        self
    }

    /// The data the page is drawn from.
    pub fn shell(&self) -> &Shell {
        &self.shell
    }

    /// The hub calls to make first: the chat list as a stream, the accounts.
    pub fn start(&mut self) -> Vec<Out> {
        let accounts = self.call(
            "accounts.list",
            json!({}),
            Waiting::Accounts { dialog: false },
        );
        vec![
            Out::Hub(Call {
                op: "events.subscribe",
                args: json!({ "kinds": ["chat.list", "chat.gone", "projects.changed", "reach.changed",
                    "projects.created", "mcpServers.changed", "chat.mcpChanged", "owner.card"] }),
                tag: None,
            }),
            accounts,
            // "Yazı boyutu": every page is drawn at it from the start.
            self.call(
                "limits.list",
                json!({ "key": FONT_SIZE }),
                Waiting::FontSize,
            ),
        ]
    }

    fn call(&mut self, op: &'static str, args: Value, why: Waiting) -> Out {
        let tag = self.next_tag;
        self.next_tag += 1;
        self.waiting.push((tag, why));
        Out::Hub(Call {
            op,
            args,
            tag: Some(tag),
        })
    }

    /// The page's `sys.ready`: it gets the state. A page made again gets it again.
    pub fn on_page_ready(&mut self) -> Vec<Out> {
        self.page_ready = true;
        let mut out: Vec<Out> = self.state().into_iter().collect();
        if !self.owner.is_empty() {
            out.extend(self.to_owner(json!({ "op": "cards", "cards": self.owner })));
        }
        out
    }

    /// The page is gone (its island closed): nothing is posted until the next ready.
    pub fn on_page_gone(&mut self) {
        self.page_ready = false;
        self.slot = None;
    }

    /// The state message, to a ready page.
    fn state(&self) -> Option<Out> {
        self.page_ready.then(|| {
            let mut data = self.shell.state();
            // Each account's sign-in command (`accounts[].signIn`, the app's own first screen
            // shows it) says the home folder as `$HOME`, as the dialog's does.
            if let (Some(home), Some(accounts)) = (&self.home, data["accounts"].as_array_mut()) {
                for a in accounts {
                    if let Some(c) = a["signIn"]["command"].as_str() {
                        a["signIn"]["command"] = json!(state::from_home(c, home));
                    }
                }
            }
            post("shell.state", json!({ "page": "v2", "data": data }))
        })
    }

    /// A v2 message to the page (`shell.pageMsg {page: "v2", msg}`), to a ready page.
    fn to_page(&self, msg: Value) -> Option<Out> {
        self.page_ready
            .then(|| post("shell.pageMsg", json!({ "page": "v2", "msg": msg })))
    }

    /// To the page's owner layer (`shell.pageMsg {page: "owner", msg}`, `assets/shell/owner.js`),
    /// to a ready page.
    fn to_owner(&self, msg: Value) -> Option<Out> {
        self.page_ready
            .then(|| post("shell.pageMsg", json!({ "page": "owner", "msg": msg })))
    }

    /// An owner card as the page draws it: `owner.cards`'s row (its `armed`) in the event's
    /// shape (`state` "open" or "armed").
    fn owner_row(mut row: Value) -> Value {
        let armed = row["armed"] == true;
        if let Some(o) = row.as_object_mut() {
            o.remove("armed");
            o.insert("state".into(), json!(if armed { "armed" } else { "open" }));
        }
        row
    }

    /// The chat list's row of `chat` (null when it has none).
    fn row(&self, chat: &str) -> Value {
        self.shell
            .chats
            .iter()
            .find(|c| c["key"] == chat)
            .cloned()
            .unwrap_or(Value::Null)
    }

    /// The calls the pane makes on its own after a step (the live loop asks after each one):
    /// the shown chat's changed files, when due.
    pub fn background(&mut self) -> Vec<Out> {
        let mut out: Vec<Out> = match self.changes_due.take() {
            Some(now) => self.read_changes(now).into_iter().collect(),
            None => vec![],
        };
        if std::mem::take(&mut self.places_due) {
            out.push(self.call("places.list", json!({}), Waiting::Places));
        }
        out.extend(self.read_mcp());
        out
    }

    /// Reads the shown chat's MCP servers (`chat.mcp`, the head's chip and its panel): when it
    /// is shown, when its state changed since (a choice that waited goes to its agent once its
    /// turn is over, and the agent starts again), and when the hub said they changed
    /// ([`McpView::due`](state::McpView)); not while a reading is out (its answer is followed by
    /// this look again).
    fn read_mcp(&mut self) -> Option<Out> {
        let chat = self.shell.shown.clone()?;
        if self
            .waiting
            .iter()
            .any(|(_, w)| matches!(w, Waiting::McpRead { .. }))
        {
            return None;
        }
        let row = self.row(&chat);
        if row.is_null() {
            return None;
        }
        let at = row["state"].clone();
        let m = &self.shell.mcp;
        if m.chat.as_deref() == Some(chat.as_str()) && m.at == at && !m.due {
            return None;
        }
        self.shell.mcp.due = false;
        let args = json!({ "chat": chat });
        Some(self.call("chat.mcp", args, Waiting::McpRead { chat, at }))
    }

    /// Reads the shown chat's changed files and subagents ([`state::changes`],
    /// [`state::subagents`]): when it is shown (`now`), again once a turn of it is over and it
    /// changed since, and while it works when a subagent of it started or ended; not while a
    /// reading is out.
    fn read_changes(&mut self, now: bool) -> Option<Out> {
        let chat = self.shell.shown.clone()?;
        if self
            .waiting
            .iter()
            .any(|(_, w)| matches!(w, Waiting::Changes { chat: c, .. } if *c == chat))
        {
            return None;
        }
        let row = self.row(&chat);
        // Its last activity, and how many of its subagents run (they start and end mid-turn).
        let at = json!([row["lastActivity"], row["subagents"]]);
        if !now {
            let busy = matches!(
                row["state"].as_str(),
                Some("starting" | "running" | "permission")
            );
            let read = self.changes_read.as_ref().filter(|(c, _)| *c == chat);
            let same = read.is_some_and(|(_, a)| *a == at);
            let subs_same = read.is_some_and(|(_, a)| a[1] == at[1]);
            if row.is_null() || same || (busy && subs_same) {
                return None;
            }
        }
        let args = json!({ "chat": chat, "limit": 200 });
        let why = Waiting::Changes {
            chat,
            items: Vec::new(),
            pages: 1,
            at,
        };
        Some(self.call("chat.page", args, why))
    }

    /// Shows `chat` (a row clicked, a chat the app reopened): the page draws it as shown, the
    /// window puts its island over the slot.
    pub fn show(&mut self, chat: &str) -> Vec<Out> {
        self.shell.shown = Some(chat.to_string());
        if self.shell.detail["id"] != chat {
            self.shell.detail = Value::Null;
        }
        let mut out: Vec<Out> = self.state().into_iter().collect();
        out.push(Out::App(App::Show(chat.to_string())));
        self.changes_due = Some(true);
        out
    }

    /// Closes `chat` (`stop`: also when at work).
    pub fn close(&mut self, chat: &str, stop: bool) -> Vec<Out> {
        let mut args = json!({ "chat": chat });
        if stop {
            args["stop"] = json!(true);
        }
        vec![self.call("chat.close", args, Waiting::Close(chat.into()))]
    }

    /// Goes on with `chat`'s interrupted turn (a row's "Devam et"): the message v2's host sent.
    pub fn go_on(&mut self, chat: &str) -> Vec<Out> {
        vec![self.call(
            "chat.send",
            json!({ "chat": chat, "text": "Devam et" }),
            Waiting::Continue(chat.into()),
        )]
    }

    /// The key of the chat named `name` (a nickname: the hub keeps them unique), open or
    /// closed; `name` itself when none is known (the hub takes a nickname too).
    pub fn key_of(&self, name: &str) -> String {
        self.shell
            .chats
            .iter()
            .chain(self.shell.history.iter())
            .find(|c| c["key"] == name || c["nickname"] == name)
            .and_then(|c| c["key"].as_str())
            .unwrap_or(name)
            .to_string()
    }

    /// Reads the accounts again (a sign-in done): the page and the new agent dialog get them.
    pub fn read_accounts(&mut self) -> Vec<Out> {
        vec![self.call(
            "accounts.list",
            json!({}),
            Waiting::Accounts { dialog: true },
        )]
    }

    /// `accounts.list` again for the page's state (the rail's use, the accounts view, the
    /// settings); when a read is out already, once it is answered (it may have gone before what
    /// is asked for now was there).
    fn read_accounts_again(&mut self) -> Option<Out> {
        let reading = self
            .waiting
            .iter()
            .any(|(_, w)| matches!(w, Waiting::Accounts { .. }));
        self.accounts_again = reading;
        (!reading).then(|| {
            self.call(
                "accounts.list",
                json!({}),
                Waiting::Accounts { dialog: false },
            )
        })
    }

    /// The read asked for while another was out ([`Self::read_accounts_again`]), once that one
    /// is answered.
    fn accounts_read_due(&mut self) -> Option<Out> {
        if !std::mem::take(&mut self.accounts_again) {
            return None;
        }
        self.read_accounts_again()
    }

    /// Deletes `chat` (open or closed).
    pub fn forget(&mut self, chat: &str) -> Vec<Out> {
        vec![self.call(
            "chat.forget",
            json!({ "chat": chat }),
            Waiting::Forget(chat.into()),
        )]
    }

    /// Gives `chat` another nickname.
    pub fn rename(&mut self, chat: &str, nickname: &str) -> Vec<Out> {
        vec![self.call(
            "chat.rename",
            json!({ "chat": chat, "nickname": nickname }),
            Waiting::Rename {
                chat: chat.into(),
                nickname: nickname.into(),
            },
        )]
    }

    /// Sets or clears a mark on `chat`.
    pub fn flag(&mut self, chat: &str, flag: Flag, on: bool) -> Vec<Out> {
        vec![self.call(
            "chat.flag",
            json!({ "chat": chat, "flag": flag.name(), "on": on }),
            Waiting::Flag {
                chat: chat.into(),
                flag,
                on,
            },
        )]
    }

    /// Opens `chat` again and shows it: an open one at once, a closed one after `chat.resume`.
    pub fn resume(&mut self, chat: &str) -> Vec<Out> {
        if self.shell.chats.iter().any(|c| c["key"] == chat) {
            self.shell.route = Route::Chat;
            return self.show(chat);
        }
        vec![self.call(
            "chat.resume",
            json!({ "chat": chat }),
            Waiting::Resume(chat.into(), None),
        )]
    }

    /// `chat` is on the list or in the history: one the pane does not know is handed nowhere.
    fn knows(&self, chat: &str) -> bool {
        let mut rows = self.shell.chats.iter().chain(self.shell.history.iter());
        rows.any(|c| c["key"] == chat)
    }

    /// The account `chat` works on (its row in the list or the history; "" when unknown).
    fn account_of(&self, chat: &str) -> String {
        self.shell
            .chats
            .iter()
            .chain(self.shell.history.iter())
            .find(|c| c["key"] == chat)
            .and_then(|c| c["account"].as_str())
            .unwrap_or("")
            .to_string()
    }

    /// The hand-over menu for `chat`, to the app's page script (`handover.js`): the other
    /// accounts, each saying whether it can be picked; the chat's name (its agent writes a
    /// summary) and whether it is at work (`busy`: a summary is not written then, the hub
    /// refuses it with `handover_busy`; the transcript still goes).
    fn handover_menu(&self, chat: &str) -> Option<Out> {
        let accounts = self.shell.handover_accounts(&self.account_of(chat));
        let row = self.shell.chats.iter().find(|c| c["key"] == chat);
        let name = row.and_then(|c| c["nickname"].as_str()).unwrap_or("");
        let busy = row.is_some_and(|c| {
            matches!(
                c["state"].as_str(),
                Some("running" | "permission" | "starting")
            ) || c["queued"].as_u64().is_some_and(|n| n > 0)
        });
        self.page_ready.then(|| {
            post(
                "shell.pageMsg",
                json!({ "page": "handover", "msg": {
                    "chat": chat, "accounts": accounts, "name": name, "busy": busy,
                } }),
            )
        })
    }

    /// These chats' rows say their team is `on` (or off) until the hub's next row says it.
    fn team_set(&mut self, keys: &[&str], on: bool) {
        for c in self.shell.chats.iter_mut() {
            if c["key"].as_str().is_some_and(|k| keys.contains(&k)) {
                c["team"] = json!(on);
            }
        }
    }

    /// What came of the chat header's "Ekibi kapat" or "Ekibi durdur" for `chat`, for the page
    /// to say there (`shell.pageMsg {page: "team", msg: {chat, op, …}}`, `assets/shell/team.js`):
    /// `op` "off" with the chat's `team` now and the hub's `note`, or "stop" with how many chats
    /// `stopped`; `error` when the hub refused.
    fn team_said(&self, chat: &str, mut msg: Value) -> Option<Out> {
        msg["chat"] = json!(chat);
        self.page_ready
            .then(|| post("shell.pageMsg", json!({ "page": "team", "msg": msg })))
    }

    /// The card of `path`'s last change in the shown `chat` (the right panel's file row): the
    /// item the panel's reading found; nothing for another chat or a file it did not list.
    fn reveal_file(&self, chat: &str, path: &str) -> Option<Out> {
        if self.shell.shown.as_deref() != Some(chat) || self.shell.detail["id"] != chat {
            return None;
        }
        let item = self.shell.detail["changes"]
            .as_array()?
            .iter()
            .find(|c| c["path"] == path)?["item"]
            .as_str()?;
        Some(Out::App(App::Reveal {
            chat: chat.into(),
            item: item.into(),
        }))
    }

    /// A subagent row of the shown chat's right panel: the chat shows its box (one the panel does
    /// not list, or of another chat, shows nothing).
    fn reveal_sub(&self, chat: &str, item: &str) -> Option<Out> {
        if self.shell.shown.as_deref() != Some(chat) || self.shell.detail["id"] != chat {
            return None;
        }
        self.shell.detail["subagents"]
            .as_array()?
            .iter()
            .any(|s| s["id"] == item)
            .then(|| {
                Out::App(App::Reveal {
                    chat: chat.into(),
                    item: item.into(),
                })
            })
    }

    /// The account picked in the hand-over menu: `chat.handover` (a closed chat is opened again
    /// first), with the way picked there (`way`, none: the hub's default); one the menu did not
    /// let be picked is not asked for.
    fn hand_over(&mut self, chat: &str, account: &str, way: Option<String>) -> Vec<Out> {
        if !self.knows(chat) || !self.shell.can_hand_to(&self.account_of(chat), account) {
            return vec![];
        }
        if !self.shell.chats.iter().any(|c| c["key"] == chat) {
            return vec![self.call(
                "chat.resume",
                json!({ "chat": chat }),
                Waiting::Resume(chat.into(), Some((account.into(), way))),
            )];
        }
        vec![self.call(
            "chat.handover",
            handover_args(chat, account, way.as_deref()),
            Waiting::Handover(chat.into()),
        )]
    }

    /// The new agent dialog started with an earlier chat picked in its "Şuradan devam": that
    /// chat opens again (or is shown, when open) and the dialog closes; the task, if any, is
    /// sent to it.
    fn resume_with(&mut self, chat: &str, prompt: Option<String>, images: Vec<String>) -> Vec<Out> {
        if self.shell.chats.iter().any(|c| c["key"] == chat) {
            return self.resumed(chat, prompt, &images);
        }
        vec![self.call(
            "chat.resume",
            json!({ "chat": chat }),
            Waiting::ResumeWith {
                chat: chat.into(),
                prompt,
                images,
            },
        )]
    }

    fn resumed(&mut self, key: &str, prompt: Option<String>, images: &[String]) -> Vec<Out> {
        self.shell.history.retain(|c| c["key"] != key);
        self.shell.route = Route::Chat;
        let mut out: Vec<Out> = self.to_page(state::new_done(None)).into_iter().collect();
        out.extend(self.show(key));
        if let Some(text) = prompt {
            let mut args = json!({ "chat": key, "text": text });
            let tokens: Vec<&str> = images.iter().map(String::as_str).collect();
            let files = self.attachments.take(&tokens);
            self.attachments.drop_ended();
            if !files.is_empty() {
                args["attachments"] = Value::Array(files);
            }
            out.push(self.call("chat.send", args, Waiting::Continue(key.into())));
        }
        out
    }

    /// The hub's token log for the history's period (`usage.history`), its figures.
    fn read_usage(&mut self) -> Out {
        let days = self.shell.days;
        self.call(
            "usage.history",
            json!({ "days": days }),
            Waiting::Usage(days),
        )
    }

    /// Changes the view; the history is fetched again each time it opens, its figures too.
    pub fn route(&mut self, route: Route) -> Vec<Out> {
        let opened = self.shell.route != route;
        self.shell.route = route;
        // A client's token is shown once: leaving the settings ends that.
        if route != Route::Settings {
            self.shell.settings.connected = None;
        }
        let mut out: Vec<Out> = self.state().into_iter().collect();
        if route == Route::History {
            out.push(self.call("chats.history", json!({}), Waiting::History));
            out.push(self.read_usage());
        }
        // The accounts view opens without what its last "Hesap ekle" or "Kaldır" said; the
        // accounts are read again (their use, a sign-in made meanwhile).
        if route == Route::Accounts {
            let view = &self.shell.accounts_view;
            if !view.adding && view.removing.is_none() {
                self.shell.accounts_view = Default::default();
            }
            out = self.state().into_iter().collect();
            out.extend(self.read_accounts_again());
        }
        // The settings open without what their last change said, and read the setting again,
        // and the accounts: the models an account's agents offered may have come since the list
        // was read (the hub says no accounts.changed for them).
        if route == Route::Settings {
            if self.shell.settings.busy.is_none() {
                self.shell.settings.note = None;
            }
            if self.shell.settings.clients_busy.is_none() {
                self.shell.settings.clients_note = None;
            }
            if self.shell.settings.servers_busy.is_none() {
                self.shell.settings.servers_note = None;
            }
            out = self.state().into_iter().collect();
            out.extend(self.read_reach());
            out.extend(self.read_close_finished());
            out.extend(self.read_font_size());
            out.extend(self.read_accounts_again());
            out.extend(self.read_clients());
            out.extend(self.read_servers());
        }
        // Bekleyenler opens without what its last refused answer said; its list is the chats'
        // rows, and the questions of the work items the open chats' agents work on: their
        // projects are read each time it opens, as the review reads them.
        if route == Route::Pending && opened {
            self.shell.pending.note = None;
            out = self.state().into_iter().collect();
            out.extend(self.read_review_projects(true));
        }
        // The review reads what each open chat changed, the ones that did something since.
        if route == Route::Review {
            out.extend(self.read_reviews());
            // Their work items each time it opens, not with each chat picked in its queue.
            out.extend(self.read_review_projects(opened));
        }
        // The projects are read again each time the view opens (the hub says no change yet).
        if route == Route::Projects {
            let folders = self.project_folders();
            out.push(self.call(
                "project.list",
                json!({ "folders": folders }),
                Waiting::Projects,
            ));
        }
        out
    }

    /// The review's reads (`chat.page`, [`Waiting::Review`]) of the open chats not read since
    /// they last did something, none twice at once; the reads of chats no longer open are
    /// dropped. A chat at work that was read is read again when its turn ends, not with each
    /// part of its answer (its `lastActivity` is new every 150 ms then). Nothing outside the
    /// review.
    fn read_reviews(&mut self) -> Vec<Out> {
        if self.shell.route != Route::Review {
            return vec![];
        }
        let open: Vec<(String, u64, bool)> = self
            .shell
            .chats
            .iter()
            .filter_map(|c| {
                let key = c["key"].as_str()?.to_string();
                let busy = matches!(
                    c["state"].as_str(),
                    Some("starting" | "running" | "permission")
                );
                Some((key, c["lastActivity"].as_u64().unwrap_or(0), busy))
            })
            .collect();
        self.shell
            .review
            .read
            .retain(|(k, _, _)| open.iter().any(|(o, _, _)| o == k));
        let mut out = Vec::new();
        for (chat, at, busy) in open {
            let read = self
                .shell
                .review
                .read
                .iter()
                .any(|(k, a, _)| *k == chat && (*a == at || busy));
            let out_now = self
                .waiting
                .iter()
                .any(|(_, w)| matches!(w, Waiting::Review { chat: c, .. } if *c == chat));
            if read || out_now {
                continue;
            }
            let args = json!({ "chat": chat, "limit": 200 });
            let why = Waiting::Review {
                chat,
                items: Vec::new(),
                pages: 1,
                at,
            };
            out.push(self.call("chat.page", args, why));
        }
        out
    }

    /// The review's `project.list` ([`Waiting::ReviewProjects`]), for the work items the open
    /// chats' agents work on: each time the review or Bekleyenler opens (`again`), else only
    /// when a chat works in a folder not asked about yet. None outside those two, nor two at
    /// once.
    fn read_review_projects(&mut self, again: bool) -> Option<Out> {
        if !self.reads_projects()
            || self
                .waiting
                .iter()
                .any(|(_, w)| matches!(w, Waiting::ReviewProjects))
        {
            return None;
        }
        let mut folders: Vec<String> = Vec::new();
        let theirs = self.shell.chats.iter();
        for f in theirs.flat_map(|c| [&c["projectPath"], &c["folder"]]) {
            if let Some(f) = f.as_str().filter(|f| !f.is_empty())
                && !folders.iter().any(|o| o == f)
            {
                folders.push(f.to_string());
            }
        }
        let asked = &self.shell.review.asked;
        if !again && folders.iter().all(|f| asked.contains(f)) {
            return None;
        }
        self.shell.review.asked = folders;
        let folders = self.project_folders();
        Some(self.call(
            "project.list",
            json!({ "folders": folders }),
            Waiting::ReviewProjects,
        ))
    }

    /// The review and Bekleyenler read the open chats' work items' projects (the review its
    /// chats' items, Bekleyenler their questions).
    fn reads_projects(&self) -> bool {
        matches!(self.shell.route, Route::Review | Route::Pending)
    }

    /// The review's `project.snapshot` of this project, unless one is already out.
    fn read_review_snapshot(&mut self, project: String) -> Option<Out> {
        if self.waiting.iter().any(|(_, w)| {
            matches!(w, Waiting::ReviewSnapshot(p) | Waiting::ReviewDecide { project: p, .. }
                | Waiting::Answer { project: p, .. }
                if *p == project)
        }) {
            return None;
        }
        let folders = self.project_folders();
        Some(self.call(
            "project.snapshot",
            json!({ "project": project, "folders": folders }),
            Waiting::ReviewSnapshot(project),
        ))
    }

    /// The projects of `project.list`'s answer the review reads, by id: first the ones the open
    /// chats work in (a chat's project folder, or its own folder, is the project's or under it;
    /// both as their real paths too), then the others (an item may have a folder of its own),
    /// at most [`REVIEW_PROJECTS_MAX`].
    fn review_projects_of(&self, answer: &Value) -> Vec<String> {
        let real = |f: &str| {
            let p = std::path::PathBuf::from(f);
            let r = std::fs::canonicalize(&p).ok();
            [Some(p), r]
        };
        let mut theirs: Vec<std::path::PathBuf> = Vec::new();
        for f in &self.shell.review.asked {
            theirs.extend(real(f).into_iter().flatten());
        }
        let list = answer.get("projects").unwrap_or(answer).as_array();
        let mut mine = Vec::new();
        let mut others = Vec::new();
        for p in list.into_iter().flatten() {
            let Some(id) = p["id"].as_str() else {
                continue;
            };
            let folder = p["folder"].as_str().unwrap_or("");
            let theirs = !folder.is_empty()
                && real(folder)
                    .into_iter()
                    .flatten()
                    .any(|f| theirs.iter().any(|t| t.starts_with(&f)));
            let to = if theirs { &mut mine } else { &mut others };
            if !to.iter().any(|o| o == id) {
                to.push(id.to_string());
            }
        }
        for o in others {
            if !mine.contains(&o) {
                mine.push(o);
            }
        }
        mine.truncate(REVIEW_PROJECTS_MAX);
        mine
    }

    /// The folders a chat's agent may name its paths from: its own (the home with none) as
    /// said, then its real path (macOS's `/tmp` is `/private/tmp`).
    fn cwds_of(&self, chat: &str) -> (String, String) {
        let cwd = match self.row(chat)["folder"].as_str() {
            Some(f) if !f.is_empty() => f.to_string(),
            _ => self.home.clone().unwrap_or_default(),
        };
        let real = std::fs::canonicalize(&cwd)
            .ok()
            .and_then(|p| p.to_str().map(str::to_string))
            .unwrap_or_default();
        (cwd, real)
    }

    /// `mcpClients.list` for the settings, unless one is already out (its answer is the newest).
    fn read_clients(&mut self) -> Option<Out> {
        if self
            .waiting
            .iter()
            .any(|(_, w)| matches!(w, Waiting::Clients))
        {
            return None;
        }
        Some(self.call("mcpClients.list", json!({}), Waiting::Clients))
    }

    /// The settings' "MCP sunucuları" row of this key, as `mcpServers.list` gave it.
    fn server_row(&self, key: &str) -> Option<&Value> {
        self.shell
            .settings
            .servers
            .as_ref()?
            .get("servers")?
            .as_array()?
            .iter()
            .find(|r| r["key"] == json!(key))
    }

    /// `mcpServers.list` for the settings, with the projects' folders (their `.mcp.json`), unless
    /// one is already out (its answer is the newest).
    fn read_servers(&mut self) -> Option<Out> {
        if self
            .waiting
            .iter()
            .any(|(_, w)| matches!(w, Waiting::Servers))
        {
            return None;
        }
        let folders = self.project_folders();
        self.shell.settings.servers_folders.clone_from(&folders);
        Some(self.call(
            "mcpServers.list",
            json!({ "folders": folders }),
            Waiting::Servers,
        ))
    }

    /// `limits.list` of "Biten maddenin sohbeti kapansın" for the settings, unless one is
    /// already out.
    fn read_close_finished(&mut self) -> Option<Out> {
        if self
            .waiting
            .iter()
            .any(|(_, w)| matches!(w, Waiting::CloseFinished))
        {
            return None;
        }
        let args = json!({ "key": CLOSE_FINISHED });
        Some(self.call("limits.list", args, Waiting::CloseFinished))
    }

    /// `limits.list` of "Yazı boyutu" (another window or the CLI may have set it), unless one is
    /// already out.
    fn read_font_size(&mut self) -> Option<Out> {
        if self
            .waiting
            .iter()
            .any(|(_, w)| matches!(w, Waiting::FontSize | Waiting::FontSizeSet))
        {
            return None;
        }
        let args = json!({ "key": FONT_SIZE });
        Some(self.call("limits.list", args, Waiting::FontSize))
    }

    /// `reach.get` for the settings, unless one is already out (its answer is the newest).
    fn read_reach(&mut self) -> Option<Out> {
        if self
            .waiting
            .iter()
            .any(|(_, w)| matches!(w, Waiting::Reach))
        {
            return None;
        }
        Some(self.call("reach.get", json!({}), Waiting::Reach))
    }

    /// Where the hub looks for projects besides the ones this computer has worked on (its
    /// `~/.faustian/projects`): the app's folder, and the open chats' projects and folders.
    fn project_folders(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let chats = self.shell.chats.iter();
        let theirs = chats.flat_map(|c| [&c["projectPath"], &c["folder"]]);
        for f in std::iter::once(self.folder.as_str()).chain(theirs.filter_map(Value::as_str)) {
            if !f.is_empty() && !out.iter().any(|o| o == f) && out.len() < 50 {
                out.push(f.to_string());
            }
        }
        out
    }

    /// Whether the planner of `item` (the last of its chats with that role) is in a turn: its
    /// drafts are kept as a version once it is not (v2's).
    fn planner_busy(&self, snap: &Value, item: &str) -> bool {
        let Some(it) = snap["items"]
            .as_array()
            .and_then(|l| l.iter().find(|i| i["id"] == item))
        else {
            return false;
        };
        let chat = it["runtime"]["chats"]
            .as_array()
            .into_iter()
            .flatten()
            .rev()
            .find(|c| c["role"] == "planner")
            .and_then(|c| c["chat"].as_str());
        chat.is_some_and(|key| {
            self.shell.chats.iter().any(|c| {
                c["key"] == key
                    && matches!(
                        c["state"].as_str(),
                        Some("starting" | "running" | "permission")
                    )
            })
        })
    }

    /// The drafts of each item of the shown project whose versions were read, kept as a new
    /// version where they are not the last one kept and its planner is not in a turn (v2's
    /// `planOut`).
    fn plans_due(&mut self) -> Vec<Out> {
        let pj = &self.shell.projects;
        let (Some(pick), Some(snap)) = (pj.pick.clone(), pj.snapshot.clone()) else {
            return vec![];
        };
        let due: Vec<(String, Value)> = pj
            .plans
            .iter()
            .filter(|((p, _), _)| *p == pick)
            .filter(|(key, _)| !pj.plans_busy.contains(*key))
            .filter_map(|((_, item), versions)| {
                let cur = crate::plans::draft_tree(&snap, item);
                let new = cur.as_array().is_some_and(|l| !l.is_empty())
                    && !versions.last().is_some_and(|l| crate::plans::is(l, &cur));
                new.then(|| (item.clone(), cur))
            })
            .collect();
        let folders = self.project_folders();
        let mut out = Vec::new();
        for (item, cur) in due {
            if self.planner_busy(&snap, &item) {
                continue;
            }
            self.shell
                .projects
                .plans_busy
                .insert((pick.clone(), item.clone()));
            let args = json!({"project": pick, "item": item, "items": cur, "folders": folders});
            out.push(self.call(
                "plan.saveVersion",
                args,
                Waiting::PlanSave(pick.clone(), item),
            ));
        }
        out
    }

    /// The work items of this project, for the projects view.
    fn read_snapshot(&mut self, project: String) -> Out {
        let folders = self.project_folders();
        self.call(
            "project.snapshot",
            json!({ "project": project, "folders": folders }),
            Waiting::Snapshot(project),
        )
    }

    /// The shown chat is no more: the open chat that did something last takes its place (as
    /// v2's shell shows the newest one left, and the one its list puts first), else its island
    /// goes and nothing is shown. Nothing when another one is shown.
    fn hide(&mut self, chat: &str) -> Vec<Out> {
        if self.shell.shown.as_deref() != Some(chat) {
            return vec![];
        }
        // The list may still have the chat that left (its new list comes after the answer).
        let next = self
            .shell
            .chats
            .iter()
            .filter(|c| c["key"].as_str().is_some_and(|k| k != chat))
            .max_by_key(|c| c["lastActivity"].as_u64().unwrap_or(0))
            .and_then(|c| c["key"].as_str())
            .map(str::to_string);
        if let Some(next) = next {
            return self.show(&next);
        }
        self.shell.shown = None;
        self.shell.detail = Value::Null;
        let mut out: Vec<Out> = self.state().into_iter().collect();
        out.push(Out::App(App::Hide(chat.into())));
        out
    }

    /// `agent.start` for the app (its own buttons): nothing when one is already starting.
    pub fn start_agent(&mut self, s: Start) -> Vec<Out> {
        self.start_from(s, false, Vec::new(), false)
    }

    fn start_from(&mut self, s: Start, dialog: bool, images: Vec<String>, team: bool) -> Vec<Out> {
        self.start_on(s, dialog, None, None, None, false, images, team)
    }

    /// [`Self::start_from`] on a model, reasoning level or mode picked in the dialog, or in a new
    /// worktree of the folder's repository; `images`, the dialog's, go with the first message.
    /// `team`: the dialog's "Ekip" was on (`agent.start {team: true}`; off by default).
    #[allow(clippy::too_many_arguments)]
    fn start_on(
        &mut self,
        s: Start,
        dialog: bool,
        model: Option<String>,
        level: Option<String>,
        mode: Option<String>,
        worktree: bool,
        images: Vec<String>,
        team: bool,
    ) -> Vec<Out> {
        if self.starting {
            return match dialog {
                true => self
                    .to_page(state::new_done(Some(state::say(
                        BUSY,
                        "Another agent is starting; try again in a moment.",
                    ))))
                    .into_iter()
                    .collect(),
                false => vec![],
            };
        }
        self.starting = true;
        let mut args = json!({
            "account": s.account,
            "folder": s.folder.clone().unwrap_or_else(|| self.folder.clone()),
        });
        if let Some(p) = &s.prompt {
            args["prompt"] = json!(p);
        }
        if let Some(n) = &s.nickname {
            args["nickname"] = json!(n);
        }
        if let Some(m) = model {
            args["model"] = json!(m);
        }
        if let Some(l) = level {
            args["effort"] = json!(l);
        }
        if let Some(m) = mode {
            args["mode"] = json!(m);
        }
        if worktree {
            args["worktree"] = json!(true);
        }
        if team {
            args["team"] = json!(true);
        }
        let tokens: Vec<&str> = images.iter().map(String::as_str).collect();
        let files = self.attachments.get(&tokens);
        if !files.is_empty() {
            args["attachments"] = Value::Array(files);
        }
        vec![self.call("agent.start", args, Waiting::Start { start: s, dialog })]
    }

    /// A page → host envelope the island bridge let through (`Inbound::App`).
    pub fn on_page(&mut self, env: &Envelope) -> Vec<Out> {
        // An image pasted or dropped in the new agent dialog, handed over: once whole, v2 is
        // given it as one of the dialog's files (its path the token), which v2 draws as a chip.
        if env.t == "attach.cancel" {
            let token = env.b.as_ref().and_then(|b| b["token"].as_str());
            self.attachments.cancel(token.unwrap_or(""));
            return vec![];
        }
        if let Some(reply) = self.attachments.answer(env) {
            let token = env.b.as_ref().and_then(|b| b["token"].as_str());
            let file = match (env.t.as_str(), reply.ok, token) {
                ("attach.end", Some(true), Some(token)) => self
                    .attachments
                    .name(token)
                    .map(|n| json!({ "op": "newFiles", "files": [{ "name": n, "path": token }] })),
                _ => None,
            };
            let mut out = vec![Out::Page(reply)];
            out.extend(file.and_then(|f| self.to_page(state::area_msg(f))));
            return out;
        }
        let b = env.b.clone().unwrap_or(Value::Null);
        let images = match (env.t.as_str(), b["page"].as_str()) {
            ("shell.pageMsg", Some("v2")) => state::dialog_images(&b["msg"]),
            _ => Vec::new(),
        };
        let team = env.t == "shell.pageMsg" && b["page"] == "v2" && state::dialog_team(&b["msg"]);
        let ask = match (env.t.as_str(), b["page"].as_str()) {
            ("shell.openChat", _) => match b["chat"].as_str() {
                Some(chat) if !chat.is_empty() => Ask::Show(chat.to_string()),
                _ => Ask::Nothing,
            },
            ("shell.newChat", _) => Ask::NewAgent,
            ("shell.pageMsg", Some("layout")) => {
                let mut out = Vec::new();
                let slot = Slot::of(&b["msg"]["slot"]);
                // Said when the chat gets a place or loses it, not for the first "none yet".
                if self.slot != Some(slot) {
                    if slot.is_some() || matches!(self.slot, Some(Some(_))) {
                        out.push(Out::App(App::Slot(slot)));
                    }
                    self.slot = Some(slot);
                }
                // Chats in panes: each one's place (none for one not shown), or none; the
                // same, said once.
                let all = b["msg"]["slots"]
                    .as_array()
                    .filter(|s| (2..=MAX_PANES).contains(&s.len()))
                    .map(|s| s.iter().map(Slot::of).collect::<Vec<_>>())
                    .filter(|s| s.iter().any(Option::is_some));
                if self.slots.as_ref() != Some(&all) {
                    if all.is_some() || matches!(self.slots, Some(Some(_))) {
                        out.push(Out::App(App::Slots(all.clone())));
                    }
                    self.slots = Some(all);
                }
                return out;
            }
            ("shell.pageMsg", Some("v2")) => state::ask(&b["msg"]),
            _ => Ask::Nothing,
        };
        match ask {
            // A row clicked, or "Sohbete dön": the chats' view, from any other.
            Ask::Show(chat) => {
                self.shell.route = Route::Chat;
                self.show(&chat)
            }
            Ask::NewAgent => {
                // A dialog opened anew has no files: the last one's images go.
                self.attachments = Attachments::default();
                self.dialog_open = true;
                let data =
                    self.shell
                        .new_agent_with(&self.folder, &self.picked, self.home.as_deref());
                let mut out: Vec<Out> = self
                    .to_page(state::area_msg(json!({ "op": "newAgent", "data": data })))
                    .into_iter()
                    .collect();
                out.push(Out::App(App::Dialog));
                // A sign-in may have changed since the list was read.
                out.extend(self.read_accounts());
                // The folders again, for the next dialog (this one may start a chat in one).
                self.places_due = true;
                out
            }
            // How to sign in, in the dialog (its foot's line, selectable); the window is told.
            Ask::SignIn(account) => {
                let how = self
                    .shell
                    .accounts
                    .iter()
                    .find(|a| a.id == account)
                    .and_then(|a| a.sign_in.clone())
                    .map(|mut how| {
                        if let (Some(home), Some(c)) = (&self.home, how["command"].as_str()) {
                            how["command"] = json!(state::from_home(c, home));
                        }
                        how
                    });
                let mut out: Vec<Out> = self
                    .to_page(state::new_done(Some(&state::sign_in_text(how.as_ref()))))
                    .into_iter()
                    .collect();
                out.push(Out::App(App::SignIn(account)));
                out
            }
            Ask::DockerShell { container, user } => {
                vec![Out::App(App::DockerShell { container, user })]
            }
            // "Yeniden denetle": the hub looks again at what this computer has; the dialog gets
            // its accounts with the next step (or none).
            Ask::SetupCheck => self.read_accounts(),
            Ask::Folder => vec![Out::App(App::PickFolder)],
            Ask::Files => vec![Out::App(App::PickFiles)],
            Ask::DialogClosed => {
                self.dialog_open = false;
                vec![]
            }
            Ask::Start(s) => self.start_from(s, true, images, team),
            Ask::StartWith {
                start,
                model,
                level,
                mode,
                worktree,
            } => self.start_on(start, true, model, level, mode, worktree, images, team),
            Ask::Close { chat, stop } => self.close(&chat, stop),
            Ask::Forget(chat) => self.forget(&self.key_of(&chat)),
            Ask::Rename { chat, nickname } => self.rename(&self.key_of(&chat), &nickname),
            Ask::Continue(chat) => self.go_on(&chat),
            Ask::Stop(chat) => vec![self.call(
                "chat.stop",
                json!({ "chat": chat }),
                Waiting::Stop(chat.clone()),
            )],
            // Bekleyenler's answer: its row says it is on its way and waits (pressed again, it is
            // not sent twice) until the hub's chats list no longer has the question open.
            Ask::Decide { chat, item, option } => {
                let view = &mut self.shell.pending;
                if view.writing.contains(&item) {
                    return vec![];
                }
                view.writing.push(item.clone());
                if view
                    .note
                    .as_ref()
                    .is_some_and(|n| n["item"] == item.as_str())
                {
                    view.note = None;
                }
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call(
                    "permission.answer",
                    json!({ "chat": chat, "item": item, "option": option }),
                    Waiting::Decide { chat, item },
                ));
                out
            }
            // An item's question answered: its row says the answer is on its way and waits
            // (pressed again, it is not sent twice), until `item.answer` answered.
            Ask::Answer {
                project,
                item,
                text,
            } => {
                let key = state::pending_key(&project, &item);
                let view = &mut self.shell.pending;
                if view.writing.contains(&key) {
                    return vec![];
                }
                view.writing.push(key.clone());
                if view
                    .note
                    .as_ref()
                    .is_some_and(|n| n["item"] == key.as_str())
                {
                    view.note = None;
                }
                let mut out: Vec<Out> = self.state().into_iter().collect();
                let args = json!({ "project": project, "item": item, "answer": text,
                    "folders": self.project_folders() });
                out.push(self.call("item.answer", args, Waiting::Answer { project, item }));
                out
            }
            Ask::Flag { chat, flag, on } => self.flag(&chat, flag, on),
            Ask::TeamOff(chat) => vec![self.call(
                "chat.team",
                json!({ "chat": chat, "on": false }),
                Waiting::TeamOff(chat),
            )],
            Ask::TeamStop(chat) => vec![self.call(
                "team.stop",
                json!({ "chat": chat }),
                Waiting::TeamStop(chat),
            )],
            // The head's MCP panel: one change at a time; the panel waits for it.
            Ask::McpSet { chat, key, on } => {
                if self.shell.mcp.busy.is_some() {
                    return vec![];
                }
                self.shell.mcp.busy = Some(json!({ "key": key, "on": on }));
                self.shell.mcp.note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                let args = json!({ "chat": chat, "key": key, "on": on });
                out.push(self.call("chat.mcpSet", args, Waiting::McpSet { chat, key }));
                out
            }
            // The owner layer's "Onayla" or "Reddet" (or Esc): the hub says whether it took it;
            // the card's own event closes it.
            Ask::OwnerAnswer { card, allow } => vec![self.call(
                "owner.answer",
                json!({ "card": card, "allow": allow }),
                Waiting::OwnerAnswer(card),
            )],
            Ask::McpRefresh(chat) => {
                if self.shell.mcp.busy.is_some() {
                    return vec![];
                }
                self.shell.mcp.busy = Some(json!({ "refresh": true }));
                self.shell.mcp.note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                let args = json!({ "chat": chat });
                out.push(self.call("chat.mcpRefresh", args, Waiting::McpRefresh(chat)));
                out
            }
            Ask::Route(r) => self.route(r),
            Ask::ReviewPick(chat) => {
                // Only an open chat is reviewed (v2: a chat the shell holds); the pick stays.
                let open = |c: &String| self.shell.chats.iter().any(|r| r["key"] == c.as_str());
                if let Some(chat) = chat.filter(open) {
                    self.shell.review.pick = Some(chat);
                }
                self.route(Route::Review)
            }
            // The notes go as one message; the page forgets them once sent.
            Ask::ReviewSend { chat, text } => vec![self.call(
                "chat.send",
                json!({ "chat": chat, "text": text }),
                Waiting::Continue(chat.clone()),
            )],
            // One at a time, of an item waiting for review, at the revision read; the review
            // waits for it.
            Ask::ReviewDecide { chat, accept, text } => {
                let review = &self.shell.review;
                if review.deciding.is_some() {
                    return vec![];
                }
                let Some((project, _, item)) = review.item_of(&chat) else {
                    return vec![];
                };
                let (Some(id), Some("toReview" | "done")) =
                    (item["id"].as_str(), item["status"].as_str())
                else {
                    return vec![];
                };
                let project = project.to_string();
                let mut args = json!({
                    "project": project,
                    "item": id,
                    "folders": self.project_folders(),
                });
                if let Some(rev) = item["rev"].as_i64() {
                    args["expectRev"] = json!(rev);
                }
                let op = if accept {
                    "item.accept"
                } else {
                    args["comment"] = json!(text);
                    "item.reopen"
                };
                self.shell.review.deciding = Some(chat.clone());
                self.shell.review.note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                let why = Waiting::ReviewDecide { chat, project };
                out.push(self.call(op, args, why));
                out
            }
            // One at a time; the view says it is being added, then which, or why not.
            Ask::AccountAdd(label) => {
                let view = &self.shell.accounts_view;
                if view.adding || view.removing.is_some() {
                    return vec![];
                }
                self.shell.accounts_view = state::AccountsView {
                    adding: true,
                    ..Default::default()
                };
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call(
                    "accounts.add",
                    json!({ "label": label }),
                    Waiting::AccountAdd,
                ));
                out
            }
            // The same, for "Kaldır" (the page asked the user first): which one is going, then
            // which went and where its folder is, or why not.
            Ask::AccountRemove(id) => {
                let view = &self.shell.accounts_view;
                if view.adding || view.removing.is_some() {
                    return vec![];
                }
                self.shell.accounts_view = state::AccountsView {
                    removing: Some(id.clone()),
                    ..Default::default()
                };
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call(
                    "accounts.remove",
                    json!({ "id": id }),
                    Waiting::AccountRemove(id),
                ));
                out
            }
            // The settings: one change at a time; the page waits for it (`busy`).
            Ask::ReachSet(reach) => {
                if self.shell.settings.busy.is_some() {
                    return vec![];
                }
                self.shell.settings.busy = Some(json!({ "reach": reach }));
                self.shell.settings.note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call("reach.set", json!({ "reach": reach }), Waiting::ReachSet));
                out
            }
            Ask::ReachUnlink(a, b) => {
                if self.shell.settings.busy.is_some() {
                    return vec![];
                }
                self.shell.settings.busy = Some(json!({ "unlink": [a, b] }));
                self.shell.settings.note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call(
                    "reach.unlink",
                    json!({ "chats": [a, b] }),
                    Waiting::ReachUnlink([a, b]),
                ));
                out
            }
            Ask::ReachMayStart(on) => {
                if self.shell.settings.busy.is_some() {
                    return vec![];
                }
                self.shell.settings.busy = Some(json!({ "mayStart": on }));
                self.shell.settings.note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call("reach.set", json!({ "mayStart": on }), Waiting::ReachSet));
                out
            }
            Ask::ReachMayCreate(on) => {
                if self.shell.settings.busy.is_some() {
                    return vec![];
                }
                self.shell.settings.busy = Some(json!({ "mayCreateProjects": on }));
                self.shell.settings.note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call(
                    "reach.set",
                    json!({ "mayCreateProjects": on }),
                    Waiting::ReachSet,
                ));
                out
            }
            Ask::CloseFinished(on) => {
                if self.shell.settings.busy.is_some() {
                    return vec![];
                }
                self.shell.settings.busy = Some(json!({ "closeFinishedChats": on }));
                self.shell.settings.note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                let choice = if on { "on" } else { "off" };
                out.push(self.call(
                    "limits.set",
                    json!({ "key": CLOSE_FINISHED, "choice": choice }),
                    Waiting::CloseFinishedSet,
                ));
                out
            }
            // "Yazı boyutu": one change at a time, as the other settings; the pages follow it
            // once the hub kept it.
            Ask::FontSize(px) => {
                let settings = &mut self.shell.settings;
                if settings.busy.is_some() || settings.font_size == Some(px) {
                    return vec![];
                }
                settings.busy = Some(json!({ "fontSize": px }));
                settings.note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call(
                    "limits.set",
                    json!({ "key": FONT_SIZE, "value": px }),
                    Waiting::FontSizeSet,
                ));
                out
            }
            Ask::AccountModel(id, model) => {
                if self.shell.settings.busy.is_some() {
                    return vec![];
                }
                self.shell.settings.busy = Some(json!({ "model": id, "to": model }));
                self.shell.settings.note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call(
                    "accounts.update",
                    json!({ "id": id, "defaultModel": model }),
                    Waiting::AccountModel(id),
                ));
                out
            }
            // "MCP istemcileri": one change at a time; the section waits for it.
            Ask::ClientAdd(name, grants) => {
                if self.shell.settings.clients_busy.is_some() {
                    return vec![];
                }
                let s = &mut self.shell.settings;
                s.clients_busy = Some(json!({ "add": name }));
                s.clients_note = None;
                s.connected = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call(
                    "mcpClients.add",
                    json!({ "name": name, "grants": grants }),
                    Waiting::ClientAdd,
                ));
                out
            }
            Ask::ClientGrants(id, grants) => {
                if self.shell.settings.clients_busy.is_some() {
                    return vec![];
                }
                self.shell.settings.clients_busy = Some(json!({ "grants": id, "to": grants }));
                self.shell.settings.clients_note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call(
                    "mcpClients.update",
                    json!({ "client": id, "grants": grants }),
                    Waiting::ClientGrants(id),
                ));
                out
            }
            Ask::ClientRemove(id) => {
                if self.shell.settings.clients_busy.is_some() {
                    return vec![];
                }
                let name = self
                    .shell
                    .settings
                    .clients
                    .as_ref()
                    .and_then(|c| c["clients"].as_array())
                    .and_then(|l| l.iter().find(|c| c["id"] == json!(id)))
                    .and_then(|c| c["name"].as_str())
                    .unwrap_or(&id)
                    .to_string();
                self.shell.settings.clients_busy = Some(json!({ "remove": id }));
                self.shell.settings.clients_note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call(
                    "mcpClients.remove",
                    json!({ "client": id }),
                    Waiting::ClientRemove(name),
                ));
                out
            }
            Ask::ClientShown => {
                self.shell.settings.connected = None;
                self.state().into_iter().collect()
            }
            // "MCP sunucuları": one change at a time; the section waits for it. What a server is
            // added with goes to the hub only: never into the view.
            Ask::ServersSet(args) => {
                let key = args["key"].as_str().unwrap_or_default().to_string();
                if self.shell.settings.servers_busy.is_some() {
                    return vec![];
                }
                self.shell.settings.servers_busy = Some(json!({ "key": key }));
                self.shell.settings.servers_note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call("mcpServers.set", args, Waiting::ServersSet));
                out
            }
            Ask::ServersAdd(state::Typed(server)) => {
                if self.shell.settings.servers_busy.is_some() {
                    return vec![];
                }
                let name = server["name"].as_str().unwrap_or_default().to_string();
                self.shell.settings.servers_busy = Some(json!({ "add": name }));
                self.shell.settings.servers_note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call("mcpServers.add", server, Waiting::ServersAdd(name)));
                out
            }
            Ask::ServersRemove(key) => {
                if self.shell.settings.servers_busy.is_some() {
                    return vec![];
                }
                let name = self
                    .server_row(&key)
                    .and_then(|r| r["name"].as_str().map(str::to_string))
                    .unwrap_or_else(|| key.clone());
                self.shell.settings.servers_busy = Some(json!({ "remove": key }));
                self.shell.settings.servers_note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call(
                    "mcpServers.remove",
                    json!({ "key": key }),
                    Waiting::ServersRemove(name),
                ));
                out
            }
            // Only a server listed, and its file as the hub said it.
            Ask::ServersShow(key) => self
                .server_row(&key)
                .and_then(|r| {
                    r["file"]
                        .as_str()
                        .filter(|f| !f.is_empty())
                        .map(str::to_string)
                })
                .map(|f| Out::App(App::ShowInFolder(f)))
                .into_iter()
                .collect(),
            Ask::HistoryPick(chat) => {
                self.shell.pick = Some(chat);
                self.state().into_iter().collect()
            }
            // Only for a chat in a pane. "Odakta aç" shows it (as its row would), then the
            // window has it alone.
            Ask::Pane { op, chat } => {
                let key = self.key_of(&chat);
                if !self
                    .shell
                    .panes
                    .as_ref()
                    .is_some_and(|p| p.chats.contains(&key))
                {
                    return vec![];
                }
                // Closing the shown one is the window's too: its pane goes and the next one is
                // shown (as ⌘W).
                let mut out = match op {
                    PaneOp::Expand => self.show(&key),
                    PaneOp::Close | PaneOp::Focus => vec![],
                };
                out.push(Out::App(App::Pane { op, chat: key }));
                out
            }
            // The layout bar: only with chats in panes ("Böl" also with one).
            Ask::PaneLayout(layout) => match &self.shell.panes {
                Some(p) if p.layout != layout => vec![Out::App(App::Layout(layout))],
                _ => vec![],
            },
            Ask::PaneSplit => vec![Out::App(App::Split)],
            Ask::Palette(prefix) => vec![Out::App(App::Palette(prefix))],
            Ask::ProjectCommit => {
                let pj = &self.shell.projects;
                let Some(project) = pj.pick.clone().filter(|_| !pj.committing) else {
                    return vec![];
                };
                let args = json!({"project": project, "folders": self.project_folders()});
                self.shell.projects.committing = true;
                self.shell.projects.commit_note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call("project.commit", args, Waiting::ProjectCommit(project)));
                out
            }
            // "Projeyi kaldır": one at a time, of a project on the list; off the list only, or its
            // files deleted too. The answer says it under the bar.
            Ask::ProjectRemove { project, files } => {
                let pj = &self.shell.projects;
                let known = pj
                    .list
                    .iter()
                    .flatten()
                    .any(|p| p["id"] == project.as_str());
                if pj.removing.is_some() || !known {
                    return vec![];
                }
                self.shell.projects.removing = Some(project.clone());
                self.shell.projects.remove_note = None;
                let args = json!({"project": project, "folders": self.project_folders()});
                let op = if files {
                    "project.delete"
                } else {
                    "project.forget"
                };
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call(op, args, Waiting::ProjectRemove { project, files }));
                out
            }
            Ask::ProjectFolder => {
                self.folder_for_project = true;
                vec![Out::App(App::PickFolder)]
            }
            Ask::ProjectCreate {
                folder,
                title,
                goal,
                base_branch,
                personal,
            } => {
                if self.shell.projects.creating {
                    return vec![];
                }
                let mut args = json!({
                    "folder": folder,
                    "title": title,
                    "goal": goal,
                    "personal": personal,
                });
                if let Some(b) = base_branch {
                    args["baseBranch"] = json!(b);
                }
                self.shell.projects.creating = true;
                self.shell.projects.create_note = None;
                self.shell.projects.create_exists = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call("project.create", args, Waiting::ProjectCreate));
                out
            }
            // The notice's "Aç": the projects view on that project (kept as the pick when
            // the list read as it opens has it); the notice goes.
            Ask::MadeOpen(project) => {
                if !self
                    .shell
                    .made
                    .iter()
                    .any(|m| m["project"] == project.as_str())
                {
                    return vec![];
                }
                self.shell.made.retain(|m| m["project"] != project.as_str());
                let pj = &mut self.shell.projects;
                pj.pick = Some(project);
                pj.snapshot = None;
                pj.note = None;
                pj.created = None;
                self.route(Route::Projects)
            }
            // The notice closed: nothing else.
            Ask::MadeClose(project) => {
                let before = self.shell.made.len();
                self.shell.made.retain(|m| m["project"] != project.as_str());
                if self.shell.made.len() == before {
                    return vec![];
                }
                self.state().into_iter().collect()
            }
            // The notice's "Sil", asked in the page first: the hub deletes the project's own
            // files (never its folder); one at a time each.
            Ask::MadeDelete(project) => {
                let Some(m) = self
                    .shell
                    .made
                    .iter_mut()
                    .find(|m| m["project"] == project.as_str())
                else {
                    return vec![];
                };
                if m["deleting"] == true {
                    return vec![];
                }
                if let Some(o) = m.as_object_mut() {
                    o.insert("deleting".into(), json!(true));
                    o.remove("error");
                }
                let folders = self.project_folders();
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call(
                    "project.delete",
                    json!({ "project": project, "folders": folders }),
                    Waiting::MadeDelete(project),
                ));
                out
            }
            Ask::ProjectPick(project) => {
                let known = self.shell.projects.list.iter().flatten();
                if !known.clone().any(|p| p["id"] == project.as_str()) {
                    return vec![];
                }
                self.shell.projects.pick = Some(project.clone());
                self.shell.projects.snapshot = None;
                self.shell.projects.note = None;
                self.shell.projects.created = None;
                self.shell.projects.remove_note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.read_snapshot(project));
                out
            }
            Ask::ItemStatus {
                item,
                to,
                comment,
                rev,
            } => {
                let pj = &self.shell.projects;
                let (Some(project), None) = (pj.pick.clone(), pj.writing.as_ref()) else {
                    return vec![];
                };
                let known = pj.snapshot.as_ref().and_then(|s| s["items"].as_array());
                if !known.is_some_and(|l| {
                    l.iter()
                        .any(|i| i["id"] == item.as_str() && i["error"].is_null())
                }) {
                    return vec![];
                }
                let mut args = json!({
                    "project": project,
                    "item": item,
                    "folders": self.project_folders(),
                });
                let op = match to.as_str() {
                    "accepted" => "item.accept",
                    "reopened" => "item.reopen",
                    "dropped" => "item.drop",
                    _ => {
                        args["status"] = json!(to);
                        "item.setStatus"
                    }
                };
                if !comment.is_empty() {
                    args["comment"] = json!(comment);
                }
                if let Some(rev) = rev {
                    args["expectRev"] = json!(rev);
                }
                self.shell.projects.writing = Some(item);
                self.shell.projects.note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call(op, args, Waiting::ItemStatus(project)));
                out
            }
            Ask::ItemStart { item, account, rev } => {
                let pj = &self.shell.projects;
                let (Some(project), None) = (pj.pick.clone(), pj.writing.as_ref()) else {
                    return vec![];
                };
                let known = pj.snapshot.as_ref().and_then(|s| s["items"].as_array());
                if !known.is_some_and(|l| {
                    l.iter()
                        .any(|i| i["id"] == item.as_str() && i["error"].is_null())
                }) {
                    return vec![];
                }
                let mut args = json!({
                    "project": project,
                    "item": item,
                    "folders": self.project_folders(),
                });
                if let Some(account) = account {
                    args["account"] = json!(account);
                }
                if let Some(rev) = rev {
                    args["expectRev"] = json!(rev);
                }
                self.shell.projects.writing = Some(item);
                self.shell.projects.note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call("item.start", args, Waiting::ItemStart(project)));
                out
            }
            Ask::HelperStart {
                item,
                review,
                account,
                may_accept,
            } => {
                let pj = &self.shell.projects;
                let (Some(project), None) = (pj.pick.clone(), pj.writing.as_ref()) else {
                    return vec![];
                };
                let known = pj.snapshot.as_ref().and_then(|s| s["items"].as_array());
                if !known.is_some_and(|l| {
                    l.iter()
                        .any(|i| i["id"] == item.as_str() && i["error"].is_null())
                }) {
                    return vec![];
                }
                let mut args = json!({
                    "project": project,
                    "item": item,
                    "folders": self.project_folders(),
                });
                // None for a reviewer: the item's own reviewAccount.
                if !account.is_empty() {
                    args["account"] = json!(account);
                }
                if review {
                    args["mayAccept"] = json!(may_accept);
                }
                self.shell.projects.writing = Some(item);
                self.shell.projects.note = None;
                let op = if review { "review.start" } else { "plan.start" };
                let mut out: Vec<Out> = self.state().into_iter().collect();
                // Answered as an item's agent's start: its chat shown, or why not.
                out.push(self.call(op, args, Waiting::ItemStart(project)));
                out
            }
            Ask::PlanVersions { item } => {
                let pj = &self.shell.projects;
                let (Some(project), Some(snap)) = (pj.pick.clone(), pj.snapshot.as_ref()) else {
                    return vec![];
                };
                let known = snap["items"].as_array().is_some_and(|l| {
                    l.iter()
                        .any(|i| i["id"] == item.as_str() && i["error"].is_null())
                });
                let key = (project.clone(), item.clone());
                if !known || pj.plans.contains_key(&key) || pj.plans_busy.contains(&key) {
                    return vec![];
                }
                self.shell.projects.plans_busy.insert(key);
                let args =
                    json!({"project": project, "item": item, "folders": self.project_folders()});
                vec![self.call("plan.versions", args, Waiting::PlanVersions(project, item))]
            }
            Ask::PlanUndo { item } => {
                let pj = &self.shell.projects;
                let (Some(project), Some(snap), None) =
                    (pj.pick.clone(), pj.snapshot.as_ref(), pj.writing.as_ref())
                else {
                    return vec![];
                };
                let key = (project.clone(), item.clone());
                let Some(versions) = pj.plans.get(&key).filter(|_| !pj.plans_busy.contains(&key))
                else {
                    return vec![];
                };
                let cur = crate::plans::draft_tree(snap, &item);
                let Some((back, drop)) = crate::plans::undo(versions, &cur) else {
                    return vec![];
                };
                self.shell.projects.plans_busy.insert(key);
                self.shell.projects.writing = Some(item.clone());
                self.shell.projects.note = None;
                let args =
                    json!({"project": project, "item": item, "folders": self.project_folders()});
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call(
                    "plan.discard",
                    args,
                    Waiting::PlanUndo {
                        project,
                        item,
                        back,
                        drop,
                        step: 0,
                    },
                ));
                out
            }
            Ask::ItemEdit { item, fields, rev } => {
                let pj = &self.shell.projects;
                let (Some(project), None) = (pj.pick.clone(), pj.writing.as_ref()) else {
                    return vec![];
                };
                let known = pj.snapshot.as_ref().and_then(|s| s["items"].as_array());
                if !known.is_some_and(|l| {
                    l.iter()
                        .any(|i| i["id"] == item.as_str() && i["error"].is_null())
                }) {
                    return vec![];
                }
                let mut args = json!({
                    "project": project,
                    "item": item,
                    "folders": self.project_folders(),
                });
                for (k, v) in fields {
                    args[k] = v;
                }
                if let Some(rev) = rev {
                    args["expectRev"] = json!(rev);
                }
                self.shell.projects.writing = Some(item);
                self.shell.projects.note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call("item.edit", args, Waiting::ItemEdit(project)));
                out
            }
            Ask::ItemSet { item, fields, rev } => {
                let pj = &self.shell.projects;
                let (Some(project), None) = (pj.pick.clone(), pj.writing.as_ref()) else {
                    return vec![];
                };
                let known = pj.snapshot.as_ref().and_then(|s| s["items"].as_array());
                if !known.is_some_and(|l| {
                    l.iter()
                        .any(|i| i["id"] == item.as_str() && i["error"].is_null())
                }) {
                    return vec![];
                }
                let mut args = json!({
                    "project": project,
                    "item": item,
                    "folders": self.project_folders(),
                });
                for (k, v) in fields {
                    args[k] = v;
                }
                if let Some(rev) = rev {
                    args["expectRev"] = json!(rev);
                }
                self.shell.projects.writing = Some(item);
                self.shell.projects.note = None;
                self.shell.projects.refused_fields = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call("item.set", args, Waiting::ItemSet(project)));
                out
            }
            Ask::ItemAdd { parent, title } => {
                let pj = &self.shell.projects;
                let (Some(project), None) = (pj.pick.clone(), pj.writing.as_ref()) else {
                    return vec![];
                };
                let known = pj.snapshot.as_ref().and_then(|s| s["items"].as_array());
                if !known.is_some_and(|l| {
                    l.iter()
                        .any(|i| i["id"] == parent.as_str() && i["error"].is_null())
                }) {
                    return vec![];
                }
                let args = json!({
                    "project": project,
                    "parent": parent,
                    "items": [{"title": title}],
                    "folders": self.project_folders(),
                });
                self.shell.projects.writing = Some(parent);
                self.shell.projects.note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call("items.create", args, Waiting::ItemAdd(project)));
                out
            }
            // One that could not be read too (the hub deletes its file all the same); never the
            // goal.
            Ask::ItemDelete {
                item,
                with_children,
            } => {
                let pj = &self.shell.projects;
                let (Some(project), None) = (pj.pick.clone(), pj.writing.as_ref()) else {
                    return vec![];
                };
                let snap = pj.snapshot.as_ref();
                let known = snap.and_then(|s| s["items"].as_array());
                if !known.is_some_and(|l| l.iter().any(|i| i["id"] == item.as_str()))
                    || snap.is_some_and(|s| s["rootId"] == item.as_str())
                {
                    return vec![];
                }
                let args = json!({
                    "project": project,
                    "item": item,
                    "withChildren": with_children,
                    "folders": self.project_folders(),
                });
                self.shell.projects.writing = Some(item);
                self.shell.projects.note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call("item.delete", args, Waiting::ItemDelete(project)));
                out
            }
            Ask::ItemMove {
                item,
                parent,
                before,
                after,
            } => {
                let pj = &self.shell.projects;
                let (Some(project), None) = (pj.pick.clone(), pj.writing.as_ref()) else {
                    return vec![];
                };
                let snap = pj.snapshot.as_ref();
                let good = |id: &str| {
                    snap.and_then(|s| s["items"].as_array())
                        .is_some_and(|l| l.iter().any(|i| i["id"] == id && i["error"].is_null()))
                };
                let named = [&parent, &before, &after];
                if !good(&item)
                    || snap.is_some_and(|s| s["rootId"] == item.as_str())
                    || named.iter().any(|r| r.as_deref().is_some_and(|r| !good(r)))
                {
                    return vec![];
                }
                let mut args = json!({
                    "project": project,
                    "item": item,
                    "folders": self.project_folders(),
                });
                for (k, v) in [("parent", parent), ("before", before), ("after", after)] {
                    if let Some(v) = v {
                        args[k] = json!(v);
                    }
                }
                self.shell.projects.writing = Some(item);
                self.shell.projects.note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call("item.move", args, Waiting::ItemMove(project)));
                out
            }
            // The drafts under a good item of the project shown (the goal too: a plan of the
            // whole project).
            Ask::Plan { item, accept } => {
                let pj = &self.shell.projects;
                let (Some(project), None) = (pj.pick.clone(), pj.writing.as_ref()) else {
                    return vec![];
                };
                let known = pj.snapshot.as_ref().and_then(|s| s["items"].as_array());
                if !known.is_some_and(|l| {
                    l.iter()
                        .any(|i| i["id"] == item.as_str() && i["error"].is_null())
                }) {
                    return vec![];
                }
                let args = json!({
                    "project": project,
                    "item": item,
                    "folders": self.project_folders(),
                });
                self.shell.projects.writing = Some(item);
                self.shell.projects.note = None;
                let op = if accept {
                    "plan.accept"
                } else {
                    "plan.discard"
                };
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call(op, args, Waiting::Plan(project)));
                out
            }
            Ask::ItemContinue { item } => {
                let pj = &self.shell.projects;
                let (Some(project), None) = (pj.pick.clone(), pj.writing.as_ref()) else {
                    return vec![];
                };
                let known = pj.snapshot.as_ref().and_then(|s| s["items"].as_array());
                if !known.is_some_and(|l| l.iter().any(|i| i["id"] == item.as_str())) {
                    return vec![];
                }
                let args = json!({
                    "project": project,
                    "item": item,
                    "folders": self.project_folders(),
                });
                self.shell.projects.writing = Some(item);
                self.shell.projects.note = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.call("item.continue", args, Waiting::ItemContinue(project)));
                out
            }
            Ask::HistoryDays(days) => {
                self.shell.days = days;
                // The figures are the period's: those of another are not drawn meanwhile.
                self.shell.usage = None;
                let mut out: Vec<Out> = self.state().into_iter().collect();
                out.push(self.read_usage());
                out
            }
            Ask::HistorySearch(text) => {
                if text == self.shell.search {
                    return vec![];
                }
                self.shell.search = text.clone();
                self.shell.found = None;
                if text.is_empty() {
                    return self.state().into_iter().collect();
                }
                vec![self.call(
                    "chats.search",
                    json!({ "text": text, "limit": 200 }),
                    Waiting::Search(text),
                )]
            }
            Ask::Resume(chat) => self.resume(&chat),
            // The accounts are read again for it: a limit may have come or gone.
            Ask::Handover(chat) => {
                let key = self.key_of(&chat);
                if !self.knows(&key) {
                    return vec![];
                }
                vec![self.call("accounts.list", json!({}), Waiting::HandoverMenu(key))]
            }
            Ask::HandoverTo { chat, account, way } => {
                self.hand_over(&self.key_of(&chat), &account, way)
            }
            Ask::OpenFile { chat, path } => self.reveal_file(&chat, &path).into_iter().collect(),
            Ask::OpenSub { chat, item } => self.reveal_sub(&chat, &item).into_iter().collect(),
            Ask::Earlier { account, cwd } => {
                vec![self.call(
                    "chats.history",
                    json!({}),
                    Waiting::Earlier { account, cwd },
                )]
            }
            Ask::ResumeWith { chat, prompt } => self.resume_with(&chat, prompt, images),
            Ask::Nothing => vec![],
        }
    }

    pub fn on_hub(&mut self, input: HubIn) -> Vec<Out> {
        match input {
            HubIn::List(list) => {
                // A new chat works in a folder: the dialog's folders are read again.
                let new_chat = list
                    .iter()
                    .any(|c| !self.shell.chats.iter().any(|o| o["key"] == c["key"]));
                self.places_due |= new_chat;
                // A turn that ended: what its agent said of its account's use came in it (the
                // hub says no `accounts.changed` for that), so the rail's use is read again.
                let busy = |c: &Value| {
                    matches!(
                        c["state"].as_str(),
                        Some("starting" | "running" | "permission")
                    )
                };
                let ended = self
                    .shell
                    .chats
                    .iter()
                    .filter(|o| busy(o))
                    .any(|o| !list.iter().any(|c| c["key"] == o["key"] && busy(c)));
                self.shell.chats = list;
                self.changes_due = Some(self.changes_due == Some(true));
                // A planner's turn that ended: its drafts kept as a version (first: the state
                // says it is under way).
                let saves = if ended { self.plans_due() } else { vec![] };
                let mut out: Vec<Out> = self.state().into_iter().collect();
                if ended {
                    out.extend(self.read_accounts_again());
                }
                out.extend(saves);
                out.extend(self.read_reviews());
                out.extend(self.read_review_projects(false));
                out
            }
            HubIn::Gone(chat) => self.hide(&chat),
            // The project shown changed: its items are read again (all of them; the event's
            // `items` only say which). Not while a read of it, or a status written to it, is
            // waiting: that answer reads it, or is it. Another project, or another view: the
            // view reads them when it opens. The review reads again a project it reads.
            HubIn::ProjectChanged(project) => {
                // The review's (or Bekleyenler's): a chat's item there may have changed, or its
                // question.
                let review = self.reads_projects()
                    && self
                        .shell
                        .review
                        .projects
                        .iter()
                        .any(|(p, _)| *p == project);
                if review {
                    return self.read_review_snapshot(project).into_iter().collect();
                }
                let shown = self.shell.route == Route::Projects
                    && self.shell.projects.pick.as_deref() == Some(project.as_str());
                let waiting = self.waiting.iter().any(|(_, w)| {
                    matches!(w, Waiting::Snapshot(p) | Waiting::ItemStatus(p) | Waiting::ItemStart(p)
                        | Waiting::ItemContinue(p) | Waiting::ItemEdit(p) | Waiting::ItemSet(p)
                        | Waiting::ItemAdd(p)
                        | Waiting::ItemDelete(p) | Waiting::ItemMove(p) | Waiting::Plan(p)
                        | Waiting::PlanUndo { project: p, .. }
                        if *p == project)
                });
                if !shown || waiting {
                    return vec![];
                }
                vec![self.read_snapshot(project)]
            }
            // v2's "X, Y klasöründe Z projesini oluşturdu." with "Aç": said until the user
            // opens it or closes it, the same project once, the last few. The projects view
            // shown reads its list again (no `projects.changed` for a project made).
            HubIn::ProjectCreated(ev) => {
                let Some(made) = state::made_by_agent(&ev) else {
                    return vec![];
                };
                let list = &mut self.shell.made;
                list.retain(|m| m["project"] != made["project"]);
                list.push(made);
                let over = list.len().saturating_sub(state::MADE_MAX);
                list.drain(..over);
                let project = list.last().map_or(String::new(), |m| {
                    m["project"].as_str().unwrap_or_default().to_string()
                });
                let mut out: Vec<Out> = self.state().into_iter().collect();
                let folders = self.project_folders();
                out.push(self.call(
                    "project.snapshot",
                    json!({ "project": project, "folders": folders }),
                    Waiting::MadeDir(project),
                ));
                if self.shell.route == Route::Projects {
                    let folders = self.project_folders();
                    out.push(self.call(
                        "project.list",
                        json!({ "folders": folders }),
                        Waiting::Projects,
                    ));
                }
                out
            }
            // Read again while the settings show it (a card's "Her zaman izin ver", a chat
            // deleted, another window); the view reads it when it opens.
            HubIn::ReachChanged => {
                if self.shell.route != Route::Settings {
                    return vec![];
                }
                self.read_reach().into_iter().collect()
            }
            // Read again while the settings show them (this window's change, another window's);
            // the view reads them when it opens.
            HubIn::ServersChanged => {
                // The shown chat's servers too (the head's chip and its panel).
                self.shell.mcp.due = true;
                if self.shell.route != Route::Settings {
                    return vec![];
                }
                self.read_servers().into_iter().collect()
            }
            HubIn::Subscribed => vec![self.call("owner.cards", json!({}), Waiting::OwnerCards)],
            // Kept while it is open, gone once it ended; the page is told either way (it shows
            // an expired card, or one whose asker left, until it is closed there).
            HubIn::OwnerCard(card) => {
                let id = card["card"].clone();
                self.owner.retain(|c| c["card"] != id);
                if matches!(card["state"].as_str(), Some("open" | "armed")) {
                    self.owner.push(card.clone());
                } else if !self.owner_ended.contains(&id) {
                    if self.owner_ended.len() == OWNER_ENDED {
                        self.owner_ended.remove(0);
                    }
                    self.owner_ended.push(id);
                }
                self.to_owner(json!({ "op": "card", "card": card }))
                    .into_iter()
                    .collect()
            }
            // Read at the next step ([`ShellPane::background`]) when it is the shown chat's.
            HubIn::McpChanged(chat) => {
                if self.shell.mcp.chat.as_deref() == Some(chat.as_str()) {
                    self.shell.mcp.due = true;
                }
                vec![]
            }
            HubIn::NeedsConfirm { tag, text } => {
                let close = self
                    .waiting
                    .iter()
                    .position(|(t, w)| *t == tag && matches!(w, Waiting::Close(_)));
                match close.map(|at| self.waiting.remove(at).1) {
                    Some(Waiting::Close(chat)) => {
                        let key = self.key_of(&chat);
                        let name = self
                            .shell
                            .chats
                            .iter()
                            .find(|c| c["key"] == key.as_str())
                            .and_then(|c| c["nickname"].as_str())
                            .unwrap_or("")
                            .to_string();
                        let msg = json!({"op": "confirm", "chat": key, "name": name});
                        vec![post("shell.pageMsg", json!({"page": "close", "msg": msg}))]
                    }
                    _ => self.on_hub(HubIn::Reply {
                        tag,
                        result: Err(text),
                    }),
                }
            }
            HubIn::Refused { tag, text, detail } => {
                // A status written over an item that changed since the page read it (another
                // window, an agent, the file by hand): said so; it is read again.
                let item = |w: &Waiting| {
                    matches!(
                        w,
                        Waiting::ItemStatus(_)
                            | Waiting::ItemStart(_)
                            | Waiting::ItemEdit(_)
                            | Waiting::ItemSet(_)
                            | Waiting::ReviewDecide { .. }
                    )
                };
                let changed = detail["code"] == "conflict"
                    && self.waiting.iter().any(|(t, w)| *t == tag && item(w));
                // The item as it is now comes with it: the page has it with the words, so the
                // next try goes at its new revision, not the one refused again before the
                // project is read again.
                if changed {
                    let current = &detail["current"];
                    let of = self.waiting.iter().find(|(t, _)| *t == tag).map(|(_, w)| w);
                    match of {
                        Some(
                            Waiting::ItemStatus(p)
                            | Waiting::ItemStart(p)
                            | Waiting::ItemEdit(p)
                            | Waiting::ItemSet(p),
                        ) if self.shell.projects.pick.as_deref() == Some(p.as_str()) => {
                            if let Some(snap) = self.shell.projects.snapshot.as_mut() {
                                state::item_now(snap, current);
                            }
                        }
                        Some(Waiting::ReviewDecide { project, .. }) => {
                            let projects = self.shell.review.projects.iter_mut();
                            if let Some((_, snap)) =
                                projects.into_iter().find(|(p, _)| p == project)
                            {
                                state::item_now(snap, current);
                            }
                        }
                        _ => {}
                    }
                }
                let start = self
                    .waiting
                    .iter()
                    .any(|(t, w)| *t == tag && matches!(w, Waiting::ItemStart(_)));
                let continued = self
                    .waiting
                    .iter()
                    .any(|(t, w)| *t == tag && matches!(w, Waiting::ItemContinue(_)));
                let edit = self
                    .waiting
                    .iter()
                    .any(|(t, w)| *t == tag && matches!(w, Waiting::ItemEdit(_)));
                // An item's settings refused: each one said by its field too.
                let set = self
                    .waiting
                    .iter()
                    .any(|(t, w)| *t == tag && matches!(w, Waiting::ItemSet(_)));
                if set {
                    self.shell.projects.refused_fields = state::item_set_fields_refused(&detail);
                }
                let committed = self
                    .waiting
                    .iter()
                    .any(|(t, w)| *t == tag && matches!(w, Waiting::ProjectCommit(_)));
                let project_made = self
                    .waiting
                    .iter()
                    .any(|(t, w)| *t == tag && matches!(w, Waiting::ProjectCreate));
                // A project already there: which one, so the page can offer to open it.
                if project_made && detail["code"] == "project_exists" {
                    self.shell.projects.create_exists =
                        detail["args"]["id"].as_str().map(str::to_string);
                }
                let moved = self
                    .waiting
                    .iter()
                    .any(|(t, w)| *t == tag && matches!(w, Waiting::ItemMove(_)));
                let made = self.waiting.iter().any(|(t, w)| {
                    *t == tag && matches!(w, Waiting::ItemAdd(_) | Waiting::ItemDelete(_))
                });
                let deleted = self.waiting.iter().any(|(t, w)| {
                    *t == tag
                        && matches!(
                            w,
                            Waiting::MadeDelete(_) | Waiting::ProjectRemove { files: true, .. }
                        )
                });
                let forgot = self.waiting.iter().any(|(t, w)| {
                    *t == tag && matches!(w, Waiting::ProjectRemove { files: false, .. })
                });
                let mcp_set = self
                    .waiting
                    .iter()
                    .any(|(t, w)| *t == tag && matches!(w, Waiting::McpSet { .. }));
                let owner = self
                    .waiting
                    .iter()
                    .any(|(t, w)| *t == tag && matches!(w, Waiting::OwnerAnswer(_)));
                let servers = self.waiting.iter().any(|(t, w)| {
                    *t == tag
                        && matches!(
                            w,
                            Waiting::ServersSet
                                | Waiting::ServersAdd(_)
                                | Waiting::ServersRemove(_)
                        )
                });
                // A chat opened again (a handed-over chat's "Sohbeti aç", the history's) that the
                // hub no longer has: deleted meanwhile.
                let gone = detail["code"] == "not_found"
                    && self
                        .waiting
                        .iter()
                        .any(|(t, w)| *t == tag && matches!(w, Waiting::Resume(..)));
                let why = if gone {
                    state::say("o sohbet silinmiş.", "it was deleted.").to_string()
                } else if changed {
                    state::say(
                        "Madde bu arada değişti; son hâli okundu. Ona bakıp yeniden dene.",
                        "The item changed meanwhile; it was read again. Look at it and try again.",
                    )
                    .to_string()
                } else if let Some(why) = start
                    .then(|| state::item_start_refusal(&detail, &text))
                    .flatten()
                {
                    why
                } else if let Some(why) = continued
                    .then(|| state::item_continue_refusal(&detail, &text))
                    .flatten()
                {
                    why
                } else if let Some(why) = edit.then(|| state::item_edit_refusal(&detail)).flatten()
                {
                    why
                } else if let Some(why) = set.then(|| state::item_set_refusal(&detail)).flatten() {
                    why
                } else if let Some(why) = made.then(|| state::item_add_refusal(&detail)).flatten() {
                    why
                } else if let Some(why) = moved.then(|| state::item_move_refusal(&detail)).flatten()
                {
                    why
                } else if let Some(why) = project_made
                    .then(|| state::project_create_refusal(&detail, &text))
                    .flatten()
                {
                    why
                } else if let Some(why) = deleted
                    .then(|| state::project_delete_refusal(&detail))
                    .flatten()
                {
                    why
                } else if let Some(why) = forgot
                    .then(|| state::project_forget_refusal(&detail))
                    .flatten()
                {
                    why
                } else if let Some(why) = committed
                    .then(|| state::project_commit_refusal(&detail))
                    .flatten()
                {
                    why
                } else if let Some(why) = servers.then(|| state::servers_refusal(&detail)).flatten()
                {
                    why
                } else if let Some(why) =
                    mcp_set.then(|| state::chat_mcp_refusal(&detail)).flatten()
                {
                    why
                } else if let Some(why) = owner.then(|| state::owner_refusal(&detail)).flatten() {
                    why
                } else {
                    state::refusal(&detail).unwrap_or(text)
                };
                self.on_hub(HubIn::Reply {
                    tag,
                    result: Err(why),
                })
            }
            HubIn::Reply { tag, result } => {
                let Some(at) = self.waiting.iter().position(|(t, _)| *t == tag) else {
                    return vec![];
                };
                match (self.waiting.remove(at).1, result) {
                    (
                        Waiting::Changes {
                            chat,
                            mut items,
                            pages,
                            at,
                        },
                        Ok(page),
                    ) => {
                        if self.shell.shown.as_deref() != Some(chat.as_str()) {
                            return vec![];
                        }
                        let got = page["items"].as_array().into_iter().flatten();
                        items.extend(
                            got.filter(|i| {
                                i["kind"] == "subagent"
                                    || i["diffs"].as_array().is_some_and(|d| !d.is_empty())
                            })
                            .cloned(),
                        );
                        if let Some(before) = page["nextBefore"].as_u64()
                            && pages < CHANGES_PAGES_MAX
                        {
                            let args = json!({ "chat": chat, "limit": 200, "before": before });
                            let more = Waiting::Changes {
                                chat,
                                items,
                                pages: pages + 1,
                                at,
                            };
                            return vec![self.call("chat.page", args, more)];
                        }
                        // A chat with no folder works in the home. Its agent says its paths
                        // from the real folder it works in, which may be another path for it.
                        let (cwd, real) = self.cwds_of(&chat);
                        self.shell.detail = state::detail(
                            &chat,
                            state::changes(&items, &[&cwd, &real]),
                            state::subagents(&items),
                        );
                        self.changes_read = Some((chat, at));
                        self.state().into_iter().collect()
                    }
                    // Not read: tried again when the chat next changes.
                    (Waiting::Changes { .. }, Err(_)) => vec![],
                    (
                        Waiting::Review {
                            chat,
                            mut items,
                            pages,
                            at,
                        },
                        Ok(page),
                    ) => {
                        let got = page["items"].as_array().into_iter().flatten();
                        items.extend(
                            got.filter(|i| {
                                i["toolKind"] == "execute"
                                    || i["diffs"].as_array().is_some_and(|d| !d.is_empty())
                            })
                            .cloned(),
                        );
                        if let Some(before) = page["nextBefore"].as_u64()
                            && pages < CHANGES_PAGES_MAX
                        {
                            let args = json!({ "chat": chat, "limit": 200, "before": before });
                            let more = Waiting::Review {
                                chat,
                                items,
                                pages: pages + 1,
                                at,
                            };
                            return vec![self.call("chat.page", args, more)];
                        }
                        // Pages come newest first: the review reads them in order.
                        items.sort_by_key(|i| i["n"].as_u64().unwrap_or(0));
                        let (cwd, real) = self.cwds_of(&chat);
                        let review = state::review_of(&items, &[&cwd, &real]);
                        let read = &mut self.shell.review.read;
                        read.retain(|(k, _, _)| *k != chat);
                        read.push((chat, at, review));
                        // The rail counts its files on every page.
                        self.state().into_iter().collect()
                    }
                    // Not read: tried again with the next list.
                    (Waiting::Review { .. }, Err(_)) => vec![],
                    // The projects the review no longer reads are forgotten; the others are read
                    // again.
                    (Waiting::ReviewProjects, Ok(v)) => {
                        let ids = self.review_projects_of(&v);
                        let review = &mut self.shell.review;
                        review.projects.retain(|(p, _)| ids.contains(p));
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        for id in ids {
                            out.extend(self.read_review_snapshot(id));
                        }
                        out
                    }
                    // A hub without projects: no chat has an item, the notes still go.
                    (Waiting::ReviewProjects, Err(_)) => vec![],
                    (Waiting::ReviewSnapshot(project), result) => {
                        let projects = &mut self.shell.review.projects;
                        projects.retain(|(p, _)| *p != project);
                        if let Ok(v) = result {
                            projects.push((project, v));
                        }
                        self.state().into_iter().collect()
                    }
                    // Written: the hub told a reopened item's agent what must change; said above
                    // the buttons when it could not. Not written: why, there. The item is read
                    // again either way (its status, its revision changed meanwhile, or the chat
                    // that took its session up).
                    (Waiting::ReviewDecide { chat, project }, result) => {
                        self.shell.review.deciding = None;
                        let said = match result {
                            Ok(v) => state::reopen_unsent(&v),
                            Err(text) => Some(text),
                        };
                        self.shell.review.note =
                            said.map(|text| json!({ "chat": chat, "text": text }));
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        out.extend(self.read_review_snapshot(project));
                        out
                    }
                    // Answered: the question is gone (the snapshot read again says so too); the
                    // answer went to the item's chat when it has one. Refused: the row can be
                    // answered again, with why under it.
                    (Waiting::Answer { project, item }, result) => {
                        let key = state::pending_key(&project, &item);
                        self.shell.pending.writing.retain(|w| *w != key);
                        let chat = result
                            .as_ref()
                            .ok()
                            .and_then(|v| v["sent"]["chat"].as_str())
                            .unwrap_or("")
                            .to_string();
                        let error = match result {
                            Ok(_) => {
                                let projects = self.shell.review.projects.iter_mut();
                                for (_, snap) in projects.filter(|(p, _)| *p == project) {
                                    let items = snap["items"].as_array_mut().into_iter().flatten();
                                    for it in items.filter(|it| it["id"] == item.as_str()) {
                                        it["runtime"]["question"] = Value::Null;
                                    }
                                }
                                None
                            }
                            Err(e) => {
                                self.shell.pending.note = Some(json!({ "item": key, "error": e }));
                                Some(e)
                            }
                        };
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        out.push(called("item.answer", &chat, error));
                        out.extend(self.read_review_snapshot(project));
                        out
                    }
                    (Waiting::Places, Ok(v)) => {
                        self.shell.places = state::hub_places(&v);
                        self.shell.worktrees =
                            v["worktrees"].as_array().cloned().unwrap_or_default();
                        // A chat in one of them shows its repository and branch.
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        // The dialog opened on what was read before (it is read again as the
                        // dialog opens): its folders again (`newPlaces`), with their agents, the
                        // worktrees standing and their work not committed.
                        if self.dialog_open {
                            let data = self.shell.new_agent_with(
                                &self.folder,
                                &self.picked,
                                self.home.as_deref(),
                            );
                            out.extend(self.to_page(state::area_msg(
                                json!({ "op": "newPlaces", "places": data["places"] }),
                            )));
                        }
                        out
                    }
                    // The app's folder and the picked ones are still offered.
                    (Waiting::Places, Err(_)) => vec![],
                    (Waiting::Accounts { dialog }, Ok(v)) => {
                        self.shell.accounts = Account::list(&v);
                        self.shell.setup = state::setup_of(&v);
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        // Only to a dialog still open (v2: none once it closed).
                        if dialog && self.dialog_open {
                            let accounts = self.shell.dialog_accounts();
                            out.extend(self.to_page(state::area_msg(
                                json!({ "op": "newAccounts", "accounts": accounts, "best": null }),
                            )));
                        }
                        out.extend(self.accounts_read_due());
                        out
                    }
                    // No accounts: the page offers `claude` (a new root).
                    (Waiting::Accounts { .. }, Err(_)) => {
                        self.accounts_read_due().into_iter().collect()
                    }
                    (Waiting::History, Ok(v)) => {
                        self.shell.history = v
                            .get("list")
                            .or_else(|| v.get("chats"))
                            .unwrap_or(&v)
                            .as_array()
                            .cloned()
                            .unwrap_or_default();
                        self.state().into_iter().collect()
                    }
                    // The history stays as it was.
                    (Waiting::History, Err(_)) => vec![],
                    // Added: its card says how to sign it in once the accounts are read again.
                    (Waiting::AccountAdd, Ok(v)) => {
                        // `{account: row}` (faustiand), or the row itself.
                        let row = v.get("account").unwrap_or(&v);
                        self.shell.accounts_view = state::AccountsView {
                            added: row["id"].as_str().map(str::to_string),
                            ..Default::default()
                        };
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        out.extend(self.read_accounts_again());
                        out
                    }
                    (Waiting::AccountAdd, Err(e)) => {
                        self.shell.accounts_view = state::AccountsView {
                            error: Some(e),
                            ..Default::default()
                        };
                        self.state().into_iter().collect()
                    }
                    // Removed: its card goes once the accounts are read again (the hub's
                    // `accounts.changed` says so as well).
                    (Waiting::AccountRemove(id), Ok(v)) => {
                        self.shell.accounts_view = state::AccountsView {
                            removed: Some(v["id"].as_str().unwrap_or(&id).to_string()),
                            trash: v["trash"].as_str().map(str::to_string),
                            ..Default::default()
                        };
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        out.extend(self.read_accounts_again());
                        out
                    }
                    (Waiting::AccountRemove(_), Err(e)) => {
                        self.shell.accounts_view = state::AccountsView {
                            remove_error: Some(e),
                            ..Default::default()
                        };
                        self.state().into_iter().collect()
                    }
                    (Waiting::Reach, Ok(v)) => {
                        self.shell.settings.reach = Some(v);
                        self.shell.settings.error = None;
                        self.state().into_iter().collect()
                    }
                    (Waiting::Reach, Err(e)) => {
                        self.shell.settings.error = Some(e);
                        self.state().into_iter().collect()
                    }
                    // "Biten maddenin sohbeti kapansın": the row as the hub has it, read or
                    // just set; a refused change says why under the switch.
                    (Waiting::CloseFinished, Ok(v)) => {
                        let now = state::close_finished_of(&v["limits"][0]);
                        self.shell.settings.close_finished = now;
                        self.shell.settings.close_error = None;
                        self.state().into_iter().collect()
                    }
                    (Waiting::CloseFinished, Err(e)) => {
                        self.shell.settings.close_error = Some(e);
                        self.state().into_iter().collect()
                    }
                    (Waiting::CloseFinishedSet, Ok(v)) => {
                        let settings = &mut self.shell.settings;
                        settings.busy = None;
                        if let Some(now) = state::close_finished_of(&v["limit"]) {
                            settings.close_finished = Some(now);
                        }
                        self.state().into_iter().collect()
                    }
                    // "Yazı boyutu" as the hub keeps it, read or just set; a hub that could not
                    // say leaves the pages at the size they are; a refused change says why under
                    // the slider.
                    (Waiting::FontSize, Ok(v)) => {
                        let Some(px) = state::font_size_of(&v["limits"][0]) else {
                            return vec![];
                        };
                        if Some(px) == self.shell.settings.font_size {
                            return vec![];
                        }
                        self.shell.settings.font_size = Some(px);
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        out.push(Out::App(App::FontSize(px)));
                        out
                    }
                    (Waiting::FontSize, Err(_)) => vec![],
                    (Waiting::FontSizeSet, Ok(v)) => {
                        let settings = &mut self.shell.settings;
                        settings.busy = None;
                        let now = state::font_size_of(&v["limit"]);
                        let changed = now.is_some() && now != settings.font_size;
                        if let Some(px) = now {
                            settings.font_size = Some(px);
                        }
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        out.extend(
                            now.filter(|_| changed)
                                .map(|px| Out::App(App::FontSize(px))),
                        );
                        out
                    }
                    (Waiting::FontSizeSet, Err(e)) => {
                        self.shell.settings.busy = None;
                        let note = json!({ "error": e, "fontSize": true });
                        self.shell.settings.note = Some(note);
                        self.state().into_iter().collect()
                    }
                    (Waiting::CloseFinishedSet, Err(e)) => {
                        self.shell.settings.busy = None;
                        let note = json!({ "error": e, "closeFinished": true });
                        self.shell.settings.note = Some(note);
                        self.state().into_iter().collect()
                    }
                    // Set or taken away: the answer is the setting now (`{reach, always}`; the
                    // names stay, and `reach.changed` reads them again).
                    (w @ (Waiting::ReachSet | Waiting::ReachUnlink(_)), Ok(v)) => {
                        let removed = match w {
                            Waiting::ReachUnlink(pair) => Some(json!({ "removed": pair })),
                            _ => None,
                        };
                        let settings = &mut self.shell.settings;
                        settings.busy = None;
                        settings.note = removed;
                        if let Some(now) = settings.reach.as_mut() {
                            now["reach"] = v["reach"].clone();
                            now["always"] = v["always"].clone();
                            now["mayStart"] = v["mayStart"].clone();
                            now["mayCreateProjects"] = v["mayCreateProjects"].clone();
                        }
                        self.state().into_iter().collect()
                    }
                    (Waiting::ReachSet | Waiting::ReachUnlink(_), Err(e)) => {
                        self.shell.settings.busy = None;
                        self.shell.settings.note = Some(json!({ "error": e }));
                        self.state().into_iter().collect()
                    }
                    // The account's row as the hub has it now: its default model; the rest of
                    // the accounts are read again (the rail, the dialog).
                    (Waiting::AccountModel(id), Ok(v)) => {
                        self.shell.settings.busy = None;
                        self.shell.settings.note = Some(json!({ "model": id }));
                        if let Some(a) = self.shell.accounts.iter_mut().find(|a| a.id == id) {
                            a.default_model = v["defaultModel"]
                                .as_str()
                                .filter(|m| !m.is_empty())
                                .map(str::to_string);
                        }
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        out.extend(self.read_accounts_again());
                        out
                    }
                    (Waiting::AccountModel(id), Err(e)) => {
                        self.shell.settings.busy = None;
                        self.shell.settings.note = Some(json!({ "error": e, "model": id }));
                        self.state().into_iter().collect()
                    }
                    // "MCP istemcileri": the list as the hub gives it (never a token).
                    (Waiting::Clients, Ok(v)) => {
                        self.shell.settings.clients = Some(v);
                        self.shell.settings.clients_error = None;
                        self.state().into_iter().collect()
                    }
                    (Waiting::Clients, Err(e)) => {
                        self.shell.settings.clients_error = Some(e);
                        self.state().into_iter().collect()
                    }
                    // Connected: its token shown this once (while the settings show it); the
                    // list read again has it.
                    (Waiting::ClientAdd, Ok(v)) => {
                        let s = &mut self.shell.settings;
                        s.clients_busy = None;
                        s.connected = (self.shell.route == Route::Settings).then_some(v);
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        out.extend(self.read_clients());
                        out
                    }
                    (Waiting::ClientAdd, Err(e)) => {
                        self.shell.settings.clients_busy = None;
                        self.shell.settings.clients_note = Some(json!({ "error": e, "add": true }));
                        self.state().into_iter().collect()
                    }
                    (Waiting::ClientGrants(id), Ok(v)) => {
                        let s = &mut self.shell.settings;
                        s.clients_busy = None;
                        s.clients_note = Some(json!({ "saved": id }));
                        if let Some(row) = s
                            .clients
                            .as_mut()
                            .and_then(|c| c["clients"].as_array_mut())
                            .and_then(|l| l.iter_mut().find(|c| c["id"] == json!(id)))
                        {
                            row["grants"] = v["grants"].clone();
                        }
                        self.state().into_iter().collect()
                    }
                    (Waiting::ClientRemove(name), Ok(_)) => {
                        self.shell.settings.clients_busy = None;
                        self.shell.settings.clients_note = Some(json!({ "removed": name }));
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        out.extend(self.read_clients());
                        out
                    }
                    (Waiting::ClientGrants(_) | Waiting::ClientRemove(_), Err(e)) => {
                        self.shell.settings.clients_busy = None;
                        self.shell.settings.clients_note = Some(json!({ "error": e }));
                        self.state().into_iter().collect()
                    }
                    // "MCP sunucuları": the list as the hub gives it (never a key's value); a
                    // change is read again from it (its `mcpServers.changed` too).
                    (Waiting::Servers, Ok(v)) => {
                        self.shell.settings.servers = Some(v);
                        self.shell.settings.servers_error = None;
                        self.state().into_iter().collect()
                    }
                    (Waiting::Servers, Err(e)) => {
                        self.shell.settings.servers_error = Some(e);
                        self.state().into_iter().collect()
                    }
                    (Waiting::McpRead { chat, at }, result) => {
                        // Another chat shown meanwhile: the next step reads the one shown
                        // (whatever it read before: a change may have come since).
                        if self.shell.shown.as_deref() != Some(chat.as_str()) {
                            self.shell.mcp.due = true;
                            return vec![];
                        }
                        let m = &mut self.shell.mcp;
                        if m.chat.as_deref() != Some(chat.as_str()) {
                            m.note = None;
                            m.busy = None;
                        }
                        m.chat = Some(chat);
                        m.at = at;
                        match result {
                            Ok(v) => {
                                m.data = v;
                                m.error = None;
                            }
                            Err(e) => {
                                m.data = Value::Null;
                                m.error = Some(e);
                            }
                        }
                        self.state().into_iter().collect()
                    }
                    (Waiting::McpSet { chat, key }, result) => {
                        let m = &mut self.shell.mcp;
                        m.busy = None;
                        // Read again either way: what the hub keeps now, and whether it waits.
                        m.due = true;
                        if m.chat.as_deref() == Some(chat.as_str()) {
                            m.note = Some(match result {
                                Ok(v) => {
                                    json!({ "key": key, "on": v["on"], "applies": v["applies"] })
                                }
                                Err(e) => json!({ "key": key, "error": e }),
                            });
                        }
                        self.state().into_iter().collect()
                    }
                    // Not the proven window (or an older hub): no cards. Said only when there
                    // are some, or were.
                    (Waiting::OwnerCards, result) => {
                        let mut rows = result
                            .ok()
                            .and_then(|v| v["cards"].as_array().cloned())
                            .unwrap_or_default();
                        rows.retain(|r| !self.owner_ended.contains(&r["card"]));
                        if rows.is_empty() && self.owner.is_empty() {
                            return vec![];
                        }
                        self.owner = rows.into_iter().map(Self::owner_row).collect();
                        self.to_owner(json!({ "op": "cards", "cards": self.owner }))
                            .into_iter()
                            .collect()
                    }
                    (Waiting::OwnerAnswer(card), result) => {
                        let msg = match result {
                            Ok(v) => {
                                json!({ "op": "answered", "card": card, "allowed": v["allowed"] })
                            }
                            Err(e) => json!({ "op": "answered", "card": card, "error": e }),
                        };
                        self.to_owner(msg).into_iter().collect()
                    }
                    (Waiting::McpRefresh(chat), result) => {
                        let m = &mut self.shell.mcp;
                        m.busy = None;
                        if m.chat.as_deref() == Some(chat.as_str()) {
                            m.note = Some(match result {
                                Ok(v) => json!({ "refresh": true, "queued": v["queued"] }),
                                Err(e) => json!({ "refresh": true, "error": e }),
                            });
                        }
                        self.state().into_iter().collect()
                    }
                    (Waiting::ServersSet, Ok(_)) => {
                        self.shell.settings.servers_busy = None;
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        out.extend(self.read_servers());
                        out
                    }
                    (Waiting::ServersAdd(name), Ok(_)) => {
                        self.shell.settings.servers_busy = None;
                        self.shell.settings.servers_note = Some(json!({ "added": name }));
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        out.extend(self.read_servers());
                        out
                    }
                    (Waiting::ServersRemove(name), Ok(_)) => {
                        self.shell.settings.servers_busy = None;
                        self.shell.settings.servers_note = Some(json!({ "removed": name }));
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        out.extend(self.read_servers());
                        out
                    }
                    (Waiting::ServersAdd(_), Err(e)) => {
                        self.shell.settings.servers_busy = None;
                        self.shell.settings.servers_note = Some(json!({ "error": e, "add": true }));
                        self.state().into_iter().collect()
                    }
                    (Waiting::ServersSet | Waiting::ServersRemove(_), Err(e)) => {
                        self.shell.settings.servers_busy = None;
                        self.shell.settings.servers_note = Some(json!({ "error": e }));
                        self.state().into_iter().collect()
                    }
                    // Made: shown (its snapshot is the answer), said once; the list read
                    // again has it. Not made: why, under the questions still open.
                    (Waiting::ProjectCreate, Ok(v)) => {
                        let pj = &mut self.shell.projects;
                        pj.creating = false;
                        pj.create_answers += 1;
                        let Some(id) = v["id"].as_str().map(str::to_string) else {
                            return self.state().into_iter().collect();
                        };
                        pj.folder = None;
                        pj.created = Some(json!({
                            "id": id,
                            "title": v["title"],
                            "restored": v["restored"] == true,
                        }));
                        pj.pick = Some(id);
                        pj.note = None;
                        let mut snap = v;
                        if let Some(o) = snap.as_object_mut() {
                            o.remove("restored");
                        }
                        pj.snapshot = Some(snap);
                        let folders = self.project_folders();
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        out.push(self.call(
                            "project.list",
                            json!({ "folders": folders }),
                            Waiting::Projects,
                        ));
                        out
                    }
                    // Off the list (or deleted): said under the bar; it is shown no more, nor told
                    // as made, and the list is read again (the hub's `projects.changed` comes
                    // too, for a project no longer there).
                    (Waiting::ProjectRemove { project, files }, Ok(_)) => {
                        self.shell.made.retain(|m| m["project"] != project.as_str());
                        let pj = &mut self.shell.projects;
                        let title = pj
                            .list
                            .iter()
                            .flatten()
                            .find(|p| p["id"] == project.as_str())
                            .and_then(|p| p["title"].as_str())
                            .filter(|t| !t.is_empty())
                            .unwrap_or(&project)
                            .to_string();
                        pj.removing = None;
                        let text = state::project_removed(&title, files);
                        pj.remove_note =
                            Some(json!({"project": project, "ok": true, "text": text}));
                        if let Some(list) = pj.list.as_mut() {
                            list.retain(|p| p["id"] != project.as_str());
                        }
                        if pj.pick.as_deref() == Some(project.as_str()) {
                            pj.pick = None;
                            pj.snapshot = None;
                            pj.note = None;
                            pj.created = None;
                            pj.commit_note = None;
                        }
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        if self.shell.route == Route::Projects {
                            let folders = self.project_folders();
                            out.push(self.call(
                                "project.list",
                                json!({ "folders": folders }),
                                Waiting::Projects,
                            ));
                        }
                        out
                    }
                    // Not removed: why, under the bar; the project stays.
                    (Waiting::ProjectRemove { project, .. }, Err(why)) => {
                        let pj = &mut self.shell.projects;
                        pj.removing = None;
                        pj.remove_note =
                            Some(json!({"project": project, "ok": false, "text": why}));
                        self.state().into_iter().collect()
                    }
                    // Committed or not: said, for the project it was asked for.
                    (Waiting::ProjectCommit(project), result) => {
                        let pj = &mut self.shell.projects;
                        pj.committing = false;
                        let (ok, text) = match result {
                            Ok(v) => (true, state::project_committed(&v)),
                            Err(e) => (false, e),
                        };
                        pj.commit_note = Some(json!({"project": project, "ok": ok, "text": text}));
                        self.state().into_iter().collect()
                    }
                    (Waiting::ProjectCreate, Err(e)) => {
                        self.shell.projects.creating = false;
                        self.shell.projects.create_answers += 1;
                        // The hub's error with no code (v2's English words): said here too.
                        let why = state::project_create_refusal(&Value::Null, &e).unwrap_or(e);
                        self.shell.projects.create_note = Some(why);
                        self.state().into_iter().collect()
                    }
                    // Where a made project's files are, for its "Sil"'s question (v2 says it);
                    // without it the question says its folder.
                    (Waiting::MadeDir(project), Ok(v)) => {
                        let Some(dir) = v["dir"].as_str().filter(|d| !d.is_empty()) else {
                            return vec![];
                        };
                        let Some(m) = self
                            .shell
                            .made
                            .iter_mut()
                            .find(|m| m["project"] == project.as_str())
                        else {
                            return vec![];
                        };
                        m["dir"] = json!(dir);
                        self.state().into_iter().collect()
                    }
                    (Waiting::MadeDir(_), Err(_)) => vec![],
                    // Deleted: its notice goes, and the projects view shows it no more (the hub's
                    // `projects.changed` comes too; the list read again has it no more).
                    (Waiting::MadeDelete(project), Ok(_)) => {
                        self.shell.made.retain(|m| m["project"] != project.as_str());
                        let pj = &mut self.shell.projects;
                        if pj.pick.as_deref() == Some(project.as_str()) {
                            pj.pick = None;
                            pj.snapshot = None;
                            pj.note = None;
                            pj.created = None;
                        }
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        if self.shell.route == Route::Projects {
                            let folders = self.project_folders();
                            out.push(self.call(
                                "project.list",
                                json!({ "folders": folders }),
                                Waiting::Projects,
                            ));
                        }
                        out
                    }
                    // Not deleted: why, in its notice; "Sil" may be pressed again.
                    (Waiting::MadeDelete(project), Err(why)) => {
                        let Some(m) = self
                            .shell
                            .made
                            .iter_mut()
                            .find(|m| m["project"] == project.as_str())
                        else {
                            return vec![];
                        };
                        if let Some(o) = m.as_object_mut() {
                            o.remove("deleting");
                            o.insert("error".into(), json!(why));
                        }
                        self.state().into_iter().collect()
                    }
                    (Waiting::Projects, Ok(v)) => {
                        let pick = self.shell.projects.listed(&v, &self.folder);
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        out.extend(pick.map(|p| self.read_snapshot(p)));
                        out
                    }
                    // A hub without the projects service says why; the page says there are
                    // none to show.
                    (Waiting::Projects, Err(e)) => {
                        self.shell.projects.error = Some(e);
                        self.state().into_iter().collect()
                    }
                    // Only the project shown now.
                    (Waiting::Snapshot(p), Ok(v))
                        if self.shell.projects.pick.as_deref() == Some(p.as_str()) =>
                    {
                        self.shell.projects.snapshot = Some(v);
                        // Kept first: the state says it is under way ("Geri al" waits).
                        let saves = self.plans_due();
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        out.extend(saves);
                        out
                    }
                    // An item's versions: kept as the hub has them (none when it could not say),
                    // and the drafts now kept when they are a new one.
                    (Waiting::PlanVersions(project, item), result) => {
                        let pj = &mut self.shell.projects;
                        let key = (project, item);
                        pj.plans_busy.remove(&key);
                        let versions = result
                            .ok()
                            .and_then(|v| v["versions"].as_array().cloned())
                            .unwrap_or_default();
                        pj.plans.insert(key, versions);
                        let saves = self.plans_due();
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        out.extend(saves);
                        out
                    }
                    (Waiting::PlanSave(project, item), result) => {
                        let pj = &mut self.shell.projects;
                        let key = (project, item);
                        pj.plans_busy.remove(&key);
                        if let Some(v) = result.ok().and_then(|v| v["versions"].as_array().cloned())
                        {
                            pj.plans.insert(key, v);
                        }
                        self.state().into_iter().collect()
                    }
                    // "Geri al", step by step; done or refused, the project is read again.
                    (
                        Waiting::PlanUndo {
                            project,
                            item,
                            back,
                            drop,
                            step,
                        },
                        result,
                    ) => {
                        let folders = self.project_folders();
                        let next = match (&result, step) {
                            (Ok(_), 0) if back.as_array().is_some_and(|l| !l.is_empty()) => Some((
                                1,
                                "items.create",
                                json!({"project": project, "parent": item,
                                    "draft": true, "items": crate::plans::spec(&back),
                                    "folders": folders}),
                            )),
                            (Ok(_), 0 | 1) if drop => Some((
                                2,
                                "plan.dropVersion",
                                json!({"project": project, "item": item, "folders": folders}),
                            )),
                            _ => None,
                        };
                        if let Some((step, op, args)) = next {
                            let w = Waiting::PlanUndo {
                                project,
                                item,
                                back,
                                drop,
                                step,
                            };
                            return vec![self.call(op, args, w)];
                        }
                        let pj = &mut self.shell.projects;
                        let key = (project.clone(), item.clone());
                        pj.plans_busy.remove(&key);
                        pj.writing = None;
                        match result {
                            Ok(v) if step == 2 => {
                                if let Some(l) = v["versions"].as_array() {
                                    pj.plans.insert(key, l.clone());
                                }
                            }
                            Ok(_) => {}
                            Err(text) => {
                                pj.note = Some(json!({"item": item, "text": text}));
                            }
                        }
                        if pj.pick.as_deref() != Some(project.as_str()) {
                            return self.state().into_iter().collect();
                        }
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        out.push(self.read_snapshot(project));
                        out
                    }
                    (Waiting::Snapshot(p), Err(e))
                        if self.shell.projects.pick.as_deref() == Some(p.as_str()) =>
                    {
                        self.shell.projects.error = Some(e);
                        self.state().into_iter().collect()
                    }
                    (Waiting::Snapshot(_), _) => vec![],
                    // Written or not, the project is read again: the item as it is now.
                    (
                        Waiting::ItemStatus(project)
                        | Waiting::ItemEdit(project)
                        | Waiting::ItemSet(project)
                        | Waiting::ItemMove(project)
                        | Waiting::Plan(project),
                        result,
                    ) => {
                        let pj = &mut self.shell.projects;
                        let item = pj.writing.take();
                        let fields = pj.refused_fields.take();
                        if pj.pick.as_deref() != Some(project.as_str()) {
                            return vec![];
                        }
                        // Reopened, its comment that reached no agent is said too.
                        let said = match result {
                            Ok(v) => state::reopen_unsent(&v),
                            Err(text) => Some(text),
                        };
                        pj.note = said.map(|text| {
                            let mut n = json!({"item": item, "text": text});
                            if let Some(f) = fields {
                                n["fields"] = f;
                            }
                            n
                        });
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        out.push(self.read_snapshot(project));
                        out
                    }
                    // Made or deleted, or not: the project is read again. Made, the page picks the
                    // new item once it is there; refused, why, by the item asked about.
                    (waiting @ (Waiting::ItemAdd(_) | Waiting::ItemDelete(_)), result) => {
                        let (Waiting::ItemAdd(project) | Waiting::ItemDelete(project)) = &waiting
                        else {
                            unreachable!("an add or a delete")
                        };
                        let project = project.clone();
                        let pj = &mut self.shell.projects;
                        let item = pj.writing.take();
                        if pj.pick.as_deref() != Some(project.as_str()) {
                            return vec![];
                        }
                        match (&waiting, result) {
                            (Waiting::ItemAdd(_), Ok(v)) => {
                                pj.made = v["items"][0]["id"].as_str().map(str::to_string);
                            }
                            (_, Ok(_)) => {}
                            (_, Err(text)) => pj.note = Some(json!({"item": item, "text": text})),
                        }
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        out.push(self.read_snapshot(project));
                        out
                    }
                    // Started (or continued): its chat is shown (as the new agent dialog's), and
                    // the project is read again: the item is running now, or its row names the
                    // new chat that took its session up (the hub writes no item file for that,
                    // so no `projects.changed` comes; a chat opened, or opened again, changes no
                    // file). Refused: why, under the item, and read again.
                    (waiting @ (Waiting::ItemStart(_) | Waiting::ItemContinue(_)), result) => {
                        let again = match (&waiting, &result) {
                            (Waiting::ItemContinue(_), Ok(v)) => v["resumed"] == "new",
                            _ => true,
                        };
                        let (Waiting::ItemStart(project) | Waiting::ItemContinue(project)) =
                            waiting
                        else {
                            unreachable!("a start or a continue")
                        };
                        let pj = &mut self.shell.projects;
                        let item = pj.writing.take();
                        pj.start_answers += 1;
                        let mine = pj.pick.as_deref() == Some(project.as_str());
                        let chat = result.as_ref().ok().and_then(|v| {
                            v["chat"]
                                .as_str()
                                .filter(|c| !c.is_empty())
                                .map(str::to_string)
                        });
                        if let (Err(text), true) = (&result, mine) {
                            pj.note = Some(json!({"item": item, "text": text}));
                        }
                        let mut out = Vec::new();
                        if mine && again {
                            out.push(self.read_snapshot(project));
                        }
                        match chat {
                            Some(chat) => {
                                self.places_due = true;
                                self.shell.route = Route::Chat;
                                out.extend(self.show(&chat));
                            }
                            None => out.extend(self.state()),
                        }
                        out
                    }
                    // Only the figures of the period shown now; without them none are drawn.
                    (Waiting::Usage(days), Ok(v)) if days == self.shell.days => {
                        self.shell.usage = Some(v);
                        self.state().into_iter().collect()
                    }
                    (Waiting::Usage(_), _) => vec![],
                    // Only the answer for what the box holds now; one for an older text is
                    // dropped. Without an answer the page's own filter stays.
                    (Waiting::Search(text), Ok(v)) if text == self.shell.search => {
                        let rows = v.as_array().map_or(&[][..], Vec::as_slice);
                        self.shell.found = Some(rows.iter().filter_map(state::found_row).collect());
                        self.state().into_iter().collect()
                    }
                    (Waiting::Search(_), _) => vec![],
                    // A chat that left is out of the open chats at once, not when the hub's new
                    // list comes: else another that leaves before that list would put it back
                    // in its place (`hide`), a deleted chat shown again.
                    (Waiting::Close(chat), Ok(v)) => {
                        let key = key_in(&v, &chat);
                        self.shell.chats.retain(|c| c["key"] != key.as_str());
                        let mut out = vec![called("chat.close", &key, None)];
                        let hid = self.hide(&key);
                        if hid.is_empty() {
                            out.extend(self.state());
                        }
                        out.extend(hid);
                        out
                    }
                    (Waiting::Forget(chat), Ok(v)) => {
                        let key = key_in(&v, &chat);
                        self.shell.chats.retain(|c| c["key"] != key.as_str());
                        self.shell.history.retain(|c| c["key"] != key.as_str());
                        if self.shell.pick.as_deref() == Some(key.as_str()) {
                            self.shell.pick = None;
                        }
                        let mut out = vec![called("chat.forget", &key, None)];
                        let hid = self.hide(&key);
                        if hid.is_empty() {
                            out.extend(self.state());
                        }
                        out.extend(hid);
                        out
                    }
                    (Waiting::Continue(chat), Ok(v)) => {
                        vec![called("chat.send", &key_in(&v, &chat), None)]
                    }
                    // The hub sends no new list for a nickname: the rows change here.
                    (Waiting::Rename { chat, nickname }, Ok(v)) => {
                        let key = key_in(&v, &chat);
                        let nickname = v["nickname"].as_str().unwrap_or(&nickname).to_string();
                        for c in self
                            .shell
                            .chats
                            .iter_mut()
                            .chain(self.shell.history.iter_mut())
                        {
                            if c["key"] == key.as_str() {
                                c["nickname"] = json!(nickname);
                            }
                        }
                        let mut out = vec![called("chat.rename", &key, None)];
                        out.extend(self.state());
                        out
                    }
                    // Drawn at once (the hub's list follows with it).
                    (Waiting::Flag { chat, flag, on }, Ok(v)) => {
                        let key = key_in(&v, &chat);
                        for c in self.shell.chats.iter_mut() {
                            if c["key"] == key.as_str() {
                                c[flag.name()] = json!(on);
                            }
                        }
                        let mut out = vec![called("chat.flag", &key, None)];
                        out.extend(self.state());
                        out
                    }
                    (Waiting::Resume(chat, Some((account, way))), Ok(v)) => {
                        let key = key_in(&v, &chat);
                        self.shell.history.retain(|c| c["key"] != key.as_str());
                        if self.shell.pick.as_deref() == Some(key.as_str()) {
                            self.shell.pick = None;
                        }
                        let mut out = vec![called("chat.resume", &key, None)];
                        out.push(self.call(
                            "chat.handover",
                            handover_args(&key, &account, way.as_deref()),
                            Waiting::Handover(key.clone()),
                        ));
                        out
                    }
                    (Waiting::Resume(chat, None), Ok(v)) => {
                        let key = key_in(&v, &chat);
                        self.shell.history.retain(|c| c["key"] != key.as_str());
                        if self.shell.pick.as_deref() == Some(key.as_str()) {
                            self.shell.pick = None;
                        }
                        self.shell.route = Route::Chat;
                        let mut out = vec![called("chat.resume", &key, None)];
                        out.extend(self.show(&key));
                        out
                    }
                    (Waiting::HandoverMenu(chat), result) => {
                        // Not read: the menu says what was known.
                        if let Ok(v) = result {
                            self.shell.accounts = Account::list(&v);
                        }
                        self.handover_menu(&chat).into_iter().collect()
                    }
                    (Waiting::Handover(chat), Ok(v)) => {
                        let mut out = vec![called("chat.handover", &chat, None)];
                        if let Some(new) = v["chat"].as_str().filter(|c| !c.is_empty()) {
                            self.shell.route = Route::Chat;
                            out.extend(self.show(new));
                        }
                        out
                    }
                    (Waiting::Handover(chat), Err(e)) => {
                        vec![called("chat.handover", &chat, Some(e))]
                    }
                    (Waiting::Earlier { account, cwd }, result) => {
                        // As the history view reads it (a bare list, or under `list`/`chats`).
                        let rows: Vec<Value> = result
                            .ok()
                            .and_then(|v| {
                                v.get("list")
                                    .or_else(|| v.get("chats"))
                                    .unwrap_or(&v)
                                    .as_array()
                                    .cloned()
                            })
                            .unwrap_or_default();
                        let folder = if cwd.is_empty() {
                            self.folder.clone()
                        } else {
                            cwd.clone()
                        };
                        let msg = state::earlier(&rows, &account, &cwd, &folder);
                        self.to_page(msg).into_iter().collect()
                    }
                    (
                        Waiting::ResumeWith {
                            chat,
                            prompt,
                            images,
                        },
                        Ok(v),
                    ) => {
                        let key = key_in(&v, &chat);
                        let mut out = vec![called("chat.resume", &key, None)];
                        out.extend(self.resumed(&key, prompt, &images));
                        out
                    }
                    (Waiting::ResumeWith { chat, .. }, Err(e)) => {
                        let mut out: Vec<Out> = self
                            .to_page(state::new_done(Some(&e)))
                            .into_iter()
                            .collect();
                        out.push(called("chat.resume", &chat, Some(e)));
                        out
                    }
                    (Waiting::Close(chat), Err(e)) => vec![called("chat.close", &chat, Some(e))],
                    (Waiting::Forget(chat), Err(e)) => vec![called("chat.forget", &chat, Some(e))],
                    (Waiting::Rename { chat, .. }, Err(e)) => {
                        vec![called("chat.rename", &chat, Some(e))]
                    }
                    (Waiting::Resume(chat, _), Err(e)) => {
                        vec![called("chat.resume", &chat, Some(e))]
                    }
                    (Waiting::TeamOff(chat), Ok(v)) => {
                        let key = key_in(&v, &chat);
                        let on = v["team"] == true;
                        self.team_set(&[key.as_str()], on);
                        let mut out = vec![called("chat.team", &key, None)];
                        out.extend(self.team_said(
                            &key,
                            json!({ "op": "off", "team": on, "note": v["note"] }),
                        ));
                        out.extend(self.state());
                        out
                    }
                    (Waiting::TeamStop(chat), Ok(v)) => {
                        let key = key_in(&v, &chat);
                        let stopped: Vec<&str> = v["stopped"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                            .collect();
                        let n = stopped.len();
                        let stopped: Vec<String> =
                            stopped.into_iter().map(str::to_string).collect();
                        let keys: Vec<&str> = stopped.iter().map(String::as_str).collect();
                        self.team_set(&keys, false);
                        let mut out = vec![called("team.stop", &key, None)];
                        out.extend(self.team_said(&key, json!({ "op": "stop", "stopped": n })));
                        out.extend(self.state());
                        out
                    }
                    (Waiting::TeamOff(chat), Err(e)) => {
                        let mut out = vec![called("chat.team", &chat, Some(e.clone()))];
                        out.extend(self.team_said(&chat, json!({ "op": "off", "error": e })));
                        out
                    }
                    (Waiting::TeamStop(chat), Err(e)) => {
                        let mut out = vec![called("team.stop", &chat, Some(e.clone()))];
                        out.extend(self.team_said(&chat, json!({ "op": "stop", "error": e })));
                        out
                    }
                    (Waiting::Flag { chat, .. }, Err(e)) => {
                        vec![called("chat.flag", &chat, Some(e))]
                    }
                    (Waiting::Continue(chat), Err(e)) => vec![called("chat.send", &chat, Some(e))],
                    (Waiting::Stop(chat), Ok(v)) => {
                        vec![called("chat.stop", &key_in(&v, &chat), None)]
                    }
                    (Waiting::Stop(chat), Err(e)) => vec![called("chat.stop", &chat, Some(e))],
                    // Answered: the row goes with the hub's next chats list (the question is no
                    // longer open in it), not before.
                    (Waiting::Decide { chat, .. }, Ok(v)) => {
                        vec![called("permission.answer", &key_in(&v, &chat), None)]
                    }
                    // Refused: the row can be answered again, with why under it.
                    (Waiting::Decide { chat, item }, Err(e)) => {
                        let view = &mut self.shell.pending;
                        view.writing.retain(|w| *w != item);
                        view.note = Some(json!({ "item": item, "error": e }));
                        let mut out: Vec<Out> = self.state().into_iter().collect();
                        out.push(called("permission.answer", &chat, Some(e)));
                        out
                    }
                    (Waiting::Start { mut start, dialog }, result) => {
                        self.starting = false;
                        // In a new worktree the chat works in the hub's folder, not the one picked.
                        if let Some(f) = result.as_ref().ok().and_then(|v| v["folder"].as_str()) {
                            start.folder = Some(f.to_string());
                        }
                        let chat = result.and_then(|v| {
                            ["chat", "key"]
                                .iter()
                                .find_map(|k| v[*k].as_str().map(str::to_string))
                                .ok_or_else(|| format!("agent.start answered no chat: {v}"))
                        });
                        let mut out = Vec::new();
                        match chat {
                            Ok(chat) => {
                                // Gone with it; the others whole were taken off the dialog.
                                self.attachments.drop_ended();
                                if dialog {
                                    out.extend(self.to_page(state::new_done(None)));
                                }
                                out.push(Out::App(App::Started {
                                    chat: chat.clone(),
                                    start,
                                }));
                                // Its folder has an agent now.
                                self.places_due = true;
                                out.extend(self.show(&chat));
                            }
                            Err(why) => {
                                if dialog {
                                    out.extend(self.to_page(state::new_done(Some(&why))));
                                }
                                out.push(Out::App(App::StartFailed(why)));
                            }
                        }
                        out
                    }
                }
            }
        }
    }
}

/// `chat.handover`'s arguments: the way only when one was picked (the hub's default is the
/// transcript).
fn handover_args(chat: &str, account: &str, way: Option<&str>) -> Value {
    let mut args = json!({ "chat": chat, "account": account });
    if let Some(way) = way {
        args["way"] = json!(way);
    }
    args
}
