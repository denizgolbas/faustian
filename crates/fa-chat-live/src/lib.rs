//! The chat pane against the real hub (g3y7t7, Ü0): [`run`] carries out what
//! [`fa_chat_pane::ChatPane`] asks of the hub through `faustian_hub_client::AppHub`'s client
//! (`faustiand`) and feeds the answers and the chat's deltas back; the island's messages come in
//! on one channel and the envelopes to post go out on another.
//!
//! ```text
//! let (page_tx, page_rx) = mpsc::unbounded_channel();     // island → pane
//! let (post_tx, post_rx) = mpsc::unbounded_channel();     // pane → island
//! tokio::spawn(fa_chat_live::run(app.clone(), chat, page_rx, post_tx));
//! // the island bridge's Inbound::Ready → page_tx.send(PageIn::Ready)
//! // its Inbound::App(env)              → page_tx.send(PageIn::App(env))
//! // the island destroyed (frozen)      → page_tx.send(PageIn::Gone); a new island's Ready
//! //                                       then gets the whole chat
//! // every envelope from post_rx        → post it to the island (env.to_page_script())
//! ```
//!
//! Runs on the app's background executor, never on the UI thread. Hub calls run as their own
//! tasks, so a slow one does not hold up the chat's deltas. It ends when the page side closes.
//! [`run_keeping`] keeps the chat's half-typed message on disk too ([`fa_chat_pane::drafts`]).

pub use fa_chat_pane::drafts::Drafts;
pub use fa_chat_pane::views::Views;
use fa_chat_pane::{Call, ChatPane, HubIn, Out};
use faustian_hub_client::AppHub;
use faustian_link::{EventStream, LinkError, StreamItem, Subscription};
use s1_bridge::envelope::Envelope;
use serde_json::Value;
use tokio::sync::mpsc;

/// What the chat island said (from `fa_island_proto::IslandBridge::receive`).
#[derive(Debug, Clone)]
pub enum PageIn {
    /// `Inbound::Ready`: the page can take the chat.
    Ready,
    /// `Inbound::App`: a chat message.
    App(Envelope),
    /// The page is gone (its island frozen or closed): nothing is posted until the next
    /// [`PageIn::Ready`], which gets the whole chat (`ChatPane::on_page_gone`).
    Gone,
    /// The shell asked for the chat's account menu (`ChatPane::pick_account`): the user picks
    /// the account to hand the chat to there.
    PickAccount,
    /// A file row of the shell's right panel was clicked: the page shows this item, the card
    /// of the file's last change (`ChatPane::reveal`).
    Reveal(String),
    /// Paths picked with the page's "+" (the system's picker after its `attach.pick`), each
    /// with what is there (`fa_chat_pane::attach::found`; `ChatPane::picked`).
    Picked(Vec<(String, fa_chat_pane::attach::Found)>),
    /// The page's `clip.readFiles` request and what the host read off the clipboard for it
    /// (Linux: the picture, after the user's paste key; `ChatPane::pasted`).
    Pasted(Envelope, Result<Option<Vec<u8>>, &'static str>),
}

/// What a hub call came back with.
enum Done {
    Opened(Result<(Value, EventStream), String>),
    Hub(HubIn),
}

/// Runs the pane of `chat` until `page` closes.
pub async fn run(
    app: AppHub,
    chat: String,
    page: mpsc::UnboundedReceiver<PageIn>,
    post: mpsc::UnboundedSender<Envelope>,
) {
    run_keeping(app, chat, page, post, None, None).await;
}

/// Keeps `views` to the chats open in the hub (`chat.list`): a chat closed or deleted loses
/// where its page was ([`Views::only`]). `said` gets how many are kept after each list. Runs
/// until the hub's stream ends (the app's link closed); one for the app, beside its panes.
pub async fn follow_views(app: AppHub, views: Views, said: impl Fn(usize) + Send + 'static) {
    let mut args = serde_json::Map::new();
    args.insert("kinds".into(), Value::from(vec!["chat.list"]));
    let Ok((first, mut events)) = app.hub().subscribe(Subscription::events(args)).await else {
        return;
    };
    let keep = |list: &Value| {
        if let Some(rows) = list["list"].as_array() {
            let open: Vec<&str> = rows.iter().filter_map(|c| c["key"].as_str()).collect();
            views.only(&open);
        }
        said(views.len());
    };
    keep(&first);
    while let Some(item) = events.next().await {
        match item {
            StreamItem::Event(e) if e.event == "chat.list" => keep(&Value::Object(e.data)),
            StreamItem::End(_) => return,
            _ => {}
        }
    }
}

/// [`run`], the chat's draft kept in `drafts`, where its page was in `views`.
pub async fn run_keeping(
    app: AppHub,
    chat: String,
    mut page: mpsc::UnboundedReceiver<PageIn>,
    post: mpsc::UnboundedSender<Envelope>,
    drafts: Option<Drafts>,
    views: Option<Views>,
) {
    let mut pane = ChatPane::new(&chat)
        .keeping_drafts(drafts)
        .keeping_views(views);
    let (done_tx, mut done_rx) = mpsc::unbounded_channel::<Done>();
    // What the user does in the chat (send, take back, steer, stop, answer…) reaches the hub in
    // the order it was done, one call after the other: each was its own task, and two messages
    // sent one right after another could wait in the other order. The hub answers these at
    // once; reads (a page, the accounts), the subscription and a setting ([`in_order`]) still
    // go side by side.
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
        for out in outs.drain(..) {
            match out {
                Out::Page(env) => {
                    if post.send(env).is_err() {
                        return;
                    }
                }
                Out::Hub(call) => {
                    // A new subscription replaces the old one.
                    if call.op == "chat.subscribe" {
                        events = None;
                    }
                    if in_order(call.op) {
                        let _ = acts_tx.send(call);
                    } else {
                        tokio::spawn(carry(app.clone(), call, done_tx.clone()));
                    }
                }
            }
        }
        tokio::select! {
            got = page.recv() => match got {
                Some(PageIn::Ready) => outs = pane.on_page_ready(),
                Some(PageIn::App(env)) => outs = pane.on_page(&env),
                Some(PageIn::Gone) => pane.on_page_gone(),
                Some(PageIn::PickAccount) => outs = pane.pick_account(),
                Some(PageIn::Reveal(id)) => outs = pane.reveal(&id),
                Some(PageIn::Picked(files)) => outs = pane.picked(&files),
                Some(PageIn::Pasted(req, got)) => outs = pane.pasted(&req, got),
                None => return,
            },
            Some(done) = done_rx.recv() => match done {
                Done::Opened(Ok((first, stream))) => {
                    events = Some(stream);
                    outs = pane.on_hub(HubIn::Page(first));
                }
                Done::Opened(Err(msg)) => {
                    outs = pane.on_hub(HubIn::Failed { op: "chat.subscribe".into(), tag: None, msg, code: None });
                }
                Done::Hub(h) => outs = pane.on_hub(h),
            },
            Some(item) = next(&mut events) => match item {
                StreamItem::Event(ev) if ev.event == "chat.delta" => {
                    outs = pane.on_hub(HubIn::Delta(Value::Object(ev.data)));
                }
                // Missed changes could not be replayed: start from the hub's fresh answer.
                StreamItem::Reset(data) | StreamItem::Resumed { exact: false, data } => {
                    outs = pane.on_hub(HubIn::Page(data));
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

/// Whether `op` is something the user did, to reach the hub in order. Not a read, and not
/// `chat.option`: the hub answers it only once the agent took it (up to its start limit), and a
/// stop or a message must not wait behind an agent that is slow to.
fn in_order(op: &str) -> bool {
    !matches!(
        op,
        "chat.subscribe" | "chat.page" | "accounts.list" | "limits.list" | "chat.option"
    )
}

/// One hub call.
async fn carry(app: AppHub, call: Call, done: mpsc::UnboundedSender<Done>) {
    let Call { op, args, tag } = call;
    if op == "chat.subscribe" {
        // Raw, not AppHub::open_chat_with's typed ChatPage: v2's page reads item and meta
        // fields the schema does not list, and a typed round trip would drop them.
        let mut sub = Subscription::chat(args["chat"].as_str().unwrap_or(""));
        for k in ["tail", "form"] {
            if let Some(v) = args.get(k) {
                sub = sub.arg(k, v.clone());
            }
        }
        let opened = app.hub().subscribe(sub).await.map_err(|e| e.to_string());
        let _ = done.send(Done::Opened(opened));
        return;
    }
    let got = app.hub().call_raw(op, args).await;
    if let Some(back) = back(op, tag, got) {
        let _ = done.send(Done::Hub(back));
    }
}

/// The hub's answer to `op` (marked `tag`) as the pane reads it; `None` for one it does not read.
fn back(op: &str, tag: Option<u32>, got: Result<Value, LinkError>) -> Option<HubIn> {
    Some(match (got, tag) {
        (Ok(page), Some(tag)) if op == "chat.page" => HubIn::Paged { tag, page },
        (Ok(list), _) if op == "accounts.list" => HubIn::Accounts(list),
        (Ok(list), _) if op == "limits.list" => HubIn::Limits(list),
        (Ok(done), _) if op == "chat.handover" => HubIn::HandedOver(done),
        (Ok(done), _) if op == "chat.unqueue" => HubIn::Unqueued(done),
        (Ok(done), _) if op == "chat.signin" => HubIn::SignedIn(done),
        (Ok(_), _) => return None,
        (Err(e), tag) => {
            let msg = e.to_string();
            let code = match &e {
                LinkError::Hub { code: Some(c), .. } => Some(c.as_str().to_string()),
                _ => None,
            };
            match e {
                // Why, by name: the pane says it in the page's language.
                LinkError::Hub {
                    detail: Some(detail),
                    ..
                } if detail.contains_key("code") => HubIn::Refused {
                    op: op.into(),
                    tag,
                    msg,
                    detail: Value::Object(detail),
                },
                _ => HubIn::Failed {
                    op: op.into(),
                    tag,
                    msg,
                    code,
                },
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn hub_error(detail: Option<Value>) -> LinkError {
        LinkError::Hub {
            code: None,
            message: "\"a.png\" could not be kept".into(),
            detail: detail.and_then(|d| d.as_object().cloned()),
            retry_after_ms: None,
        }
    }

    /// `chat.signin`'s answer reaches the pane whole: with "Giriş yap", the page's address for
    /// the window to open.
    #[test]
    fn a_sign_in_answer_reaches_the_pane() {
        let done = json!({"chat": "hub:1", "state": "waiting", "url": "https://a.example/x"});
        match back("chat.signin", None, Ok(done.clone())) {
            Some(HubIn::SignedIn(d)) => assert_eq!(d, done),
            other => panic!("{other:?}"),
        }
    }

    /// A refusal that names why (its detail has a code) reaches the pane with it; one that
    /// does not, or another error, as a plain failure; an answer the pane does not read, not.
    #[test]
    fn a_hub_refusal_with_a_code_reaches_the_pane_with_it() {
        let detail = json!({"code": "attachment_save_failed", "args": {"name": "a.png"}});
        match back("chat.send", Some(3), Err(hub_error(Some(detail.clone())))) {
            Some(HubIn::Refused {
                op,
                tag,
                msg,
                detail: d,
            }) => {
                assert_eq!((op.as_str(), tag, d), ("chat.send", Some(3), detail));
                assert!(msg.contains("could not be kept"), "{msg}");
            }
            other => panic!("{other:?}"),
        }
        for e in [
            hub_error(None),
            hub_error(Some(json!({"why": "no code"}))),
            LinkError::Disconnected("gone".into()),
        ] {
            assert!(matches!(
                back("chat.send", Some(3), Err(e)),
                Some(HubIn::Failed { tag: Some(3), .. })
            ),);
        }
        // A refusal with no detail keeps the hub's code, for the pane to say why (a balance
        // card's free model: CONFLICT, NOT_FOUND…).
        let conflict = LinkError::Hub {
            code: Some(serde_json::from_value(json!("CONFLICT")).unwrap()),
            message: "the card was answered".into(),
            detail: None,
            retry_after_ms: None,
        };
        match back("chat.balanceFree", None, Err(conflict)) {
            Some(HubIn::Failed { op, code, .. }) => {
                assert_eq!(
                    (op.as_str(), code.as_deref()),
                    ("chat.balanceFree", Some("CONFLICT"))
                );
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            back(
                "chat.send",
                Some(3),
                Err(LinkError::Disconnected("gone".into()))
            ),
            Some(HubIn::Failed { code: None, .. })
        ));
        assert!(back("chat.send", Some(3), Ok(json!({}))).is_none());
        assert!(matches!(
            back("chat.page", Some(4), Ok(json!({"items": []}))),
            Some(HubIn::Paged { tag: 4, .. })
        ));
    }
}
