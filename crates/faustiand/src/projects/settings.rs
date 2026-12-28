//! An item's own settings (`item.set`, dvvkc0): the `tool`, `model`, `effort`, `mode` and
//! `account` its agent starts with ([`super::start::run`]) and the `reviewModel` and
//! `reviewAccount` its reviewer starts with ([`super::start::review`]), in its front matter.
//! Checked by 7yk7kf's contract as `item.start` and `review.start` check them
//! ([`super::start::settings_ok`]), with the item's other settings, before anything is
//! written: one that is not right is refused, naming it (`item_run_invalid {errors}`), and
//! nothing is written. An empty one takes the field out: the agent starts on the default.
//! Written in place (every other byte stays), then one line in the item's log (`settings`, each
//! field set, `null` for one taken out). The app's only for now: an agent does not set its own
//! item's model or account (the hub's `item_set_ui_only`).

use super::write::{self, bad, bad_coded, conflict};
use super::{Projects, Seqs, edit, folders_of, start};
use faustian_hub_wire::HubError;
use serde_json::{Map, Value, json};
use std::path::Path;

/// The ops this module answers.
pub const OPS: [&str; 1] = ["item.set"];

/// [`set`] on the projects under `home` and in `args`' folders, its write counted in `seqs`
/// (read again after it, so its own write counts once, as the other writes count).
pub fn call(
    home: Option<&Path>,
    args: &Map<String, Value>,
    seqs: &Seqs,
    accounts: &[Value],
) -> Result<Value, HubError> {
    let all = Projects::discover(home, &folders_of(args));
    seqs.seen(&all);
    let r = set(&all, args, accounts);
    if r.is_ok() {
        seqs.seen(&Projects::discover(home, &folders_of(args)));
    }
    r
}

/// `item.set`: the fields `args` gives (`""` takes one out) checked with the item's others
/// against `accounts` (the hub's `accounts.list` rows), then written; the item's settings
/// after it (`{item, rev, settings}`). None changed: nothing written.
pub fn set(
    all: &Projects,
    args: &Map<String, Value>,
    accounts: &[Value],
) -> Result<Value, HubError> {
    let _one = write::WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let p = all.project_for_item(args)?;
    let it = p.item_of(args.get("item").and_then(Value::as_str))?;
    let now = edit::read_now(p, &it.id)?;
    if let Some(want) = args.get("expectRev").and_then(Value::as_i64)
        && want != now.item.rev
    {
        let mut e = conflict(format!(
            "changed meanwhile (revision {}, not {want})",
            now.item.rev
        ));
        e.detail = json!({"current": p.detail(&now.item)}).as_object().cloned();
        return Err(e);
    }
    let mut asked: Vec<(&'static str, Value)> = Vec::new();
    for k in start::RUN_FIELDS {
        match args.get(k) {
            None | Some(Value::Null) => {}
            Some(Value::String(v)) => {
                let v = super::frontmatter::js_trim(v);
                asked.push((k, if v.is_empty() { Value::Null } else { json!(v) }));
            }
            Some(_) => return Err(bad(format!("{k} must be text"))),
        }
    }
    if asked.is_empty() {
        return Err(bad_coded(
            "item_set_nothing",
            json!({}),
            "nothing to set: give tool, model, effort, mode, account, reviewModel or \
             reviewAccount (empty to take it out)",
        ));
    }
    let was = start::run_fields(now.text());
    let mut settings = was.clone();
    for (k, v) in &asked {
        match v {
            Value::Null => settings.remove(*k),
            v => settings.insert((*k).to_string(), v.clone()),
        };
    }
    start::settings_ok(&settings, accounts)?;
    let changed: Vec<(&'static str, Value)> = asked
        .into_iter()
        .filter(|(k, v)| was.get(*k).unwrap_or(&Value::Null) != v)
        .collect();
    if changed.is_empty() {
        return Ok(json!({"item": it.id, "rev": now.item.rev, "settings": settings}));
    }
    let mut entry = Map::new();
    entry.insert("by".into(), json!("user"));
    entry.insert("kind".into(), json!("settings"));
    for (k, v) in &changed {
        entry.insert((*k).to_string(), v.clone());
    }
    let item = now.write(changed, None)?;
    write::append_log(&p.dir, &item.id, entry)?;
    Ok(json!({"item": item.id, "rev": item.rev, "settings": settings}))
}
