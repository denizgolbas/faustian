//! The pane's state machine: what the page and the hub said in, what to post and call out.
//!
//! Page side (bridge v1, chat kind): the page's `sys.ready` asks for the whole chat
//! (`chat.update {full: true}`); `chat.send` becomes the hub's `chat.send`, `chat.cancel` its
//! `chat.stop`, `chat.decide` its `permission.answer`, `chat.fetchEarlier` its `chat.page {before}` (the page asks when it scrolls up
//! to a [`crate::model::placeholder`]). Hub side: `chat.subscribe`'s
//! `ChatPage` loads the model, each `chat.delta` becomes a partial `chat.update` with the items
//! it touched.

use fa_island_proto::check_host;
use s1_bridge::envelope::{Envelope, ErrorCode};
use serde_json::{Value, json};

use crate::model::{Applied, ChatModel};

/// How many items one `chat.update` carries at most (bridge v1: chunks of 256).
pub const CHUNK: usize = 256;
/// The tail `chat.subscribe` asks for.
pub const TAIL: u64 = 50;

/// What the hub said, as the app's hub client hands it over.
#[derive(Debug, Clone)]
pub enum HubIn {
    /// `chat.subscribe`'s reply (`ChatPage`).
    Page(Value),
    /// One `chat.delta` event's body.
    Delta(Value),
    /// `chat.page`'s reply (`ChatPage`) to the call [`Out::Hub`] marked with `tag`.
    Paged { tag: u32, page: Value },
    /// A call failed. `tag` is the call's, when it had one.
    Failed {
        op: String,
        tag: Option<u32>,
        msg: String,
    },
}

/// A hub call to make. `tag` comes back in [`HubIn::Paged`] / [`HubIn::Failed`].
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub op: &'static str,
    pub args: Value,
    pub tag: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// Post to the chat island.
    Page(Envelope),
    /// Call on the hub.
    Hub(Call),
}

/// What a `chat.page` call is for.
#[derive(Debug)]
enum Paging {
    /// The page's `chat.fetchEarlier` request.
    Earlier(Envelope),
    /// Item `n` fell out of step.
    Refetch(u64),
}

#[derive(Debug)]
pub struct ChatPane {
    chat: String,
    model: Option<ChatModel>,
    /// The page said `sys.ready` and has not been sent the whole chat yet.
    page_waiting: bool,
    page_ready: bool,
    /// `chat.page` calls out, by tag.
    paging: Vec<(u32, Paging)>,
    next_tag: u32,
}

/// The chat's header as v2's page reads it. v2's page reads `options`, `peers`, `queued` and
/// `commands` as arrays and `account` as an object (`{id, tool, label}`) without checking;
/// faustiand's header is `{nickname, state, cwd, account: "<id>"}`. What is missing is filled
/// in, an account id becomes that object; a header that has them keeps them.
pub fn page_meta(meta: &Value) -> Value {
    let mut out = match meta {
        Value::Object(o) => o.clone(),
        _ => Default::default(),
    };
    for k in ["options", "peers", "queued", "commands"] {
        if !out.get(k).is_some_and(Value::is_array) {
            out.insert(k.into(), Value::Array(vec![]));
        }
    }
    let account = match out.get("account") {
        Some(Value::Object(_)) => None,
        Some(Value::String(id)) => {
            // An account id starts with its tool ("claude", "claude-2", "codex:work").
            let tool = id.split(['-', '_', ':', '.']).next().unwrap_or(id);
            Some(json!({ "id": id, "tool": tool, "label": id }))
        }
        _ => Some(json!({ "id": "", "tool": "", "label": "" })),
    };
    if let Some(a) = account {
        out.insert("account".into(), a);
    }
    Value::Object(out)
}

fn post(env: Envelope) -> Out {
    debug_assert!(
        check_host(&env).is_ok(),
        "{}: {:?}",
        env.t,
        check_host(&env)
    );
    Out::Page(env)
}

impl ChatPane {
    pub fn new(chat: &str) -> Self {
        Self {
            chat: chat.to_string(),
            model: None,
            page_waiting: false,
            page_ready: false,
            paging: Vec::new(),
            next_tag: 1,
        }
    }

    pub fn chat(&self) -> &str {
        &self.chat
    }

    pub fn model(&self) -> Option<&ChatModel> {
        self.model.as_ref()
    }

    /// The first call: open the chat.
    pub fn start(&mut self) -> Vec<Out> {
        vec![self.subscribe()]
    }

    fn subscribe(&self) -> Out {
        Out::Hub(Call {
            op: "chat.subscribe",
            args: json!({ "chat": self.chat, "tail": TAIL, "form": "full" }),
            tag: None,
        })
    }

    /// The page's `sys.ready` (`fa_island_proto::Inbound::Ready`): it can take the chat now.
    /// A page made again (its island reloaded) says it again and gets the whole chat again.
    pub fn on_page_ready(&mut self) -> Vec<Out> {
        self.page_ready = true;
        self.page_waiting = true;
        self.flush_full()
    }

    fn flush_full(&mut self) -> Vec<Out> {
        if !self.page_waiting {
            return vec![];
        }
        let Some(m) = &self.model else {
            return vec![];
        };
        self.page_waiting = false;
        let items: Vec<&Value> = m.items().collect();
        let order = m.order();
        let chunks: Vec<&[&Value]> = if items.is_empty() {
            vec![&[]]
        } else {
            items.chunks(CHUNK).collect()
        };
        let last = chunks.len() - 1;
        chunks
            .into_iter()
            .enumerate()
            .map(|(i, chunk)| {
                // The page draws on the full update, so it comes last, with every item held.
                post(Envelope::event(
                    "chat.update",
                    Some(json!({ "meta": page_meta(&m.meta), "order": order, "items": chunk, "full": i == last })),
                ))
            })
            .collect()
    }

    fn partial(&self, ids: &[String]) -> Option<Out> {
        let m = self.model.as_ref()?;
        let items: Vec<&Value> = ids.iter().filter_map(|id| m.by_id(id)).collect();
        let b = json!({ "meta": page_meta(&m.meta), "order": m.order(), "items": items, "full": false });
        Some(post(Envelope::event("chat.update", Some(b))))
    }

    /// A page → host envelope the island bridge let through (`Inbound::App`).
    pub fn on_page(&mut self, env: &Envelope) -> Vec<Out> {
        let b = env.b.as_ref().unwrap_or(&Value::Null);
        match env.t.as_str() {
            "chat.send" => {
                let text = b["text"].as_str().unwrap_or("");
                if text.trim().is_empty() {
                    return vec![];
                }
                vec![Out::Hub(Call {
                    op: "chat.send",
                    args: json!({
                        "chat": self.chat,
                        "text": text,
                        // queue: wait for the running turn; steer: v2 sends it at once.
                        "queue": b["mode"] != "steer",
                    }),
                    tag: None,
                })]
            }
            "chat.cancel" => vec![Out::Hub(Call {
                op: "chat.stop",
                args: json!({ "chat": self.chat }),
                tag: None,
            })],
            "chat.fetchEarlier" if env.is_request() => self.fetch_earlier(env, b),
            "chat.decide" => match (b["item"].as_str(), b["option"].as_str()) {
                (Some(item), Some(option)) => vec![Out::Hub(Call {
                    op: "permission.answer",
                    args: json!({ "chat": self.chat, "item": item, "option": option }),
                    tag: None,
                })],
                _ => vec![],
            },
            // chat.rendered, chat.view, chat.draft: nothing for the hub in Ü0.
            _ => vec![],
        }
    }

    fn fetch_earlier(&mut self, env: &Envelope, b: &Value) -> Vec<Out> {
        let before = self
            .model
            .as_ref()
            .and_then(|m| b["before"].as_str().and_then(|id| m.n_of(id)));
        let Some(before) = before else {
            return vec![post(Envelope::reply_ok(
                env,
                "chat.fetchEarlier",
                Some(json!({ "items": [], "earlier": 0 })),
            ))];
        };
        let limit = b["count"].as_u64().unwrap_or(50).clamp(1, 200);
        let args = json!({ "chat": self.chat, "before": before, "limit": limit, "form": "full" });
        vec![self.page_call(args, Paging::Earlier(env.clone()))]
    }

    fn page_call(&mut self, args: Value, why: Paging) -> Out {
        let tag = self.next_tag;
        self.next_tag += 1;
        self.paging.push((tag, why));
        Out::Hub(Call {
            op: "chat.page",
            args,
            tag: Some(tag),
        })
    }

    fn take_paging(&mut self, tag: u32) -> Option<Paging> {
        let at = self.paging.iter().position(|(t, _)| *t == tag)?;
        Some(self.paging.remove(at).1)
    }

    /// `chat.page {around: n}` for each item out of step, unless one is out already.
    fn refetch(&mut self, ns: Vec<u64>) -> Vec<Out> {
        let mut out = Vec::new();
        for n in ns {
            let asked = self
                .paging
                .iter()
                .any(|(_, p)| matches!(p, Paging::Refetch(m) if *m == n));
            if !asked {
                let args = json!({ "chat": self.chat, "around": n, "limit": 1, "form": "full" });
                out.push(self.page_call(args, Paging::Refetch(n)));
            }
        }
        out
    }

    pub fn on_hub(&mut self, input: HubIn) -> Vec<Out> {
        match input {
            HubIn::Page(page) => match ChatModel::from_page(&page) {
                Ok(m) => {
                    self.model = Some(m);
                    // A new subscription (first, or after a reset): the page draws it anew.
                    self.page_waiting = self.page_ready;
                    self.flush_full()
                }
                Err(_) => vec![],
            },
            HubIn::Delta(delta) => {
                let Some(m) = self.model.as_mut() else {
                    return vec![];
                };
                match m.apply(&delta) {
                    Applied::Changed { ids, refetch } => {
                        let mut out = self.refetch(refetch);
                        if !ids.is_empty() || delta.get("meta").is_some() {
                            out.extend(self.partial(&ids));
                        }
                        out
                    }
                    Applied::Resubscribe(_) => {
                        self.model = None;
                        self.paging.retain(|(_, p)| matches!(p, Paging::Earlier(_)));
                        vec![self.subscribe()]
                    }
                }
            }
            HubIn::Paged { tag, page } => match self.take_paging(tag) {
                Some(Paging::Earlier(req)) => self.earlier_came(req, &page),
                Some(Paging::Refetch(_)) => {
                    match self.model.as_mut().map(|m| m.refresh(&page)) {
                        Some(Ok(ids)) => self.partial(&ids).into_iter().collect(),
                        // Another epoch: the deltas say so too and resubscribe.
                        _ => vec![],
                    }
                }
                None => vec![],
            },
            HubIn::Failed { tag, msg, .. } => match tag.and_then(|t| self.take_paging(t)) {
                Some(Paging::Earlier(req)) => vec![post(Envelope::reply_err(
                    &req,
                    ErrorCode::Failed,
                    Some(&msg),
                ))],
                // An item that cannot be fetched again: the whole chat then.
                Some(Paging::Refetch(_)) => {
                    self.model = None;
                    vec![self.subscribe()]
                }
                None => vec![],
            },
        }
    }

    fn earlier_came(&mut self, req: Envelope, page: &Value) -> Vec<Out> {
        let ids = match self.model.as_mut().map(|m| m.prepend(page)) {
            Some(Ok(ids)) => ids,
            _ => {
                return vec![post(Envelope::reply_err(
                    &req,
                    ErrorCode::Failed,
                    Some("the chat changed"),
                ))];
            }
        };
        let m = self.model.as_ref().expect("prepend needed the model");
        let items: Vec<&Value> = ids.iter().filter_map(|id| m.by_id(id)).collect();
        // The new order first (their placeholders become their ids), then the reply.
        let reply = json!({ "items": items, "earlier": m.above() });
        let mut out: Vec<Out> = self.partial(&ids).into_iter().collect();
        out.push(post(Envelope::reply_ok(
            &req,
            "chat.fetchEarlier",
            Some(reply),
        )));
        out
    }
}
