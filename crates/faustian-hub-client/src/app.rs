//! [`AppHub`]: what `faustian-app` needs from the hub for Ü0 (plan/13, "İlk ürün"), and nothing
//! more: start the real faustiand, list the accounts, start a chat, open it (first page and
//! streamed deltas), send, stop.
//!
//! ```text
//! let app = AppHub::open().await?;                         // ensure_running, may_start
//! let accounts = app.accounts().await?;                    // accounts.list
//! let chat = app.start_chat(&accounts[0].id, folder, None).await?.chat;   // agent.start
//! let mut open = app.open_chat(&chat).await?;              // chat.subscribe: page + chat.delta
//! app.send(&chat, "hello").await?;                         // chat.send, no wait
//! while let Some(item) = open.events.next().await { … }    // the answer, as it streams
//! ```
//!
//! The data root is `FAUSTIAN_HOME`, else `~/.faustian-preview` ([`Root::from_env`]); a root that
//! is, is inside, or contains v2's `~/.faustian` is refused ([`ConnectError::Folder`]), so the
//! preview never writes into the installed app's data. The hub program is `FAUSTIAN_HUBD`, else
//! `faustiand` beside the app ([`crate::HubProgram::from_env`]); never the test stand-in.
//!
//! Op shapes are faustian-proto's (`ChatSendArgs`, `ChatStopArgs`, `ChatPage`, `ChatDelta`).
//! `accounts.list` and `agent.start` have no data type there yet (v2 answered free-form), so
//! [`Account`] and [`StartedChat`] read the fields they need and keep the rest in `raw`.

use crate::client::{ConnectError, HubClient, HubOpts};
use faustian_hub_life::Root;
use faustian_link::{EventStream, LinkError, Subscription};
use faustian_proto::generated::ops::{
    AgentStartArgs, ChatSendArgs, ChatSendData, ChatStopArgs, ChatStopData, ChatSubscribeArgsForm,
};
use faustian_proto::generated::types::ChatPage;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// The name the app gives the hub (`hello.client.name`).
pub const APP_NAME: &str = "faustian-app";

/// v2's data folder in the home folder: never a preview root.
pub const V2_DIR: &str = ".faustian";

/// An agent account (`accounts.list`).
#[derive(Debug, Clone, PartialEq)]
pub struct Account {
    /// What `agent.start {account}` takes.
    pub id: String,
    /// The name the user gave it, when there is one.
    pub label: Option<String>,
    /// The agent tool (`claude`, `codex`, …), when the hub says.
    pub tool: Option<String>,
    /// The whole entry, for fields this crate does not read (group, plan, usage).
    pub raw: Value,
}

/// A chat `agent.start` made.
#[derive(Debug, Clone, PartialEq)]
pub struct StartedChat {
    /// Its key (`window:chat`): what `chat.subscribe` and `chat.send` take.
    pub chat: String,
    pub raw: Value,
}

/// An open chat: its first page, then its deltas (`chat.delta`, resumed by `seq` after a drop;
/// see [`faustian_link::StreamItem`]).
pub struct OpenChat {
    pub page: ChatPage,
    pub events: EventStream,
}

/// The app's hub connection. Cheap to clone.
#[derive(Clone)]
pub struct AppHub {
    hub: HubClient,
}

impl AppHub {
    /// The app's options: the root from the environment (refused when it touches `~/.faustian`),
    /// may start the hub and keeps it ([`HubOpts::keep_hub`]: a hub lost while the app runs is
    /// started again, even one that stopped on purpose; the closing app closes its starter), the
    /// program from the environment.
    pub fn opts() -> Result<HubOpts, ConnectError> {
        let root = Root::from_env().ok_or_else(|| ConnectError::Folder {
            path: PathBuf::new(),
            why: "no data root: neither FAUSTIAN_HOME nor a home folder is known".into(),
        })?;
        let home = faustian_link::discover::home_from_env();
        refuse_v2(root.path(), home.as_deref())?;
        Ok(Self::opts_for(root))
    }

    /// The app's options for `root`: it connects as the app itself (role `ui`: the ops only the
    /// window may call, such as `term.*`, and the app's 32 MB outbound cap), may start the hub
    /// and keeps it.
    ///
    /// A fresh window's key ([`crate::start::UiKey`]) goes to both the starter (a hub it starts
    /// gets it on stdin) and the link (its `auth` proves it): the app is the proven window of the
    /// hubs it started. None is made when the system gives no random bytes; the app then works
    /// as an unproven window.
    pub fn opts_for(root: Root) -> HubOpts {
        let mut o = HubOpts::new(root, APP_NAME).may_start(true).keep_hub(true);
        o.link.role = faustian_proto::Role::Ui;
        let key = crate::start::UiKey::new().ok();
        o.link.ui_key = key.clone();
        o.starter.ui_key = key;
        o
    }

    /// [`AppHub::opts`], then [`AppHub::open_with`].
    pub async fn open() -> Result<AppHub, ConnectError> {
        Self::open_with(Self::opts()?).await
    }

    /// Connects, starting the hub when none answers and `opts.may_start` is set.
    pub async fn open_with(opts: HubOpts) -> Result<AppHub, ConnectError> {
        Ok(AppHub {
            hub: HubClient::connect(opts).await?,
        })
    }

    /// The client underneath (any other op, `welcome`, `link` stats).
    pub fn hub(&self) -> &HubClient {
        &self.hub
    }

    /// Why there is no hub right now (for the window to show), `None` while there is one.
    pub fn no_hub(&self) -> Option<String> {
        self.hub.no_hub()
    }

    /// `accounts.list`.
    pub async fn accounts(&self) -> Result<Vec<Account>, LinkError> {
        let v = self.hub.call_raw("accounts.list", json!({})).await?;
        Ok(accounts_of(&v))
    }

    /// `agent.start {account, folder, prompt?}`.
    pub async fn start_chat(
        &self,
        account: &str,
        folder: &Path,
        prompt: Option<&str>,
    ) -> Result<StartedChat, LinkError> {
        let v = self
            .hub
            .call_raw("agent.start", start_args(account, folder, prompt))
            .await?;
        started_of(v)
    }

    /// `chat.subscribe {chat}`: the last items (the hub's defaults: 50, light) and the chat's
    /// deltas from then on.
    pub async fn open_chat(&self, chat: &str) -> Result<OpenChat, LinkError> {
        self.open_chat_with(chat, None, None).await
    }

    /// `chat.subscribe {chat, tail?, form?}`: `tail` items, `full` (nothing cut) or `light`. A
    /// re-open after a drop sends the same `tail` and `form`.
    pub async fn open_chat_with(
        &self,
        chat: &str,
        tail: Option<u64>,
        form: Option<ChatSubscribeArgsForm>,
    ) -> Result<OpenChat, LinkError> {
        let mut s = Subscription::chat(chat);
        if let Some(t) = tail {
            s = s.arg("tail", t);
        }
        if let Some(f) = form {
            s = s.arg("form", f.as_str());
        }
        let (page, events) = self.hub.subscribe(s).await?;
        let page = serde_json::from_value(page).map_err(|e| bad_answer("chat.subscribe", e))?;
        Ok(OpenChat { page, events })
    }

    /// `chat.send {chat, text}`, without waiting: the answer comes as the chat's deltas.
    pub async fn send(&self, chat: &str, text: &str) -> Result<ChatSendData, LinkError> {
        let args = ChatSendArgs {
            chat: chat.into(),
            text: text.into(),
            wait: None,
            timeout_seconds: None,
            queue: None,
            attachments: None,
        };
        self.hub.call("chat.send", args).await
    }

    /// `chat.stop {chat}`: ends the running turn.
    pub async fn stop(&self, chat: &str) -> Result<ChatStopData, LinkError> {
        self.hub
            .call("chat.stop", ChatStopArgs { chat: chat.into() })
            .await
    }

    /// Closes the connection (the hub keeps running for the next client).
    pub async fn close(&self) {
        self.hub.close().await
    }
}

/// An answer that does not have the shape the op promises (as `Link::call` reports one).
fn bad_answer(op: &str, e: impl std::fmt::Display) -> LinkError {
    LinkError::Protocol {
        hub: 0,
        ours: faustian_proto::PROTOCOL,
        why: format!("{op}: unexpected answer: {e}"),
    }
}

/// `start_chat`'s `agent.start` args: the folder itself (no new worktree), the hub's defaults
/// for the rest.
fn start_args(account: &str, folder: &Path, prompt: Option<&str>) -> Value {
    to_value(&AgentStartArgs {
        account: account.into(),
        folder: folder.to_string_lossy().into_owned(),
        prompt: prompt.map(str::to_string),
        nickname: None,
        model: None,
        effort: None,
        mode: None,
        wait: None,
        timeout_seconds: None,
        session_id: None,
        worktree: None,
        attachments: None,
        team: None,
    })
}

fn to_value<T: serde::Serialize>(v: &T) -> Value {
    serde_json::to_value(v).expect("generated argument types serialise")
}

/// Refuses a root that is, is inside, or contains `<home>/.faustian`. Paths are compared as they
/// are and, where they exist, with links resolved (a `~/preview -> ~/.faustian` link).
pub fn refuse_v2(root: &Path, home: Option<&Path>) -> Result<(), ConnectError> {
    let Some(home) = home else {
        return Ok(());
    };
    let v2 = home.join(V2_DIR);
    let forms = |p: &Path| -> Vec<PathBuf> {
        let mut v = vec![p.to_path_buf()];
        if let Ok(c) = std::fs::canonicalize(p) {
            v.push(c);
        } else if let (Some(parent), Some(name)) = (p.parent(), p.file_name())
            && let Ok(c) = std::fs::canonicalize(parent)
        {
            v.push(c.join(name));
        }
        v
    };
    for r in forms(root) {
        for b in forms(&v2) {
            if r.starts_with(&b) || b.starts_with(&r) {
                return Err(ConnectError::Folder {
                    path: root.to_path_buf(),
                    why: format!(
                        "the preview's data root may not be, be inside or contain {}",
                        v2.display()
                    ),
                });
            }
        }
    }
    Ok(())
}

/// The accounts of an `accounts.list` answer: `{accounts: [...]}` or a bare list. An entry needs
/// an `id` (or, from v2, only a `label`, which `agent.start` also takes).
pub fn accounts_of(v: &Value) -> Vec<Account> {
    let list = v
        .get("accounts")
        .and_then(Value::as_array)
        .or_else(|| v.as_array());
    let s = |e: &Value, k: &str| e.get(k).and_then(Value::as_str).map(str::to_string);
    list.into_iter()
        .flatten()
        .filter_map(|e| {
            let label = s(e, "label");
            let id = s(e, "id").or_else(|| label.clone())?;
            Some(Account {
                id,
                label,
                tool: s(e, "tool"),
                raw: e.clone(),
            })
        })
        .collect()
}

/// The chat of an `agent.start` answer: `chat` (or `key`) as a string.
pub fn started_of(v: Value) -> Result<StartedChat, LinkError> {
    let chat = ["chat", "key"]
        .iter()
        .find_map(|k| v.get(*k).and_then(Value::as_str))
        .map(str::to_string)
        .ok_or_else(|| bad_answer("agent.start", "no chat key"))?;
    Ok(StartedChat { chat, raw: v })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The app connects as the app (`ui`), so the hub lets it reach terminals (fpbz85).
    #[test]
    fn the_app_connects_as_the_app() {
        let dir = tempfile::tempdir().unwrap();
        let o = AppHub::opts_for(Root::from_flag(dir.path().join("h")));
        assert_eq!(o.link.role, faustian_proto::Role::Ui);
        assert_eq!(o.link.name, APP_NAME);
        assert!(o.may_start && o.keep_hub);
        // Its window's key: the same one to the hub it starts and in its own auth, and a fresh
        // one for each app.
        let key = o.link.ui_key.clone().expect("a window's key");
        assert_eq!(o.starter.ui_key.as_ref(), Some(&key));
        let other = AppHub::opts_for(Root::from_flag(dir.path().join("h")));
        assert_ne!(other.link.ui_key, Some(key));
    }

    #[test]
    fn the_v2_folder_is_never_a_preview_root() {
        let home = tempfile::tempdir().unwrap();
        let h = home.path();
        std::fs::create_dir(h.join(".faustian")).unwrap();
        for bad in [
            h.join(".faustian"),
            h.join(".faustian/sub"),
            h.to_path_buf(),
        ] {
            assert!(
                matches!(refuse_v2(&bad, Some(h)), Err(ConnectError::Folder { .. })),
                "{} was let through",
                bad.display()
            );
        }
        for good in [h.join(".faustian-preview"), h.join(".faustianx")] {
            refuse_v2(&good, Some(h)).unwrap();
        }
        refuse_v2(&h.join(".faustian"), None).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_the_v2_folder_is_refused() {
        let home = tempfile::tempdir().unwrap();
        let h = home.path();
        std::fs::create_dir(h.join(".faustian")).unwrap();
        std::os::unix::fs::symlink(h.join(".faustian"), h.join("preview")).unwrap();
        assert!(refuse_v2(&h.join("preview"), Some(h)).is_err());
        assert!(refuse_v2(&h.join("preview/run"), Some(h)).is_err());
    }

    /// The app's start sends no attachments, nor a worktree, nor the team: the folder itself,
    /// the text alone.
    #[test]
    fn a_chat_started_from_the_app_works_in_the_folder_itself() {
        assert_eq!(
            start_args("claude", Path::new("/w"), Some("hi")),
            json!({"account": "claude", "folder": "/w", "prompt": "hi"})
        );
        assert_eq!(
            start_args("claude", Path::new("/w"), None),
            json!({"account": "claude", "folder": "/w"})
        );
        let args = start_args("claude", Path::new("/w"), Some("hi"));
        for k in ["attachments", "worktree", "team"] {
            assert!(args.get(k).is_none(), "{k}");
        }
    }

    #[test]
    fn accounts_and_started_chats_are_read_loosely() {
        let a = accounts_of(&json!({"accounts": [
            {"id": "a1", "label": "Work", "tool": "claude", "group": "g"},
            {"label": "only-label"},
            {"tool": "nameless"},
        ]}));
        assert_eq!(a.len(), 2);
        assert_eq!(
            (
                a[0].id.as_str(),
                a[0].label.as_deref(),
                a[0].tool.as_deref()
            ),
            ("a1", Some("Work"), Some("claude"))
        );
        assert_eq!(a[0].raw["group"], "g");
        assert_eq!(a[1].id, "only-label");
        assert_eq!(accounts_of(&json!([{"id": "b"}]))[0].id, "b");
        assert!(accounts_of(&json!({"other": 1})).is_empty());

        assert_eq!(started_of(json!({"chat": "w:c"})).unwrap().chat, "w:c");
        assert_eq!(started_of(json!({"key": "w:k"})).unwrap().chat, "w:k");
        assert!(started_of(json!({"ok": true})).is_err());
    }
}
