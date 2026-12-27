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
    run_keeping(app, chat, page, post, None).await;
}

/// [`run`], the chat's draft kept in `drafts`.
pub async fn run_keeping(
    app: AppHub,
    chat: String,
    mut page: mpsc::UnboundedReceiver<PageIn>,
    post: mpsc::UnboundedSender<Envelope>,
    drafts: Option<Drafts>,
) {
    let mut pane = ChatPane::new(&chat).keeping_drafts(drafts);
    let (done_tx, mut done_rx) = mpsc::unbounded_channel::<Done>();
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
                    tokio::spawn(carry(app.clone(), call, done_tx.clone()));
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
                None => return,
            },
            Some(done) = done_rx.recv() => match done {
                Done::Opened(Ok((first, stream))) => {
                    events = Some(stream);
                    outs = pane.on_hub(HubIn::Page(first));
                }
                Done::Opened(Err(msg)) => {
                    outs = pane.on_hub(HubIn::Failed { op: "chat.subscribe".into(), tag: None, msg });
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

/// One hub call, as its own task.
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
        (Ok(done), _) if op == "chat.handover" => HubIn::HandedOver(done),
        (Ok(done), _) if op == "chat.unqueue" => HubIn::Unqueued(done),
        (Ok(_), _) => return None,
        (Err(e), tag) => {
            let msg = e.to_string();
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
        assert!(back("chat.send", Some(3), Ok(json!({}))).is_none());
        assert!(matches!(
            back("chat.page", Some(4), Ok(json!({"items": []}))),
            Some(HubIn::Paged { tag: 4, .. })
        ));
    }
}
