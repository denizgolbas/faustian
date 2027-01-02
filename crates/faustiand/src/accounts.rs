//! The accounts' own words: `<root>/accounts.json`, the file Faustian 2 keeps its account cards
//! in (an array of `{id, tool, label, directory, isDefault, color, group?, defaultModel?,
//! defaultEffort?}`, `migrate/v2-files.toml` row `accounts`), read as it is. An account is still
//! a folder in `<root>/accounts` ([`faustian_agent::list_accounts`]); its entry in the file only
//! says how it is shown: its name (`label`), colour, group and the model and effort its new
//! chats start on. The file's `directory` is not followed (the folder is the one in the root),
//! and an entry with no folder is left out (v2's own sign-in of a tool, `codex-default` at
//! `~/.codex`, say), except a tool's with one sign-in for the whole computer (Antigravity), which
//! has none.
//!
//! A missing, unreadable or malformed file is no entry; one entry's bad field is left out alone.
//!
//! `accounts.add` ([`add`]) writes a card of any of v2's seven tools as v2 does (`extension.js`
//! `addAccount`): the id is the tool and the name made a folder name (`claude-is-hesabi` for "İş
//! Hesabı", `codex-work`), the colour the tool's own when no card has it, else the first of v2's
//! further ones no card has, the file 0600 through a temporary file and a rename, every other
//! card kept as it was. A file that is there but cannot be read as a list is not written over.
//! Unlike v2, nothing of the user's own folder of the tool (its settings and skills) is linked
//! into the new one: the hub does not touch the home's `~/.claude` or `~/.codex`. A tool with one
//! sign-in for the whole computer (Antigravity) has one card, `<tool>-default`, as v2's own
//! (`defaultAccount`): `isDefault`, its `directory` the tool's folder in the home, and no folder
//! of its own. Whether the tool's program is there is not asked: its sign-in says so.
//!
//! `accounts.update` ([`update`]) changes a card's name, colour, group or default model as v2's
//! accounts page does, every other field as it was, whatever tool it is of (a tool Faustian does
//! not know is not its card).
//!
//! `accounts.remove` ([`remove`]) takes an account away as v2's Kaldır does: its folder goes to a
//! trash, then its card. v2 put the folder in the system's trash; here it is moved to the data
//! root's own `trash/accounts/<id>-<when>` (its sign-in and Claude Code's transcripts of that
//! account are in it), from where it can be put back, and nothing empties it. Only
//! `<root>/accounts/<id>`: an id that is not a plain folder name is refused, and a link there
//! moves as the link, never what it names. A card with no folder here (Antigravity's, or v2's
//! own sign-in of a tool elsewhere) goes alone: nothing outside the root is moved.
//!
//! Only these write the file: listing the accounts reads it and never writes it, not even a
//! colour a card has not got (v2 wrote one in when it loaded the cards).

use serde_json::{Value, json};
use std::io;
use std::path::Path;
use std::sync::Mutex;

/// The file, in the data root.
pub const FILE: &str = "accounts.json";

/// The largest file read, in bytes (v2's holds a few cards; a bigger one is not its file).
const FILE_MAX: u64 = 1 << 20;

/// A name or group at most, in characters (as v2's `accountgroups.js` keeps a group).
const NAME_MAX: usize = 40;

/// A default model's or effort's id at most, in characters.
const ID_MAX: usize = 100;

/// The colours v2 gives further cards, after the tool's own ([`faustian_agent::Tool::color`])
/// is taken (`extension.js` `ACCOUNT_COLORS`).
const FURTHER_COLOURS: [&str; 8] = [
    "#e5b93c", "#e06c9f", "#3fbfbf", "#a3c94a", "#c98b5e", "#7f8cf5", "#d95f5f", "#5fb0d9",
];

/// One `accounts.add`, `accounts.update` or `accounts.remove` at a time writes the file.
static WRITING: Mutex<()> = Mutex::new(());

/// The entries of `<root>/accounts.json`, as v2 wrote them; none when it is not there or not a
/// list.
pub fn entries(root: &Path) -> Vec<Value> {
    read(root).unwrap_or_default()
}

/// The file's entries: none when it is not there; `Err` when it is there but is not a list one
/// can read (too big, not JSON, not an array), so it is not written over.
fn read(root: &Path) -> Result<Vec<Value>, ()> {
    let path = root.join(FILE);
    let meta = match std::fs::metadata(&path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(_) => return Err(()),
    };
    if !meta.is_file() || meta.len() > FILE_MAX {
        return Err(());
    }
    std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v.as_array().cloned())
        .ok_or(())
}

/// A name made a folder name, exactly as v2's `slug` makes it (so a name gives the same id in
/// both): `ç ğ ı ö ş ü İ` as their plain letters, then lower case, every run of other characters
/// one `-`, none at the ends; `account` when nothing is left. (v2 maps only those: a capital `Ç`
/// lowers to `ç`, which is then one of the others.)
pub fn slug(text: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    let plain = text.chars().map(|c| match c {
        'ç' => 'c',
        'ğ' => 'g',
        'ı' | 'İ' => 'i',
        'ö' => 'o',
        'ş' => 's',
        'ü' => 'u',
        c => c,
    });
    for c in plain.flat_map(char::to_lowercase) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if dash && !out.is_empty() {
                out.push('-');
            }
            dash = false;
            out.push(c);
        } else {
            dash = true;
        }
    }
    if out.is_empty() {
        "account".into()
    } else {
        out
    }
}

/// Why `accounts.add` did not add.
#[derive(Debug)]
pub enum AddError {
    /// The name is empty once trimmed.
    NoName,
    /// A card or a folder has the id already.
    Taken(String),
    /// `accounts.json` is there but is not a list one can read.
    Unreadable,
    Io(io::Error),
}

/// Adds an account of `tool` named `label` (trimmed, one line, at most 40 characters): its card
/// at the end of `<root>/accounts.json`, then its folder `<root>/accounts/<id>` (0700). A tool
/// with one sign-in for the whole computer gets its one card, `<tool>-default`, and no folder;
/// `home` is the user's home, its card's `directory` being the tool's folder there. Returns its
/// id.
pub fn add(
    root: &Path,
    tool: &faustian_agent::Tool,
    label: &str,
    home: Option<&Path>,
) -> Result<String, AddError> {
    let label = clean(&json!(label), NAME_MAX).ok_or(AddError::NoName)?;
    let single = tool.single();
    let id = if single {
        format!("{}-default", tool.id)
    } else {
        format!("{}-{}", tool.id, slug(&label))
    };
    let _one = WRITING.lock().unwrap_or_else(|p| p.into_inner());
    let mut cards = read(root).map_err(|()| AddError::Unreadable)?;
    let dir = root.join("accounts").join(&id);
    // One card of a tool with a single sign-in: the computer has one.
    let its_one = |c: &Value| single && c["tool"].as_str() == Some(tool.id);
    if dir.symlink_metadata().is_ok()
        || cards
            .iter()
            .any(|c| c["id"].as_str() == Some(&id) || its_one(c))
    {
        return Err(AddError::Taken(id));
    }
    let directory = if single {
        tool.home.zip(home).map(|(h, home)| home.join(h))
    } else {
        Some(dir.clone())
    };
    cards.push(card(
        &id,
        tool,
        &label,
        directory.as_deref(),
        single,
        &cards,
    ));
    let body = serde_json::to_vec_pretty(&cards).map_err(|e| AddError::Io(e.into()))?;
    write(root, &body).map_err(AddError::Io)?;
    if !single {
        faustian_hub_life::paths::ensure_private_dir(&root.join("accounts"))
            .map_err(AddError::Io)?;
        faustian_hub_life::paths::ensure_private_dir(&dir).map_err(AddError::Io)?;
    }
    Ok(id)
}

/// A new card of `tool` as v2 writes one, in v2's colour for it (`loadAccounts`): the tool's own
/// when none of `cards` has it, else the first of v2's further colours none has, else the tool's.
fn card(
    id: &str,
    tool: &faustian_agent::Tool,
    label: &str,
    directory: Option<&Path>,
    is_default: bool,
    cards: &[Value],
) -> Value {
    let taken: Vec<String> = cards
        .iter()
        .filter_map(|c| c["color"].as_str().map(str::to_ascii_lowercase))
        .collect();
    let free = |c: &&str| !taken.iter().any(|t| t == c);
    let colour = std::iter::once(tool.color)
        .chain(FURTHER_COLOURS)
        .find(|c| free(c))
        .unwrap_or(tool.color);
    let mut card = json!({"id": id, "tool": tool.id, "label": label});
    if let Some(d) = directory {
        card["directory"] = json!(d.to_string_lossy());
    }
    card["isDefault"] = json!(is_default);
    card["color"] = json!(colour);
    card
}

/// Whether `card` is one this Faustian can change and remove: of a tool it knows, or of none
/// (v2's earliest cards, Claude's).
fn known_tool(card: &Value) -> bool {
    card["tool"].is_null()
        || card["tool"]
            .as_str()
            .and_then(faustian_agent::tool)
            .is_some()
}

/// What `accounts.update` changes: each one given. An empty group or model takes it away.
#[derive(Debug, Default)]
pub struct Change<'a> {
    pub label: Option<&'a str>,
    pub color: Option<&'a str>,
    pub group: Option<&'a str>,
    pub default_model: Option<&'a str>,
}

/// Why `accounts.update` did not change.
#[derive(Debug)]
pub enum UpdateError {
    /// Not a plain folder name.
    BadId,
    /// No folder and no card of a tool Faustian knows has the id.
    NotFound,
    /// The name is empty once trimmed.
    NoName,
    /// Not `#` and six hex digits.
    BadColour,
    /// `accounts.json` is there but is not a list one can read.
    Unreadable,
    Io(io::Error),
}

/// A group's name as two are compared, as v2's `accountgroups.js` `key` does (Turkish lower case:
/// "İş" is "iş", "I" is "ı").
pub(crate) fn group_key(name: &str) -> String {
    name.chars()
        .flat_map(|c| match c {
            'I' => "ı".chars().collect::<Vec<_>>(),
            'İ' => vec!['i'],
            c => c.to_lowercase().collect(),
        })
        .collect()
}

/// Changes account `id`'s card as v2's rename, colour, group and default model do
/// (`extension.js` `renameAccount`, `setAccountColor`, `putAccountInGroup`,
/// `setAccountDefaultModel`): its name (trimmed, one line, at most 40 characters, not empty), its
/// colour (`#rrggbb`, lower case), its group (a group another card is in, written another way, is
/// that group, as v2 has it; empty: none) and the model its new chats start on (empty: the
/// tool's own). Every other field and card is kept as it was. An account with a folder and no card
/// gets one first, as `accounts.add` writes it. Nothing is checked or written until every change
/// given is good. Returns whether the file changed.
pub fn update(root: &Path, id: &str, change: &Change) -> Result<bool, UpdateError> {
    if faustian_agent::check_account(id).is_err() || id.starts_with('.') {
        return Err(UpdateError::BadId);
    }
    let label = match change.label {
        Some(l) => Some(clean(&json!(l), NAME_MAX).ok_or(UpdateError::NoName)?),
        None => None,
    };
    let color = match change.color {
        Some(c) => Some(colour(&json!(c)).ok_or(UpdateError::BadColour)?),
        None => None,
    };
    let _one = WRITING.lock().unwrap_or_else(|p| p.into_inner());
    let mut cards = read(root).map_err(|()| UpdateError::Unreadable)?;
    let before = serde_json::to_vec_pretty(&cards).map_err(|e| UpdateError::Io(e.into()))?;
    let mut at = cards.iter().position(|c| c["id"].as_str() == Some(id));
    if at.is_some_and(|i| !known_tool(&cards[i])) {
        return Err(UpdateError::NotFound);
    }
    if at.is_none() {
        let dir = root.join("accounts").join(id);
        if !dir.is_dir() {
            return Err(UpdateError::NotFound);
        }
        let c = card(id, &faustian_agent::CLAUDE, id, Some(&dir), false, &cards);
        cards.push(c);
        at = Some(cards.len() - 1);
    }
    let at = at.unwrap_or_default();
    let group = change.group.map(|g| {
        let g = clean(&json!(g), NAME_MAX).unwrap_or_default();
        let key = group_key(&g);
        cards
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != at)
            .filter_map(|(_, c)| clean(&c["group"], NAME_MAX))
            .find(|other| !g.is_empty() && group_key(other) == key)
            .unwrap_or(g)
    });
    let model = change
        .default_model
        .map(|m| clean(&json!(m), ID_MAX).unwrap_or_default());
    let c = &mut cards[at];
    if let Some(l) = label {
        c["label"] = json!(l);
    }
    if let Some(col) = color {
        c["color"] = json!(col);
    }
    for (key, v) in [("group", group), ("defaultModel", model)] {
        match (v, c.as_object_mut()) {
            (Some(v), Some(o)) if v.is_empty() => {
                o.remove(key);
            }
            (Some(v), Some(o)) => {
                o.insert(key.into(), json!(v));
            }
            _ => {}
        }
    }
    let body = serde_json::to_vec_pretty(&cards).map_err(|e| UpdateError::Io(e.into()))?;
    if body == before {
        return Ok(false);
    }
    write(root, &body).map_err(UpdateError::Io)?;
    Ok(true)
}

/// Why `accounts.remove` did not remove.
#[derive(Debug)]
pub enum RemoveError {
    /// Not a plain folder name (`..`, a path, a character an id has not).
    BadId,
    /// No folder and no card of a tool Faustian knows has the id.
    NotFound,
    /// `accounts.json` is there but is not a list one can read.
    Unreadable,
    Io(io::Error),
}

/// The folder, in the data root, removed accounts are moved to.
pub const TRASH: &str = "trash/accounts";

/// Removes account `id`: its folder `<root>/accounts/<id>` is moved to
/// `<root>/trash/accounts/<id>-<when>` (a rename, so a link there moves as the link, never what
/// it names: v2's folder of the account, say), then its card goes. Every other card is kept as
/// it was. Returns where the folder went, relative to the root with `/`; none when it had a card
/// and no folder. Nothing empties the trash.
pub fn remove(root: &Path, id: &str) -> Result<Option<String>, RemoveError> {
    if faustian_agent::check_account(id).is_err() || id.starts_with('.') {
        return Err(RemoveError::BadId);
    }
    let _one = WRITING.lock().unwrap_or_else(|p| p.into_inner());
    let mut cards = read(root).map_err(|()| RemoveError::Unreadable)?;
    let own = |c: &Value| c["id"].as_str() == Some(id) && known_tool(c);
    let dir = root.join("accounts").join(id);
    let there = dir.symlink_metadata().is_ok();
    if !there && !cards.iter().any(own) {
        return Err(RemoveError::NotFound);
    }
    let moved = if there {
        Some(to_trash(root, &dir, id).map_err(RemoveError::Io)?)
    } else {
        None
    };
    let before = cards.len();
    cards.retain(|c| !own(c));
    if cards.len() != before {
        let body = serde_json::to_vec_pretty(&cards).map_err(|e| RemoveError::Io(e.into()))?;
        write(root, &body).map_err(RemoveError::Io)?;
    }
    Ok(moved)
}

/// Moves `dir` into the trash as `<id>-<when, UTC>` (with `-2`, `-3`… when that is taken) and
/// says where, relative to the root.
fn to_trash(root: &Path, dir: &Path, id: &str) -> io::Result<String> {
    let trash = root.join(TRASH);
    faustian_hub_life::paths::ensure_private_dir(&root.join("trash"))?;
    faustian_hub_life::paths::ensure_private_dir(&trash)?;
    let when = jiff::Timestamp::now()
        .strftime("%Y%m%dT%H%M%SZ")
        .to_string();
    let mut name = format!("{id}-{when}");
    let mut n = 1;
    while trash.join(&name).symlink_metadata().is_ok() {
        n += 1;
        name = format!("{id}-{when}-{n}");
    }
    std::fs::rename(dir, trash.join(&name))?;
    Ok(format!("{TRASH}/{name}"))
}

/// Writes `<root>/accounts.json` as a 0600 file, through a temporary file and a rename.
fn write(root: &Path, body: &[u8]) -> io::Result<()> {
    crate::private_file::write_private(&root.join(FILE), body)
}

/// One line, spaces made one, trimmed, at most `max` characters; none when empty.
fn clean(v: &Value, max: usize) -> Option<String> {
    let s = v.as_str()?.split_whitespace().collect::<Vec<_>>().join(" ");
    let s: String = s.chars().take(max).collect();
    (!s.is_empty()).then_some(s)
}

/// A colour as v2 writes one: `#` and six hex digits.
fn colour(v: &Value) -> Option<String> {
    let s = v.as_str()?;
    let ok = s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit());
    ok.then(|| s.to_ascii_lowercase())
}

/// What `id`'s entry says its new chats start on, as `agent.start` names it: `model` (its
/// `defaultModel`) and `effort` (its `defaultEffort`), each only when the entry says it well;
/// none for an account with no entry or another tool's.
pub fn start_defaults(entries: &[Value], id: &str) -> Vec<(&'static str, String)> {
    let Some(e) = entries.iter().find(|e| e["id"].as_str() == Some(id)) else {
        return Vec::new();
    };
    if e["tool"].as_str().is_some_and(|t| t != "claude") {
        return Vec::new();
    }
    [("model", "defaultModel"), ("effort", "defaultEffort")]
        .into_iter()
        .filter_map(|(k, field)| clean(&e[field], ID_MAX).map(|v| (k, v)))
        .collect()
}

/// The tool of account `id` as its entry names it ([`faustian_agent::TOOLS`]): Claude Code for
/// one with no entry, no tool, or a tool Faustian does not know.
pub fn tool_of(entries: &[Value], id: &str) -> &'static faustian_agent::Tool {
    entries
        .iter()
        .find(|e| e["id"].as_str() == Some(id))
        .and_then(|e| e["tool"].as_str())
        .and_then(faustian_agent::tool)
        .unwrap_or(&faustian_agent::CLAUDE)
}

/// The `accounts.list` rows of the entries of a tool with one sign-in for the whole computer
/// (Antigravity), which has no folder: `{id, label, tool, toolName, signIn}`, with no
/// `signedIn` (the keyring says it, which the hub does not read). One whose id is not a plain
/// folder name, or which has a folder in `<root>/accounts` (listed as a folder), is left out.
pub fn single_rows(root: &Path, entries: &[Value]) -> Vec<Value> {
    entries
        .iter()
        .filter_map(|e| {
            let id = e["id"].as_str()?;
            let tool = faustian_agent::tool(e["tool"].as_str()?)?;
            let ok = tool.single()
                && faustian_agent::check_account(id).is_ok()
                && !id.starts_with('.')
                && root.join("accounts").join(id).symlink_metadata().is_err();
            let dir = root.join("accounts").join(id);
            ok.then(|| {
                json!({"id": id, "label": id, "tool": tool.id, "toolName": tool.name,
                       "signIn": {"command": tool.sign_in_command(&dir)}})
            })
        })
        .collect()
}

/// Puts each account's entry on its `accounts.list` row: `label` (its name, in place of its
/// folder's), `color`, `group`, `defaultModel` and `defaultEffort`, each only when the entry says
/// it well. A row with no entry, or whose entry is another tool's than the row's, is as it was.
pub fn dress(rows: &mut [Value], entries: &[Value]) {
    for row in rows {
        let Some(id) = row["id"].as_str() else {
            continue;
        };
        let Some(e) = entries.iter().find(|e| e["id"].as_str() == Some(id)) else {
            continue;
        };
        if e["tool"].as_str().unwrap_or("claude") != row["tool"].as_str().unwrap_or("claude") {
            continue;
        }
        let said = [
            ("label", clean(&e["label"], NAME_MAX)),
            ("color", colour(&e["color"])),
            ("group", clean(&e["group"], NAME_MAX)),
            ("defaultModel", clean(&e["defaultModel"], ID_MAX)),
            ("defaultEffort", clean(&e["defaultEffort"], ID_MAX)),
        ];
        for (k, v) in said {
            if let Some(v) = v {
                row[k] = Value::String(v);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cards_default_model_and_effort_are_what_its_new_chats_start_on() {
        let entries = vec![
            json!({"id": "work", "tool": "claude", "defaultModel": " opus ", "defaultEffort": "high"}),
            json!({"id": "half", "defaultModel": "haiku", "defaultEffort": "  "}),
            json!({"id": "other", "tool": "codex", "defaultModel": "gpt-5"}),
            json!({"id": "bare", "tool": "claude", "defaultModel": 7}),
        ];
        let on = |id: &str| start_defaults(&entries, id);
        assert_eq!(
            on("work"),
            [
                ("model", "opus".to_string()),
                ("effort", "high".to_string())
            ]
        );
        assert_eq!(on("half"), [("model", "haiku".to_string())]);
        assert!(on("other").is_empty(), "another tool's card");
        assert!(on("bare").is_empty(), "not said well");
        assert!(on("none").is_empty(), "no card");
    }

    #[test]
    fn a_name_is_made_a_folder_name_as_v2_does() {
        assert_eq!(slug("İş Hesabı"), "is-hesabi");
        assert_eq!(slug("  Work / Client A  "), "work-client-a");
        assert_eq!(slug("Çay çay"), "ay-cay", "as v2: only small ç is mapped");
        assert_eq!(slug("Iğdır 2"), "igdir-2");
        assert_eq!(slug("***"), "account");
        assert_eq!(slug("日本"), "account");
    }

    /// A card goes at the end, as v2 writes it, the others as they were; then its folder. The
    /// same name again, a folder already there, or a file that is not a list are refused and
    /// nothing is written.
    #[test]
    fn an_account_is_added_as_v2_adds_one() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("h");
        let kept = json!({"id": "codex-default", "tool": "codex", "label": "Codex",
            "directory": "~/.codex", "isDefault": true, "color": "#d97757", "extra": [1]});
        faustian_hub_life::paths::ensure_private_dir(&root).unwrap();
        std::fs::write(root.join(FILE), serde_json::to_vec(&json!([kept])).unwrap()).unwrap();

        assert_eq!(
            add(&root, &faustian_agent::CLAUDE, "  İş   Hesabı ", None).unwrap(),
            "claude-is-hesabi"
        );
        let cards = entries(&root);
        assert_eq!(cards[0], kept, "another card as it was");
        // Part by part, as `add` joins it: the card holds the system's separators (`\` on Windows).
        let folder = root.join("accounts").join("claude-is-hesabi");
        assert_eq!(
            cards[1],
            json!({"id": "claude-is-hesabi", "tool": "claude", "label": "İş Hesabı",
                "directory": folder.to_string_lossy(), "isDefault": false,
                "color": "#e5b93c"}),
            "the next free colour"
        );
        assert!(folder.is_dir());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!((mode(&root.join(FILE)), mode(&folder)), (0o600, 0o700));
        }

        assert!(
            matches!(add(&root, &faustian_agent::CLAUDE, "iş hesabı", None), Err(AddError::Taken(id)) if id == "claude-is-hesabi")
        );
        std::fs::create_dir_all(root.join("accounts/claude-home")).unwrap();
        assert!(
            matches!(
                add(&root, &faustian_agent::CLAUDE, "Home", None),
                Err(AddError::Taken(_))
            ),
            "a folder with no card"
        );
        assert!(matches!(
            add(&root, &faustian_agent::CLAUDE, "   ", None),
            Err(AddError::NoName)
        ));
        assert_eq!(entries(&root).len(), 2, "nothing written by a refusal");

        std::fs::write(root.join(FILE), "{not a list").unwrap();
        assert!(matches!(
            add(&root, &faustian_agent::CLAUDE, "Other", None),
            Err(AddError::Unreadable)
        ));
        assert_eq!(
            std::fs::read_to_string(root.join(FILE)).unwrap(),
            "{not a list",
            "kept"
        );
        assert!(!root.join("accounts/claude-other").exists());

        let fresh = dir.path().join("fresh");
        assert_eq!(
            add(&fresh, &faustian_agent::CLAUDE, "Work", None).unwrap(),
            "claude-work"
        );
        assert_eq!(
            entries(&fresh)[0]["color"],
            "#d97757",
            "the first card: Claude's colour"
        );
    }

    /// Hesap ekle for each of v2's seven tools, one after another in one file: the id is the
    /// tool and the name, the first card of a tool takes the tool's colour and a second one the
    /// first further colour none has; each has its folder (0700), except Antigravity's one card,
    /// `antigravity-default`, whose `directory` is its folder in the home and which is one only.
    /// The home is not touched.
    #[test]
    fn an_account_of_every_tool_is_added_as_v2_adds_one() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("h");
        let home = dir.path().join("home");
        std::fs::create_dir_all(&home).unwrap();
        let add_as = |tool: &str, label: &str| {
            add(
                &root,
                faustian_agent::tool(tool).unwrap(),
                label,
                Some(&home),
            )
        };
        let want = [
            ("claude", "Work", "claude-work", "#d97757"),
            ("codex", "Work", "codex-work", "#10a37f"),
            ("gemini", "İş", "gemini-is", "#4f8cfa"),
            ("grok", "Work", "grok-work", "#c2c8d0"),
            ("opencode", "Free", "opencode-free", "#fab283"),
            ("deepseek", "API", "deepseek-api", "#4d6bfe"),
            ("antigravity", "Default", "antigravity-default", "#9a7bf7"),
            ("codex", "Client A", "codex-client-a", "#e5b93c"),
        ];
        for (tool, label, id, colour) in want {
            assert_eq!(add_as(tool, label).unwrap(), id, "{tool}");
            let card = entries(&root).into_iter().find(|c| c["id"] == id).unwrap();
            let folder = root.join("accounts").join(id);
            let single = tool == "antigravity";
            let directory = if single {
                home.join(".gemini")
            } else {
                folder.clone()
            };
            assert_eq!(
                card,
                json!({"id": id, "tool": tool, "label": label,
                    "directory": directory.to_string_lossy(), "isDefault": single,
                    "color": colour}),
                "{tool}"
            );
            assert_eq!(folder.is_dir(), !single, "{tool}: a folder of its own");
            #[cfg(unix)]
            if !single {
                use std::os::unix::fs::PermissionsExt;
                let mode = std::fs::metadata(&folder).unwrap().permissions().mode() & 0o777;
                assert_eq!(mode, 0o700, "{tool}");
            }
        }
        assert!(!home.join(".gemini").exists(), "nothing made in the home");
        assert!(
            matches!(add_as("antigravity", "Again"), Err(AddError::Taken(id)) if id == "antigravity-default"),
            "the computer has one sign-in of it"
        );
        assert!(matches!(add_as("codex", "work"), Err(AddError::Taken(id)) if id == "codex-work"));
        assert_eq!(
            entries(&root).len(),
            want.len(),
            "nothing written by a refusal"
        );

        // v2's own sign-in of Antigravity, written by v2 with another id: still its one card.
        let other = dir.path().join("other");
        faustian_hub_life::paths::ensure_private_dir(&other).unwrap();
        let v2 = json!([{"id": "agy", "tool": "antigravity", "label": "Varsayılan",
            "isDefault": true}]);
        std::fs::write(other.join(FILE), serde_json::to_vec(&v2).unwrap()).unwrap();
        let again = add(
            &other,
            faustian_agent::tool("antigravity").unwrap(),
            "X",
            None,
        );
        assert!(matches!(again, Err(AddError::Taken(_))));
        // With no home known, the card says no directory.
        let bare = dir.path().join("bare");
        add(
            &bare,
            faustian_agent::tool("antigravity").unwrap(),
            "Default",
            None,
        )
        .unwrap();
        assert!(
            entries(&bare)[0].get("directory").is_none(),
            "{:?}",
            entries(&bare)
        );
    }

    /// Kaldır of another tool's account: its folder moves to the trash and its card goes, as a
    /// Claude account's; Antigravity's card goes alone, its folder in the home left as it is.
    #[test]
    fn another_tools_account_goes_as_v2s_goes() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("h");
        let home = dir.path().join("home");
        std::fs::create_dir_all(home.join(".gemini")).unwrap();
        std::fs::write(home.join(".gemini/settings.json"), "{}").unwrap();
        for tool in ["codex", "antigravity", "deepseek"] {
            add(
                &root,
                faustian_agent::tool(tool).unwrap(),
                "Work",
                Some(&home),
            )
            .unwrap();
        }
        std::fs::write(root.join("accounts/codex-work/auth.json"), "{}").unwrap();

        let moved = remove(&root, "codex-work")
            .unwrap()
            .expect("its folder moved");
        assert!(moved.starts_with("trash/accounts/codex-work-"), "{moved}");
        assert!(
            root.join(&moved).join("auth.json").exists(),
            "all in it, kept"
        );
        assert_eq!(
            remove(&root, "antigravity-default").unwrap(),
            None,
            "no folder"
        );
        assert!(
            home.join(".gemini/settings.json").exists(),
            "the home's folder left"
        );
        let ids: Vec<Value> = entries(&root)
            .into_iter()
            .map(|c| c["id"].clone())
            .collect();
        assert_eq!(ids, [json!("deepseek-work")]);
    }

    fn row(id: &str) -> Value {
        json!({"id": id, "label": id, "tool": "claude", "signedIn": false})
    }

    /// v2's file as it writes it, entry by entry: what is said well is shown, the rest is not.
    #[test]
    fn v2s_cards_name_their_accounts() {
        let file = json!([
            {"id": "claude-work", "tool": "claude", "label": "  Work \n stuff ",
                "directory": "~/.faustian/accounts/claude-work", "isDefault": false,
                "color": "#C96442", "group": "Client A", "defaultModel": "opus",
                "defaultEffort": "high"},
            {"id": "claude-home", "tool": "claude", "label": "", "color": "red",
                "group": "   ", "defaultModel": 7},
            {"id": "claude-long", "label": "x".repeat(300), "group": "g".repeat(300)},
            {"id": "codex-default", "tool": "codex", "label": "Codex", "directory": "~/.codex"},
            {"id": "codex-also", "tool": "codex", "label": "Not shown"},
            "not an entry",
        ]);
        let mut rows = vec![
            row("claude-work"),
            row("claude-home"),
            row("claude-long"),
            row("codex-also"),
            row("claude-none"),
        ];
        dress(&mut rows, file.as_array().unwrap());
        assert_eq!(
            rows[0],
            json!({"id": "claude-work", "label": "Work stuff", "tool": "claude",
                "signedIn": false, "color": "#c96442", "group": "Client A",
                "defaultModel": "opus", "defaultEffort": "high"}),
            "a card's words, its directory not followed"
        );
        assert_eq!(rows[1], row("claude-home"), "nothing said well: as it was");
        assert_eq!(
            (
                rows[2]["label"].as_str().unwrap().chars().count(),
                rows[2]["group"].as_str().unwrap().chars().count()
            ),
            (NAME_MAX, NAME_MAX)
        );
        assert_eq!(rows[3], row("codex-also"), "another tool's card");
        assert_eq!(rows[4], row("claude-none"), "no card");
    }

    /// Kaldır: the folder with all in it moves to the trash, then the card goes, the other
    /// cards as they were; a link there moves as the link and what it names is left; the same
    /// id added again leaves the trash's copy; what is not a plain folder name, or not there, is
    /// refused and nothing is moved.
    #[test]
    fn an_account_is_removed_and_only_its_own_folder() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("h");
        let outside = dir.path().join("outside");
        std::fs::create_dir_all(outside.join("kept")).unwrap();
        std::fs::write(outside.join("kept/file"), "x").unwrap();
        let kept = json!({"id": "codex-default", "tool": "codex", "label": "Codex", "extra": 1});
        faustian_hub_life::paths::ensure_private_dir(&root).unwrap();
        std::fs::write(root.join(FILE), serde_json::to_vec(&json!([kept])).unwrap()).unwrap();
        add(&root, &faustian_agent::CLAUDE, "Work", None).unwrap();
        let work = root.join("accounts/claude-work");
        std::fs::create_dir_all(work.join("projects")).unwrap();
        std::fs::write(work.join(".claude.json"), "{}").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(outside.join("kept"), work.join("projects/shared")).unwrap();

        let moved = remove(&root, "claude-work")
            .unwrap()
            .expect("its folder moved");
        assert!(moved.starts_with("trash/accounts/claude-work-"), "{moved}");
        assert!(!work.exists(), "not in the accounts any more");
        let trashed = root.join(&moved);
        assert!(trashed.join(".claude.json").exists(), "all in it, kept");
        #[cfg(unix)]
        assert!(
            trashed
                .join("projects/shared")
                .symlink_metadata()
                .unwrap()
                .file_type()
                .is_symlink(),
            "a link inside is still a link"
        );
        assert_eq!(
            entries(&root),
            vec![kept.clone()],
            "its card; the other as it was"
        );
        assert!(outside.join("kept/file").exists());

        // Added again, then removed again: a new folder, and the trash's first copy is left.
        add(&root, &faustian_agent::CLAUDE, "Work", None).unwrap();
        assert!(
            !root.join("accounts/claude-work/.claude.json").exists(),
            "a fresh folder"
        );
        let again = remove(&root, "claude-work").unwrap().unwrap();
        assert_ne!(again, moved);
        assert!(
            trashed.join(".claude.json").exists(),
            "the first copy untouched"
        );

        // A link where the folder is: the link moves, what it names stays where it is.
        #[cfg(unix)]
        {
            let linked = root.join("accounts/claude-v2");
            std::os::unix::fs::symlink(&outside, &linked).unwrap();
            let moved = remove(&root, "claude-v2").unwrap().unwrap();
            assert!(linked.symlink_metadata().is_err());
            let m = root.join(&moved).symlink_metadata().unwrap();
            assert!(m.file_type().is_symlink(), "the link itself in the trash");
            assert!(outside.join("kept/file").exists(), "not what it names");
        }

        for bad in ["..", ".", "../outside", "/tmp", "a/b", ".hidden", ""] {
            assert!(
                matches!(remove(&root, bad), Err(RemoveError::BadId)),
                "{bad:?}"
            );
        }
        assert!(outside.join("kept/file").exists());
        assert!(matches!(
            remove(&root, "claude-none"),
            Err(RemoveError::NotFound)
        ));
        let cursor = json!({"id": "cursor-x", "tool": "cursor", "label": "Not ours"});
        std::fs::write(
            root.join(FILE),
            serde_json::to_vec(&json!([kept, cursor])).unwrap(),
        )
        .unwrap();
        assert!(
            matches!(remove(&root, "cursor-x"), Err(RemoveError::NotFound)),
            "a tool Faustian does not know: not its card"
        );
        assert_eq!(entries(&root), vec![kept.clone(), cursor.clone()]);
        // v2's own sign-in of another tool, its folder outside the root: the card goes alone.
        assert_eq!(remove(&root, "codex-default").unwrap(), None);
        assert_eq!(entries(&root), vec![cursor]);

        // A card with no folder: the card goes, nothing moves.
        let cards = json!([{"id": "claude-gone", "tool": "claude", "label": "Gone"}]);
        std::fs::write(root.join(FILE), serde_json::to_vec(&cards).unwrap()).unwrap();
        assert_eq!(remove(&root, "claude-gone").unwrap(), None);
        assert_eq!(entries(&root), Vec::<Value>::new());

        add(&root, &faustian_agent::CLAUDE, "Home", None).unwrap();
        std::fs::write(root.join(FILE), "{not a list").unwrap();
        assert!(matches!(
            remove(&root, "claude-home"),
            Err(RemoveError::Unreadable)
        ));
        assert!(root.join("accounts/claude-home").is_dir(), "nothing moved");
    }

    /// A card's name, colour, group and default model change as v2 changes them, every other
    /// field and card as it was; a group written another way is the one in use; an empty group or
    /// model goes; a folder with no card gets one; a bad change writes nothing.
    #[test]
    fn an_accounts_card_changes_as_v2_changes_it() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("h");
        let kept = json!({"id": "codex-default", "tool": "codex", "label": "Codex",
            "group": "İş Yeri"});
        faustian_hub_life::paths::ensure_private_dir(&root).unwrap();
        std::fs::write(root.join(FILE), serde_json::to_vec(&json!([kept])).unwrap()).unwrap();
        add(&root, &faustian_agent::CLAUDE, "Work", None).unwrap();
        let mine = |root: &Path| {
            entries(root)
                .into_iter()
                .find(|c| c["id"] == "claude-work")
                .unwrap()
        };
        let mut old = mine(&root);
        old["extra"] = json!([1]);
        std::fs::write(
            root.join(FILE),
            serde_json::to_vec(&json!([kept, old])).unwrap(),
        )
        .unwrap();

        let change = Change {
            label: Some("  Day   job "),
            color: Some("#ABCDEF"),
            group: Some(" iş yeri "),
            default_model: Some("opus"),
        };
        assert!(update(&root, "claude-work", &change).unwrap());
        let c = mine(&root);
        assert_eq!(
            (&c["label"], &c["color"], &c["group"], &c["defaultModel"]),
            (
                &json!("Day job"),
                &json!("#abcdef"),
                &json!("İş Yeri"),
                &json!("opus")
            ),
            "the group as the other card writes it"
        );
        assert_eq!(c["extra"], json!([1]), "its other fields kept");
        assert_eq!(entries(&root)[0], kept, "the other card as it was");
        assert!(
            !update(&root, "claude-work", &Change::default()).unwrap(),
            "nothing to change"
        );

        let gone = Change {
            group: Some("  "),
            default_model: Some(""),
            ..Change::default()
        };
        assert!(update(&root, "claude-work", &gone).unwrap());
        let c = mine(&root);
        assert!(
            c.get("group").is_none() && c.get("defaultModel").is_none(),
            "{c}"
        );
        assert_eq!(c["label"], "Day job");

        let cursor = json!({"id": "cursor-x", "tool": "cursor", "label": "Not ours"});
        let mut with = entries(&root);
        with.push(cursor);
        std::fs::write(root.join(FILE), serde_json::to_vec_pretty(&with).unwrap()).unwrap();
        let before = std::fs::read(root.join(FILE)).unwrap();
        let name = Change {
            label: Some(" "),
            group: Some("Other"),
            ..Change::default()
        };
        assert!(matches!(
            update(&root, "claude-work", &name),
            Err(UpdateError::NoName)
        ));
        let odd = Change {
            color: Some("red"),
            ..Change::default()
        };
        assert!(matches!(
            update(&root, "claude-work", &odd),
            Err(UpdateError::BadColour)
        ));
        assert!(
            matches!(update(&root, "cursor-x", &gone), Err(UpdateError::NotFound)),
            "a tool Faustian does not know: not its card"
        );
        assert!(matches!(
            update(&root, "claude-none", &gone),
            Err(UpdateError::NotFound)
        ));
        assert!(matches!(
            update(&root, "..", &gone),
            Err(UpdateError::BadId)
        ));
        assert_eq!(
            std::fs::read(root.join(FILE)).unwrap(),
            before,
            "not written"
        );

        // A folder with no card: its card is written, as Hesap ekle writes one.
        std::fs::create_dir_all(root.join("accounts/claude-plain")).unwrap();
        let group = Change {
            group: Some("Home"),
            ..Change::default()
        };
        assert!(update(&root, "claude-plain", &group).unwrap());
        let p = entries(&root)
            .into_iter()
            .find(|c| c["id"] == "claude-plain")
            .unwrap();
        assert_eq!(
            (&p["tool"], &p["label"], &p["group"]),
            (&json!("claude"), &json!("claude-plain"), &json!("Home"))
        );
        assert!(p["color"].as_str().is_some_and(|c| c != "#abcdef"), "{p}");

        // Another tool's card changes the same way, with no folder of its own here.
        assert!(update(&root, "codex-default", &group).unwrap());
        let c = entries(&root)
            .into_iter()
            .find(|c| c["id"] == "codex-default")
            .unwrap();
        assert_eq!(
            (&c["tool"], &c["label"], &c["group"]),
            (&json!("codex"), &json!("Codex"), &json!("Home"))
        );

        std::fs::write(root.join(FILE), "{not a list").unwrap();
        assert!(matches!(
            update(&root, "claude-work", &group),
            Err(UpdateError::Unreadable)
        ));
    }

    #[test]
    fn a_missing_or_odd_file_is_no_card() {
        let dir = tempfile::tempdir().unwrap();
        assert!(entries(dir.path()).is_empty(), "missing");
        std::fs::write(dir.path().join(FILE), "{not json").unwrap();
        assert!(entries(dir.path()).is_empty(), "malformed");
        std::fs::write(dir.path().join(FILE), r#"{"id": "claude-work"}"#).unwrap();
        assert!(entries(dir.path()).is_empty(), "not a list");
        std::fs::write(dir.path().join(FILE), r#"[{"id": "claude-work"}]"#).unwrap();
        assert_eq!(entries(dir.path()), vec![json!({"id": "claude-work"})]);
    }
}
