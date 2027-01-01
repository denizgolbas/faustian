//! What a hub stopped mid-work keeps (5bzzdj, yhlmru): its agents streaming when the hub is told
//! to stop (a SIGTERM, the end of the user's session), the chats on disk are whole and hold what
//! the agents had said by then. A hub's chats are written as they change only now and then
//! ([`SAVE_TICK_MS`] makes that never in these tests), so what is there was written on the way
//! out: the stop's own save, through a temporary file and a rename (`store.rs`).
#![allow(dead_code)]

use faustian_hub_client::{HubClient, HubOpts};
use faustian_hub_life::Root;
use serde_json::{Value, json};

/// For the hub of a test of this: chats are written as they change only every 10 minutes, so
/// what is on disk once it stopped is what its stop wrote (`FAUSTIAN_SAVE_TICK_MS`).
pub const SAVE_TICK_MS: &str = "600000";

/// The last of the stand-in agent's numbered lines ("slow line <n>") on `chat`'s page now; 0 when
/// none yet.
pub async fn last_line(c: &HubClient, chat: &str) -> u64 {
    let page: Value = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 5}))
        .await
        .unwrap();
    last_in(&page.to_string())
}

fn last_in(text: &str) -> u64 {
    text.split("slow line ")
        .skip(1)
        .filter_map(|rest| {
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().ok()
        })
        .max()
        .unwrap_or(0)
}

/// How many lines each agent says before the stop ([`said_lines`]): past the first, which is
/// written as the answer begins, so the rest is on disk only if the stop wrote it.
pub const LINES: u64 = 10;

/// Waits (at most 15 s) until each of `chats` has its agent's [`LINES`] lines; then the last line
/// each had, one per chat, for [`kept`].
pub async fn said_lines(c: &HubClient, chats: &[String]) -> Vec<u64> {
    let mut look = tokio::time::interval(std::time::Duration::from_millis(50));
    tokio::time::timeout(std::time::Duration::from_secs(15), async {
        loop {
            let mut seen = Vec::new();
            for chat in chats {
                seen.push(last_line(c, chat).await);
            }
            if seen.iter().all(|n| *n >= LINES) {
                return seen;
            }
            look.tick().await;
        }
    })
    .await
    .expect("the agents say their lines")
}

/// The hub at `root` stopped: no temporary file is left among its chats, and a hub started again
/// there (`opts`) has each of `chats` whole, with the lines its agent had said before the stop
/// (`seen`: [`last_line`] then, one per chat). `round` names the test's round in what fails.
pub async fn kept(root: &Root, opts: HubOpts, chats: &[String], seen: &[u64], round: &str) {
    let dir = root.path().join("chats");
    let left: Vec<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{round}: {}: {e}", dir.display()))
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".tmp"))
        .collect();
    assert!(left.is_empty(), "{round}: left half written: {left:?}");

    assert!(
        seen.iter().all(|n| *n >= LINES),
        "{round}: {seen:?}, fewer than {LINES} lines seen before the stop"
    );
    let c = HubClient::connect(opts).await.unwrap();
    let listed = c
        .call_raw("chats.list", json!({}))
        .await
        .unwrap()
        .to_string();
    for (chat, seen) in chats.iter().zip(seen) {
        assert!(listed.contains(chat.as_str()), "{round}: {chat} not loaded");
        let now = last_line(&c, chat).await;
        assert!(
            now >= *seen,
            "{round}: {chat} kept its lines to {now}, its agent had said {seen} before the stop"
        );
    }
    c.call_raw("hub.stop", json!({})).await.unwrap();
}

#[test]
fn the_last_line_is_the_highest_number_said() {
    assert_eq!(last_in("nothing"), 0);
    assert_eq!(
        last_in(r#"{"text":"slow line 1\nslow line 2\nslow line 13\n"}"#),
        13
    );
}
