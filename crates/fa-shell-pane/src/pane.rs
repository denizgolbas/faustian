//! The shell pane's state machine: what the page and the hub said in, what to post, call and
//! do out (as faustian-app's window did with `shell_state`: `on_shell`, `show_chat`,
//! `push_shell`, `start_agent`).
//!
//! Page side (bridge v1, shell kind): `sys.ready` asks for the state (`shell.state {page:
//! "v2", data}`); `shell.openChat {chat}` and a row's `show` show a chat; `shell.newChat` and
//! the area's `newAgent` open the new agent dialog (`shell.pageMsg {page: "v2", msg}` with its
//! data); its `newStart` becomes `agent.start`, answered `newDone`; `shell.pageMsg {page:
//! "layout", msg: {slot}}` says where the chat's island goes. Hub side: the chat list and the
//! accounts redraw the page.

use crate::state::{self, Account, Ask, Shell, Start};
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
                args: json!({ "kinds": ["chat.list"] }),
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
            Ask::Nothing => vec![],
        }
    }

    pub fn on_hub(&mut self, input: HubIn) -> Vec<Out> {
        match input {
            HubIn::List(list) => {
                self.shell.chats = list;
                self.state().into_iter().collect()
            }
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
