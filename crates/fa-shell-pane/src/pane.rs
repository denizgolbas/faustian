//! The shell pane's state machine: what the page and the hub said in, what to post, call and
//! do out (as faustian-app's window did with `shell_state`: `on_shell`, `show_chat`,
//! `push_shell`, `start_agent`).
//!
//! Page side (bridge v1, shell kind): `sys.ready` asks for the state (`shell.state {page:
//! "v2", data}`); `shell.openChat {chat}` and a row's `show` show a chat; `shell.newChat` and
//! the area's `newAgent` open the new agent dialog (`shell.pageMsg {page: "v2", msg}` with its
//! data); its `newStart` becomes `agent.start`, answered `newDone`; `shell.pageMsg {page:
//! "layout", msg: {slot}}` says where the chat's island goes. A row's `close` becomes
//! `chat.close`, `forget` `chat.forget`, `rename` `chat.rename`, `flag` `chat.flag`; `route: "history"` fetches
//! `chats.history` and draws it, `historyPick` / `historyDays` redraw it, `resume` opens a
//! closed chat again (`chat.resume`) and shows it. Hub side: the chat list and the accounts
//! redraw the page; `chat.gone` takes a shown chat that closed away ([`App::Hide`]).

use crate::state::{self, Account, Ask, Flag, Route, Shell, Start};
use s1_bridge::envelope::Envelope;
use serde_json::{Value, json};

/// What the dialog says when an agent is already starting.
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
    /// The new agent dialog opened.
    Dialog,
    /// `agent.start` made this chat (it is shown too: an [`App::Show`] follows).
    Started { chat: String, start: Start },
    /// `agent.start` failed.
    StartFailed(String),
    /// The shown chat closed or was deleted: its island goes (nothing is shown over the slot).
    Hide(String),
    /// A call on a chat failed (`op`: `chat.close`, `chat.forget`, `chat.rename`,
    /// `chat.flag`, `chat.resume`); `why` as the hub said (`NEEDS_CONFIRM` for a chat at work closed
    /// without `stop`).
    Failed {
        op: &'static str,
        chat: String,
        why: String,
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
    /// A tagged call's answer, or why it failed.
    Reply {
        tag: u32,
        result: Result<Value, String>,
    },
}

/// A tagged call waiting for its answer.
#[derive(Debug, Clone)]
enum Waiting {
    Accounts,
    Start { start: Start, dialog: bool },
    Close(String),
    Forget(String),
    Rename { chat: String, nickname: String },
    Flag { chat: String, flag: Flag, on: bool },
    History,
    Resume(String),
}

#[derive(Debug)]
pub struct ShellPane {
    shell: Shell,
    /// The folder a new agent works in when the dialog names none (the app's).
    folder: String,
    page_ready: bool,
    /// The slot last said ([`App::Slot`]); none before the page said one.
    slot: Option<Option<Slot>>,
    /// An `agent.start` is out.
    starting: bool,
    waiting: Vec<(u32, Waiting)>,
    next_tag: u32,
}

fn failed(op: &'static str, chat: String, why: String) -> Vec<Out> {
    vec![Out::App(App::Failed { op, chat, why })]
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
            starting: false,
            waiting: Vec::new(),
            next_tag: 1,
        }
    }

    /// The data the page is drawn from.
    pub fn shell(&self) -> &Shell {
        &self.shell
    }

    /// The hub calls to make first: the chat list as a stream, the accounts.
    pub fn start(&mut self) -> Vec<Out> {
        let accounts = self.call("accounts.list", json!({}), Waiting::Accounts);
        vec![
            Out::Hub(Call {
                op: "events.subscribe",
                args: json!({ "kinds": ["chat.list", "chat.gone"] }),
                tag: None,
            }),
            accounts,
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
        self.state().into_iter().collect()
    }

    /// The page is gone (its island closed): nothing is posted until the next ready.
    pub fn on_page_gone(&mut self) {
        self.page_ready = false;
        self.slot = None;
    }

    /// The state message, to a ready page.
    fn state(&self) -> Option<Out> {
        self.page_ready.then(|| {
            post(
                "shell.state",
                json!({ "page": "v2", "data": self.shell.state() }),
            )
        })
    }

    /// A v2 message to the page (`shell.pageMsg {page: "v2", msg}`), to a ready page.
    fn to_page(&self, msg: Value) -> Option<Out> {
        self.page_ready
            .then(|| post("shell.pageMsg", json!({ "page": "v2", "msg": msg })))
    }

    /// Shows `chat` (a row clicked, a chat the app reopened): the page draws it as shown, the
    /// window puts its island over the slot.
    pub fn show(&mut self, chat: &str) -> Vec<Out> {
        self.shell.shown = Some(chat.to_string());
        let mut out: Vec<Out> = self.state().into_iter().collect();
        out.push(Out::App(App::Show(chat.to_string())));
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
            Waiting::Resume(chat.into()),
        )]
    }

    /// Changes the view; the history is fetched again each time it opens.
    pub fn route(&mut self, route: Route) -> Vec<Out> {
        self.shell.route = route;
        let mut out: Vec<Out> = self.state().into_iter().collect();
        if route == Route::History {
            out.push(self.call("chats.history", json!({}), Waiting::History));
        }
        out
    }

    /// The shown chat is no more: its island goes. Nothing when another one is shown.
    fn hide(&mut self, chat: &str) -> Vec<Out> {
        if self.shell.shown.as_deref() != Some(chat) {
            return vec![];
        }
        self.shell.shown = None;
        let mut out: Vec<Out> = self.state().into_iter().collect();
        out.push(Out::App(App::Hide(chat.into())));
        out
    }

    /// `agent.start` for the app (its own buttons): nothing when one is already starting.
    pub fn start_agent(&mut self, s: Start) -> Vec<Out> {
        self.start_from(s, false)
    }

    fn start_from(&mut self, s: Start, dialog: bool) -> Vec<Out> {
        if self.starting {
            return match dialog {
                true => self
                    .to_page(state::new_done(Some(BUSY)))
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
        vec![self.call("agent.start", args, Waiting::Start { start: s, dialog })]
    }

    /// A page → host envelope the island bridge let through (`Inbound::App`).
    pub fn on_page(&mut self, env: &Envelope) -> Vec<Out> {
        let b = env.b.clone().unwrap_or(Value::Null);
        let ask = match (env.t.as_str(), b["page"].as_str()) {
            ("shell.openChat", _) => match b["chat"].as_str() {
                Some(chat) if !chat.is_empty() => Ask::Show(chat.to_string()),
                _ => Ask::Nothing,
            },
            ("shell.newChat", _) => Ask::NewAgent,
            ("shell.pageMsg", Some("layout")) => {
                let slot = Slot::of(&b["msg"]["slot"]);
                if self.slot == Some(slot) {
                    return vec![];
                }
                // Said when the chat gets a place or loses it, not for the first "none yet".
                let say = slot.is_some() || matches!(self.slot, Some(Some(_)));
                self.slot = Some(slot);
                return match say {
                    true => vec![Out::App(App::Slot(slot))],
                    false => vec![],
                };
            }
            ("shell.pageMsg", Some("v2")) => state::ask(&b["msg"]),
            _ => Ask::Nothing,
        };
        match ask {
            Ask::Show(chat) => self.show(&chat),
            Ask::NewAgent => {
                let data = self.shell.new_agent(&self.folder);
                let mut out: Vec<Out> = self
                    .to_page(state::area_msg(json!({ "op": "newAgent", "data": data })))
                    .into_iter()
                    .collect();
                out.push(Out::App(App::Dialog));
                out
            }
            Ask::Start(s) => self.start_from(s, true),
            Ask::Close { chat, stop } => self.close(&chat, stop),
            Ask::Forget(chat) => self.forget(&chat),
            Ask::Rename { chat, nickname } => self.rename(&chat, &nickname),
            Ask::Flag { chat, flag, on } => self.flag(&chat, flag, on),
            Ask::Route(r) => self.route(r),
            Ask::HistoryPick(chat) => {
                self.shell.pick = Some(chat);
                self.state().into_iter().collect()
            }
            Ask::HistoryDays(days) => {
                self.shell.days = days;
                self.state().into_iter().collect()
            }
            Ask::Resume(chat) => self.resume(&chat),
            Ask::Nothing => vec![],
        }
    }

    pub fn on_hub(&mut self, input: HubIn) -> Vec<Out> {
        match input {
            HubIn::List(list) => {
                self.shell.chats = list;
                self.state().into_iter().collect()
            }
            HubIn::Gone(chat) => self.hide(&chat),
            HubIn::Reply { tag, result } => {
                let Some(at) = self.waiting.iter().position(|(t, _)| *t == tag) else {
                    return vec![];
                };
                match (self.waiting.remove(at).1, result) {
                    (Waiting::Accounts, Ok(v)) => {
                        self.shell.accounts = Account::list(&v);
                        self.state().into_iter().collect()
                    }
                    // No accounts: the page offers `claude` (a new root).
                    (Waiting::Accounts, Err(_)) => vec![],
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
                    (Waiting::Close(chat), Ok(_)) => self.hide(&chat),
                    (Waiting::Forget(chat), Ok(_)) => {
                        self.shell.history.retain(|c| c["key"] != chat.as_str());
                        if self.shell.pick.as_deref() == Some(chat.as_str()) {
                            self.shell.pick = None;
                        }
                        let mut out = self.hide(&chat);
                        if out.is_empty() {
                            out.extend(self.state());
                        }
                        out
                    }
                    // The hub sends no new list for a nickname: the rows change here.
                    (Waiting::Rename { chat, nickname }, Ok(v)) => {
                        let key = v["chat"].as_str().unwrap_or(&chat).to_string();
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
                        self.state().into_iter().collect()
                    }
                    // Drawn at once (the hub's list follows with it).
                    (Waiting::Flag { chat, flag, on }, Ok(v)) => {
                        let key = v["chat"].as_str().unwrap_or(&chat).to_string();
                        for c in self.shell.chats.iter_mut() {
                            if c["key"] == key.as_str() {
                                c[flag.name()] = json!(on);
                            }
                        }
                        self.state().into_iter().collect()
                    }
                    (Waiting::Resume(chat), Ok(v)) => {
                        let key = v["chat"].as_str().unwrap_or(&chat).to_string();
                        self.shell.history.retain(|c| c["key"] != key.as_str());
                        if self.shell.pick.as_deref() == Some(key.as_str()) {
                            self.shell.pick = None;
                        }
                        self.shell.route = Route::Chat;
                        self.show(&key)
                    }
                    (Waiting::Close(chat), Err(why)) => failed("chat.close", chat, why),
                    (Waiting::Forget(chat), Err(why)) => failed("chat.forget", chat, why),
                    (Waiting::Rename { chat, .. }, Err(why)) => failed("chat.rename", chat, why),
                    (Waiting::Resume(chat), Err(why)) => failed("chat.resume", chat, why),
                    (Waiting::Flag { chat, .. }, Err(why)) => failed("chat.flag", chat, why),
                    (Waiting::Start { start, dialog }, result) => {
                        self.starting = false;
                        let chat = result.and_then(|v| {
                            ["chat", "key"]
                                .iter()
                                .find_map(|k| v[*k].as_str().map(str::to_string))
                                .ok_or_else(|| format!("agent.start answered no chat: {v}"))
                        });
                        let mut out = Vec::new();
                        match chat {
                            Ok(chat) => {
                                if dialog {
                                    out.extend(self.to_page(state::new_done(None)));
                                }
                                out.push(Out::App(App::Started {
                                    chat: chat.clone(),
                                    start,
                                }));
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
