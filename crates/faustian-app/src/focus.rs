//! Keyboard focus between the native top bar and the island under it (h5mf9j; plan/03 §4.6).
//!
//! The rule itself is `s1_focus::handover::Handover`, as measured in the UI-S1.7 spike; this
//! module gives it the app's ring and key table and names the app's stops. It has no GUI in
//! it: the window (`src/window.rs`) feeds it keys, the island's `focus.*` and `key.*`
//! messages and clicks, and carries out the effects it returns.
//!
//! The ring: region `bar` holds the top bar's stops, the title first and then one per
//! "start a chat with this account" button while no chat is open; region `pane` is the
//! island (the shell page, then the chat). Tab and Shift+Tab walk the stops, F6 and Shift+F6
//! the regions; Escape in the shell page goes back to the title. In the chat page Escape is
//! the chat's own key (it stops a running agent), so it never leaves the island.
//!
//! The key table is data (`s1_focus::keymap`): `klavye`, the one in force (plan/13, D-G).

use s1_bridge::{envelope::Envelope, origin::Platform};
use s1_focus::{
    chord::Chord,
    handover::{Effect, Handover, Owner, Region, Ring, Stop},
    keymap::{DEFAULT, KeyTable},
    msg::{self, Entry},
};
use serde_json::json;

/// The page side of the handover (`s1-focus`'s `focus.js`, unchanged): an island page that
/// takes part in the window's Tab order serves it as a file and loads it after `/bridge.js`.
pub const PAGE_JS: &[u8] = s1_focus::assets::FOCUS_JS;

/// The script that starts [`PAGE_JS`] in a page, to serve as a file after it (the island CSP
/// allows no inline script). `composer` is the selector of the element `focus.enter
/// {composer}` goes to, if the page has one. `escape_leaves` false is for a page that uses
/// Escape itself (the chat stops a running agent with it): Escape then never leaves the
/// island. The reserved chords come afterwards, with `key.reserved`.
pub fn start_js(composer: Option<&str>, escape_leaves: bool) -> String {
    let mark = match composer {
        Some(selector) => format!(
            "  const composer = document.querySelector({});\n  if (composer) composer.setAttribute(\"data-composer\", \"\");\n",
            json!(selector).to_string().replace('<', "\\u003c")
        ),
        None => String::new(),
    };
    format!(
        "\"use strict\";\n(() => {{\n{mark}  window.faustianFocus.start({{ reserved: [] }}, {{ escape: {escape_leaves} }});\n}})();\n"
    )
}

/// What the app does today for an action of the key table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppAction {
    /// Stop the open chat's running turn.
    StopTurn,
    /// Close the window; the app ends with its last window.
    CloseWindow,
    /// Put focus in the chat's composer.
    FocusComposer,
}

/// The app's answer to an action id of the key table; `None` for the actions it has nothing
/// for yet (they are still reported as an `action` event line). The chords come from the
/// table (`s1-focus/keys/`), not from here: in `klavye` these are ⌘. (`agent.stop`), ⌘W
/// (`pane.close`) and ⌘Q (`app.quit`); `chat.focusComposer` has no chord there (F6 into a
/// chat lands in its composer instead), `plan03` binds it to ⌘J.
///
/// With one window and one pane, closing the pane and quitting are both "close the window".
pub fn app_action(id: &str) -> Option<AppAction> {
    match id {
        "agent.stop" => Some(AppAction::StopTurn),
        "pane.close" | "app.quit" => Some(AppAction::CloseWindow),
        "chat.focusComposer" => Some(AppAction::FocusComposer),
        _ => None,
    }
}

/// The top bar's first stop, always there: the window's title.
pub const TITLE: &str = "title";

/// The stop of the button that starts a chat with `account`.
pub fn account_stop(account: &str) -> String {
    format!("account:{account}")
}

/// The account a stop's button starts a chat with, if it is such a stop.
pub fn stop_account(stop: &str) -> Option<&str> {
    stop.strip_prefix("account:")
}

fn ring(accounts: &[String]) -> Ring {
    let mut bar = vec![Stop::Native(TITLE.into())];
    bar.extend(accounts.iter().map(|a| Stop::Native(account_stop(a))));
    Ring::new(
        vec![
            Region {
                name: "bar".into(),
                stops: bar,
            },
            Region {
                name: "pane".into(),
                stops: vec![Stop::Island],
            },
        ],
        TITLE,
    )
    .expect("the app's ring has the title and the island")
}

pub struct Focus {
    handover: Handover,
    accounts: Vec<String>,
}

impl Focus {
    /// Starts with the title as owner and no account button.
    pub fn new(platform: Platform) -> Self {
        let table = KeyTable::builtin(DEFAULT).expect("the default key table is built in");
        Self {
            handover: Handover::new(ring(&[]), table, platform),
            accounts: Vec::new(),
        }
    }

    /// The top bar's stops in Tab order.
    pub fn stops(&self) -> Vec<String> {
        self.handover.ring().natives().map(str::to_string).collect()
    }

    pub fn owner(&self) -> &Owner {
        self.handover.owner()
    }

    /// The chords the app keeps while the island has the keyboard (the key table's).
    pub fn reserved(&self) -> Vec<String> {
        self.handover.reserved()
    }

    /// The effect that puts focus where the window starts: the title.
    pub fn start(&self) -> Vec<Effect> {
        self.handover.start()
    }

    /// The account buttons the top bar shows now (none while a chat is open). Deduplicated,
    /// in the given order.
    pub fn set_accounts(&mut self, accounts: &[String]) -> Vec<Effect> {
        let mut unique: Vec<String> = Vec::new();
        for a in accounts {
            if !unique.contains(a) {
                unique.push(a.clone());
            }
        }
        if unique == self.accounts {
            return vec![];
        }
        self.accounts = unique;
        self.handover.set_ring(ring(&self.accounts))
    }

    /// A key GPUI dispatched in the window.
    pub fn key(&mut self, chord: &Chord) -> Vec<Effect> {
        self.handover.native_key(chord)
    }

    /// A message from the island; only `focus.*` and `key.*` are looked at.
    pub fn page(&mut self, env: &Envelope) -> Vec<Effect> {
        self.handover.page(env)
    }

    /// A click focused this native stop.
    pub fn native_focused(&mut self, stop: &str) -> Vec<Effect> {
        self.handover.native_focused(stop)
    }

    /// The island shows a new page (the shell at start, a chat later): what its old page said
    /// about focus is gone.
    pub fn page_changed(&mut self) -> Vec<Effect> {
        self.handover.page_loaded()
    }

    /// The island's page is ready: what to post to it and what to do. Every page gets the
    /// reserved chords (`key.reserved`); a chat page also gets the keyboard, in its composer.
    pub fn page_ready(&mut self, chat: bool) -> (Envelope, Vec<Effect>) {
        let reserved = Envelope::event(
            msg::RESERVED,
            Some(json!({ "chords": self.handover.reserved() })),
        );
        let effects = if chat {
            self.handover.focus_island(Entry::Composer)
        } else {
            vec![]
        };
        (reserved, effects)
    }

    /// The keyboard to the island's composer ([`AppAction::FocusComposer`]).
    pub fn focus_composer(&mut self) -> Vec<Effect> {
        self.handover.focus_island(Entry::Composer)
    }

    /// The envelope that tells the page where to put focus, for [`Effect::FocusIsland`].
    pub fn enter(entry: Entry) -> Envelope {
        Envelope::event(msg::ENTER, Some(json!({ "entry": entry })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(f: &mut Focus, chord: &str) -> Vec<Effect> {
        f.key(&Chord::parse(chord).unwrap())
    }

    fn native(stop: &str) -> Vec<Effect> {
        vec![Effect::FocusNative { stop: stop.into() }]
    }

    fn island(entry: Entry) -> Vec<Effect> {
        vec![Effect::FocusIsland { entry }]
    }

    fn page(f: &mut Focus, t: &str, b: serde_json::Value) -> Vec<Effect> {
        f.page(&Envelope::event(t, Some(b)))
    }

    #[test]
    fn tab_and_f6_go_between_the_top_bar_and_the_island() {
        let mut f = Focus::new(Platform::Mac);
        assert_eq!(f.start(), native(TITLE));
        assert_eq!(f.stops(), [TITLE]);
        assert_eq!(key(&mut f, "tab"), island(Entry::First));
        assert_eq!(
            page(&mut f, msg::LEAVE, json!({"dir": "next"})),
            native(TITLE)
        );
        assert_eq!(key(&mut f, "shift-tab"), island(Entry::Last));
        assert_eq!(
            page(&mut f, msg::LEAVE, json!({"dir": "prev"})),
            native(TITLE)
        );
        // F6 from the bar: the island, focus where it was; F6 in the island (the page sends
        // the reserved chord back, or GPUI takes it first): the bar again.
        assert_eq!(
            key(&mut f, "f6")[1],
            Effect::FocusIsland {
                entry: Entry::Restore
            }
        );
        assert_eq!(
            page(&mut f, msg::CHORD, json!({"chord": "f6"}))[1],
            Effect::FocusNative { stop: TITLE.into() }
        );
        key(&mut f, "f6");
        assert_eq!(
            key(&mut f, "f6")[1],
            Effect::FocusNative { stop: TITLE.into() }
        );
    }

    #[test]
    fn the_start_script_marks_the_composer_and_says_who_owns_escape() {
        let chat = start_js(Some("#input"), false);
        assert!(chat.starts_with("\"use strict\";"));
        assert!(chat.contains(r##"document.querySelector("#input")"##));
        assert!(chat.contains("{ escape: false }"));
        let shell = start_js(None, true);
        assert!(!shell.contains("querySelector"));
        assert!(shell.contains("{ escape: true }"));
        // A selector cannot end the script or a string.
        let odd = start_js(Some("a[title=\"</script>\"]"), true);
        assert!(!odd.contains("</script>"));
        assert!(
            std::str::from_utf8(PAGE_JS)
                .unwrap()
                .contains("faustianFocus")
        );
    }

    /// The app's shortcuts are the key table's: each chord below is looked up in the table in
    /// force, and the action it names is one the app answers.
    #[test]
    fn the_key_tables_chords_reach_the_apps_actions() {
        let mut f = Focus::new(Platform::Mac);
        let action = |effects: &[Effect]| match effects.first() {
            Some(Effect::Run { action, .. }) => app_action(action),
            _ => None,
        };
        assert_eq!(action(&key(&mut f, "cmd-.")), Some(AppAction::StopTurn));
        assert_eq!(action(&key(&mut f, "cmd-w")), Some(AppAction::CloseWindow));
        assert_eq!(action(&key(&mut f, "cmd-q")), Some(AppAction::CloseWindow));
        // Bound in the table, nothing in the app yet; and not bound at all.
        assert_eq!(action(&key(&mut f, "cmd-n")), None);
        assert_eq!(key(&mut f, "cmd-b"), vec![]);
        // From the island they come as `key.chord` (or through GPUI's hook): the same actions.
        f.page_ready(true);
        assert_eq!(
            action(&page(&mut f, msg::CHORD, json!({"chord": "cmd-."}))),
            Some(AppAction::StopTurn)
        );
        assert_eq!(action(&key(&mut f, "cmd-w")), Some(AppAction::CloseWindow));
        assert_eq!(
            app_action("chat.focusComposer"),
            Some(AppAction::FocusComposer)
        );
        assert_eq!(f.native_focused(TITLE), native(TITLE));
        assert_eq!(f.focus_composer(), island(Entry::Composer));
    }

    #[test]
    fn account_buttons_are_stops_while_no_chat_is_open() {
        let mut f = Focus::new(Platform::Mac);
        let ids = [
            "claude".to_string(),
            "work".to_string(),
            "claude".to_string(),
        ];
        assert_eq!(f.set_accounts(&ids), vec![]);
        assert_eq!(f.stops(), [TITLE, "account:claude", "account:work"]);
        assert_eq!(key(&mut f, "tab"), native("account:claude"));
        assert_eq!(stop_account("account:claude"), Some("claude"));
        assert_eq!(stop_account(TITLE), None);
        assert_eq!(key(&mut f, "tab"), native("account:work"));
        assert_eq!(f.set_accounts(&ids), vec![]);
        // A chat opens: the buttons go; the stop that had focus is gone, the title takes it.
        assert_eq!(f.set_accounts(&[]), native(TITLE));
        assert_eq!(f.stops(), [TITLE]);
    }

    #[test]
    fn a_chat_page_gets_the_reserved_chords_and_the_keyboard_in_its_composer() {
        let mut f = Focus::new(Platform::Mac);
        let (reserved, effects) = f.page_ready(false);
        assert_eq!(reserved.t, "key.reserved");
        let chords = reserved.b.unwrap()["chords"].clone();
        assert!(chords.as_array().unwrap().iter().any(|c| c == "cmd-k"));
        assert!(chords.as_array().unwrap().iter().any(|c| c == "f6"));
        // The shell page takes no focus on its own.
        assert_eq!(effects, vec![]);
        assert_eq!(*f.owner(), Owner::Native(TITLE.into()));
        let (_, effects) = f.page_ready(true);
        assert_eq!(effects, island(Entry::Composer));
        assert_eq!(*f.owner(), Owner::Island);
        assert_eq!(
            Focus::enter(Entry::Composer).to_json(),
            r#"{"v":1,"t":"focus.enter","b":{"entry":"composer"}}"#
        );
        // A new page while the island has the keyboard: it is told to take focus again.
        assert_eq!(f.page_changed(), island(Entry::Restore));
        // A click on the title takes the keyboard back.
        assert_eq!(f.native_focused(TITLE), native(TITLE));
    }
}
