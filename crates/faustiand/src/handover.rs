//! A chat handed over (`chat.handover`) closes by itself once the new chat is at work, as v2's
//! `handover.js`. That is: the new chat's first turn ended well, or it is under way with a tool
//! call or a permission question. The old chat goes to the history, so the list keeps one chat
//! for the work.
//!
//! It is not closed:
//! - while the new chat has not shown it works;
//! - while the old one still has something for the user: a turn running, a message queued, its
//!   subagents at work. It is closed once that ends;
//! - when the new chat did not get going (it failed, its first turn was stopped or failed, it
//!   was closed or deleted): the old chat stays and says so;
//! - when the user wrote to the old chat after the handover: it stays.

use crate::chats::Chat;
use std::time::Duration;

/// Kept a moment after the last change, so the last words are seen before the chat goes.
pub const CLOSE_AFTER: Duration = Duration::from_millis(1500);

/// Where the new chat stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// It has shown it works.
    Started,
    /// Not yet.
    Waiting,
    /// It did not get going.
    Failed,
}

/// What to do with the old chat now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Nothing yet: look again later.
    Wait,
    /// It may close (once it has been so for [`CLOSE_AFTER`]).
    Close,
    /// It stays, and is no longer to close: the new chat did not get going (it says so).
    Failed,
    /// It stays, and is no longer to close: the user wrote to it.
    Kept,
}

/// Where the new chat stands (`None`: deleted).
pub fn next_state(next: Option<&Chat>) -> Next {
    let Some(next) = next else {
        return Next::Failed;
    };
    if next.closed || next.state == "failed" {
        return Next::Failed;
    }
    if next.state == "starting" {
        return Next::Waiting;
    }
    let Some(first) = next.items.iter().position(|i| i["kind"] == "user") else {
        return Next::Waiting;
    };
    match next.state.as_str() {
        "permission" => Next::Started,
        "running" => {
            let tool = next.items[first + 1..]
                .iter()
                .any(|i| i["kind"] == "tool" || i["kind"] == "permission");
            if tool { Next::Started } else { Next::Waiting }
        }
        // Idle: its first turn is over; how it ended says.
        _ => match next.stop {
            None => Next::Waiting,
            Some("done") => Next::Started,
            Some(_) => Next::Failed,
        },
    }
}

/// What to do with `old`, handed over to `next` when it had `seen` items.
pub fn step(old: &Chat, seen: usize, next: Option<&Chat>) -> Step {
    if old.closed {
        return Step::Kept;
    }
    let wrote = old
        .items
        .iter()
        .skip(seen)
        .any(|i| i["kind"] == "user" && i.get("label").is_none());
    let n = next_state(next);
    if n == Next::Failed {
        return Step::Failed;
    }
    if wrote {
        return Step::Kept;
    }
    let busy = !matches!(old.state.as_str(), "idle" | "failed")
        || !old.queued.is_empty()
        || old.subagents > 0;
    if n == Next::Waiting || busy {
        return Step::Wait;
    }
    Step::Close
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn chat(state: &str) -> Chat {
        let mut c = Chat::new("hub:9".into(), "C".into(), "a".into(), "/w".into(), 1);
        c.state = state.into();
        c
    }

    #[test]
    fn the_new_chat_has_started_once_its_first_turn_ended_well_or_works() {
        assert_eq!(next_state(None), Next::Failed, "deleted");
        assert_eq!(next_state(Some(&chat("starting"))), Next::Waiting);
        assert_eq!(next_state(Some(&chat("failed"))), Next::Failed);
        let mut closed = chat("idle");
        closed.closed = true;
        assert_eq!(next_state(Some(&closed)), Next::Failed);

        let mut c = chat("running");
        c.add("user", "the handover");
        assert_eq!(next_state(Some(&c)), Next::Waiting, "writing, no tool yet");
        let obj = |v: serde_json::Value| v.as_object().unwrap().clone();
        c.add_item(obj(json!({"kind": "tool", "status": "in_progress"})));
        assert_eq!(next_state(Some(&c)), Next::Started, "at work with a tool");
        c.state = "permission".into();
        assert_eq!(next_state(Some(&c)), Next::Started);

        let mut idle = chat("idle");
        idle.add("user", "the handover");
        assert_eq!(next_state(Some(&idle)), Next::Waiting);
        idle.stop = Some("done");
        assert_eq!(next_state(Some(&idle)), Next::Started);
        for bad in ["interrupted", "limit"] {
            idle.stop = Some(bad);
            assert_eq!(next_state(Some(&idle)), Next::Failed, "{bad}");
        }
    }

    #[test]
    fn the_old_chat_closes_only_when_nothing_of_it_waits() {
        let mut next = chat("idle");
        next.add("user", "the handover");
        next.stop = Some("done");
        let mut old = chat("idle");
        old.add("user", "fix it");
        let seen = old.items.len();
        assert_eq!(step(&old, seen, Some(&next)), Step::Close);

        // Its own turn still running, a message queued, subagents at work: later.
        old.state = "running".into();
        assert_eq!(step(&old, seen, Some(&next)), Step::Wait);
        old.state = "idle".into();
        old.queued = vec!["more".into()];
        assert_eq!(step(&old, seen, Some(&next)), Step::Wait);
        old.queued.clear();
        old.subagents = 1;
        assert_eq!(step(&old, seen, Some(&next)), Step::Wait);
        old.subagents = 0;

        // The new chat not at work yet; failed.
        next.stop = None;
        assert_eq!(step(&old, seen, Some(&next)), Step::Wait);
        next.state = "failed".into();
        assert_eq!(step(&old, seen, Some(&next)), Step::Failed);
        assert_eq!(step(&old, seen, None), Step::Failed);
        next.state = "idle".into();
        next.stop = Some("done");

        // A message of another agent's is not the user's; the user's keeps it.
        let obj = |v: serde_json::Value| v.as_object().unwrap().clone();
        old.add_item(obj(
            json!({"kind": "user", "text": "hi", "label": "Chat 3"}),
        ));
        assert_eq!(step(&old, seen, Some(&next)), Step::Close);
        old.add("user", "wait, one more thing");
        assert_eq!(step(&old, seen, Some(&next)), Step::Kept);

        let mut gone = chat("idle");
        gone.closed = true;
        assert_eq!(step(&gone, 0, Some(&next)), Step::Kept, "closed by hand");
    }
}
