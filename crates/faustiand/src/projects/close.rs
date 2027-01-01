//! v2's closing of finished chats (`workitems/window.js`, `faustian.projects.closeFinishedChats`):
//! an item's worker chat whose item went from working (`running`, `reopened`) to finished
//! (`done`, `toReview`) is closed once its last turn has ended and nothing waits for the user,
//! [`CLOSE_AFTER`] after it, so its last words are seen. Its transcript stays with its agent, and
//! the item's chat is opened again from it (`item.continue`). The chat stays open when the user
//! wrote to it since Faustian's last message ([`user_wrote`]); it waits while something keeps it
//! open ([`keeps_open`]). Its row in the item's runtime says it was closed, as v2's
//! `item.chatClosed` writes it ([`closed`]).
//!
//! What the hub reads of the chat and of its item is given to these rules; the hub keeps the
//! chats and their timers (`crate::hub`).

use super::start::{self, Bound};
use super::write::{self, append_log};
use super::{Projects, same_path};
use faustian_hub_wire::HubError;
use serde_json::{Map, Value, json};
use std::path::Path;
use std::time::Duration;

/// v2's `CLOSE_AFTER_MS`: kept a moment after the last turn, so its last words are seen.
pub const CLOSE_AFTER: Duration = Duration::from_millis(1500);
/// v2's `WORKING`.
pub const WORKING: [&str; 2] = ["running", "reopened"];
/// v2's `FINISHED`.
pub const FINISHED: [&str; 2] = ["done", "toReview"];

/// What the rules read of a chat's item now (its snapshot's row).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemNow {
    pub status: String,
    /// The item waits for the user: `needsYou`, or a question in its runtime.
    pub asks: bool,
    /// The chat is the item's last worker chat (v2's `lastChat`).
    pub last_worker: bool,
}

/// What the rules read of the chat: its state, its items, and the labels of the messages
/// waiting to go (`None`: the user's own).
#[derive(Debug, Clone, Default)]
pub struct ChatNow<'a> {
    pub state: &'a str,
    pub items: &'a [Value],
    pub queued: Vec<Option<&'a str>>,
    /// A question of the agent's, or a card asking the user, open (the hub's own count).
    pub asking: bool,
}

/// Item `b`'s row now, as chat `chat` sees it: none when the item is gone or cannot be read
/// (v2 passes over an item with an error).
pub fn item_now(home: Option<&Path>, b: &Bound, chat: &str) -> Option<ItemNow> {
    let folder = b.folder().to_string_lossy().into_owned();
    let all = Projects::discover(home, &[folder]);
    let p = all.list.iter().find(|p| same_path(&p.folder, b.folder()))?;
    let snap = p.snapshot();
    let it = snap["items"]
        .as_array()?
        .iter()
        .find(|i| i["id"] == b.item())?;
    if it.get("error").is_some_and(|e| !e.is_null()) {
        return None;
    }
    let last = it["runtime"]["chats"]
        .as_array()
        .into_iter()
        .flatten()
        .rfind(|c| c["role"] == "worker");
    Some(ItemNow {
        status: it["status"].as_str().unwrap_or("").to_string(),
        asks: it["needsYou"] == true || !it["runtime"]["question"].is_null(),
        last_worker: last.is_some_and(|c| c["chat"] == chat),
    })
}

/// The worker chats the items name in their runtime now, each with its item and the item's
/// status: an item's last worker row with a chat (v2's `lastChat`, which v2's window takes from
/// each snapshot), closed once or not: one opened again (Sürdür, a review sent back) keeps its
/// row's `closed`, and the hub takes up only the ones open now, as v2 looks at the open
/// session. What the hub took up after a restart: its own bindings are gone with it, the
/// runtime files are not.
pub fn bound_chats(home: Option<&Path>, folders: &[String]) -> Vec<(String, Bound, String)> {
    let all = Projects::discover(home, folders);
    let mut out = Vec::new();
    for p in &all.list {
        let runtime_file = all.base.join(&p.id).join("runtime.json");
        let snap = p.snapshot();
        for it in snap["items"].as_array().into_iter().flatten() {
            if it.get("error").is_some_and(|e| !e.is_null()) {
                continue;
            }
            let last = it["runtime"]["chats"]
                .as_array()
                .into_iter()
                .flatten()
                .rfind(|c| c["role"] == "worker");
            let Some(chat) = last
                .and_then(|c| c["chat"].as_str())
                .filter(|c| !c.is_empty())
            else {
                continue;
            };
            let (Some(id), Some(status)) = (it["id"].as_str(), it["status"].as_str()) else {
                continue;
            };
            out.push((
                chat.to_string(),
                Bound::new(p, runtime_file.clone(), id),
                status.to_string(),
            ));
        }
    }
    out
}

/// v2's `userWrote`: the user wrote to the chat themselves since Faustian's last message to it
/// (the item's prompt, a review sent back: those carry a label), or has a message waiting; the
/// chat is theirs.
pub fn user_wrote(c: &ChatNow) -> bool {
    if c.queued.iter().any(Option::is_none) {
        return true;
    }
    c.items
        .iter()
        .rfind(|i| i["kind"] == "user")
        .is_some_and(|i| i.get("label").is_none_or(Value::is_null))
}

/// v2's `keepsOpen`: what keeps a finished item's chat open now, `""` when nothing does.
/// Mid-turn (running, a permission card, starting), a failed or closed agent, a message
/// waiting, an open permission or sign-in card, or a question or choices for the user.
pub fn keeps_open(c: &ChatNow, it: &ItemNow) -> String {
    if c.state != "idle" {
        return c.state.to_string();
    }
    if !c.queued.is_empty() {
        return "queued".into();
    }
    let asks = |i: &Value| {
        (i["kind"] == "permission"
            && i["decision"].is_null()
            && !matches!(i["state"].as_str(), Some("decided" | "cancelled")))
            || (i["kind"] == "signin" && i["state"] == "ask")
    };
    if c.asking || c.items.iter().any(asks) {
        return "asks".into();
    }
    if it.asks {
        return "question".into();
    }
    let last = c.items.iter().rfind(|i| i["kind"] == "agent");
    if last.is_some_and(|i| {
        i["text"]
            .as_str()
            .unwrap_or("")
            .contains("```faustian-choices")
    }) {
        return "choices".into();
    }
    String::new()
}

/// v2's `item.chatClosed`: chat `chat`'s row in item `b`'s runtime says when it was closed
/// (`closed`, ms), and the item's log says so (`chat closed`, `auto: true`).
pub fn closed(home: Option<&Path>, b: &Bound, chat: &str) -> Result<(), HubError> {
    let _one = write::WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let folder = b.folder().to_string_lossy().into_owned();
    let all = Projects::discover(home, &[folder]);
    let p = all
        .list
        .iter()
        .find(|p| same_path(&p.folder, b.folder()))
        .ok_or_else(|| write::bad("no such project"))?;
    let (old, mut runtime) = start::read_runtime(b.runtime_file(), &p.folder);
    let r = start::item_entry(&mut runtime, b.item());
    let row = r
        .get_mut("chats")
        .and_then(Value::as_array_mut)
        .and_then(|l| l.iter_mut().find(|c| c["chat"] == chat))
        .and_then(Value::as_object_mut)
        .ok_or_else(|| write::bad("no such chat on this item"))?;
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    row.insert("closed".into(), json!(now_ms));
    let role = row
        .get("role")
        .and_then(Value::as_str)
        .filter(|r| !r.is_empty())
        .unwrap_or("worker")
        .to_string();
    let nickname = row
        .get("nickname")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    start::save_runtime(b.runtime_file(), old.as_deref(), &runtime)?;
    let mut said = Map::new();
    said.insert("by".into(), json!("user"));
    said.insert("kind".into(), json!("chat closed"));
    said.insert("role".into(), json!(role));
    said.insert("nickname".into(), json!(nickname));
    said.insert("auto".into(), json!(true));
    append_log(&p.dir, b.item(), said)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat<'a>(state: &'a str, items: &'a [Value]) -> ChatNow<'a> {
        ChatNow {
            state,
            items,
            queued: Vec::new(),
            asking: false,
        }
    }

    fn done() -> ItemNow {
        ItemNow {
            status: "done".into(),
            asks: false,
            last_worker: true,
        }
    }

    #[test]
    fn the_chat_is_the_users_once_they_wrote_after_faustian_as_v2_says() {
        let prompt = json!({"kind": "user", "text": "do it", "label": "▣ 3 Title"});
        let agent = json!({"kind": "agent", "text": "done"});
        let mine = json!({"kind": "user", "text": "and also this"});
        let review = json!({"kind": "user", "text": "fix it", "label": "Review → Ada"});
        for (items, wrote) in [
            (vec![prompt.clone(), agent.clone()], false),
            (vec![prompt.clone(), agent.clone(), mine.clone()], true),
            (vec![prompt.clone(), mine.clone(), agent.clone()], true),
            (
                vec![prompt.clone(), mine.clone(), review.clone(), agent.clone()],
                false,
            ),
            (vec![agent.clone()], false),
        ] {
            assert_eq!(user_wrote(&chat("idle", &items)), wrote, "{items:?}");
        }
        let items = [prompt.clone(), agent.clone()];
        let mut c = chat("idle", &items);
        c.queued = vec![Some("Review → Ada")];
        assert!(!user_wrote(&c), "Faustian's own, waiting");
        c.queued.push(None);
        assert!(user_wrote(&c), "the user's own, waiting");
    }

    #[test]
    fn a_finished_chat_waits_for_what_keeps_it_open_in_v2s_order() {
        let agent = json!({"kind": "agent", "text": "done"});
        let ok = [agent.clone()];
        assert_eq!(keeps_open(&chat("idle", &ok), &done()), "");
        for state in ["running", "starting", "permission", "failed"] {
            assert_eq!(keeps_open(&chat(state, &ok), &done()), state);
        }
        let mut c = chat("idle", &ok);
        c.queued = vec![Some("x")];
        assert_eq!(keeps_open(&c, &done()), "queued");
        let mut c = chat("idle", &ok);
        c.asking = true;
        assert_eq!(keeps_open(&c, &done()), "asks");
        for card in [
            json!({"kind": "permission", "decision": null, "state": "open"}),
            json!({"kind": "signin", "state": "ask"}),
        ] {
            let items = [card.clone(), agent.clone()];
            assert_eq!(keeps_open(&chat("idle", &items), &done()), "asks", "{card}");
        }
        for card in [
            json!({"kind": "permission", "decision": "Allow", "state": "decided"}),
            json!({"kind": "permission", "state": "cancelled"}),
            json!({"kind": "signin", "state": "done"}),
        ] {
            let items = [card.clone(), agent.clone()];
            assert_eq!(keeps_open(&chat("idle", &items), &done()), "", "{card}");
        }
        let asks = ItemNow {
            asks: true,
            ..done()
        };
        assert_eq!(keeps_open(&chat("idle", &ok), &asks), "question");
        let choices = [
            json!({"kind": "agent", "text": "Which?\n```faustian-choices\n- a\n```"}),
            json!({"kind": "notice", "text": "x"}),
        ];
        assert_eq!(keeps_open(&chat("idle", &choices), &done()), "choices");
        let later = [choices[0].clone(), agent.clone()];
        assert_eq!(
            keeps_open(&chat("idle", &later), &done()),
            "",
            "only the last agent text"
        );
    }
}
