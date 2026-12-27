//! The user's reach setting ([`crate::reach::Reach`]) on disk: `<root>/reach.json`, a 0600 file
//! written through a temporary file and a rename ([`crate::private_file`]),
//! `{"v": 1, "reach": "ask" | "linked" | "all", "always": [["hub:1", "hub:3"], …], "mayStart":
//! true}`: the setting, the pairs of chats the user let reach each other for good ("Always
//! allow" on a card: the file is the user's to read and change), and whether agents may start
//! agents (v2's `faustian.mcp.agentsMayStart`, on unless the user turned it off), and whether
//! agents may make work-item projects (`"mayCreateProjects": true`, v2's
//! `faustian.projects.agentsMayCreate`; off unless the user turns it on). Only the app's own connection (role `ui`) changes
//! it (`reach.set`, a card's answer): no agent, no MCP tool and no CLI does. A file that is
//! missing is the default (`ask`, no pairs, agents may start agents, no agent makes a project);
//! one unreadable or that says something else is `ask`, no pairs, no agent starting agents and
//! none making a project: a broken file never lets an agent do more. One that is there but cannot be read is not written over
//! ([`SaveError::Unreadable`]): it stays as it is for the user to see.

use crate::reach::Reach;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io;
use std::path::Path;

pub const FILE: &str = "reach.json";

/// Two chats' keys, the smaller first: a pair is the same whichever asked.
pub type Pair = (String, String);

/// The pair of `a` and `b`.
pub fn pair(a: &str, b: &str) -> Pair {
    if a <= b {
        (a.to_string(), b.to_string())
    } else {
        (b.to_string(), a.to_string())
    }
}

/// What the file says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub reach: Reach,
    pub always: BTreeSet<Pair>,
    /// Agents may start agents (`start_agent`); v2's default is on.
    pub may_start: bool,
    /// Agents may make work-item projects (`create_project`); off unless the user turns it on.
    pub may_create_projects: bool,
}

impl Default for Saved {
    fn default() -> Self {
        Saved {
            reach: Reach::default(),
            always: BTreeSet::new(),
            may_start: true,
            may_create_projects: false,
        }
    }
}

/// What the file says: none when it is not there; an error when it is there but cannot be read
/// or says no setting. A pair that is not two different keys is left out.
fn read(root: &Path) -> Result<Option<Saved>, String> {
    let bytes = match std::fs::read(root.join(FILE)) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let v: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let reach = v["reach"]
        .as_str()
        .and_then(Reach::from_word)
        .ok_or_else(|| "it says no setting (ask, linked or all)".to_string())?;
    let always = v["always"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| match p.as_array()?.as_slice() {
            [a, b] => {
                let (a, b) = (a.as_str()?, b.as_str()?);
                (!a.is_empty() && !b.is_empty() && a != b).then(|| pair(a, b))
            }
            _ => None,
        })
        .collect();
    // Not said: on, as v2; said as anything but true or false: off.
    let may_start = match v.get("mayStart") {
        None => true,
        Some(m) => m.as_bool() == Some(true),
    };
    // Only `true` lets agents make projects.
    let may_create_projects = v.get("mayCreateProjects").and_then(Value::as_bool) == Some(true);
    Ok(Some(Saved {
        reach,
        always,
        may_start,
        may_create_projects,
    }))
}

/// What the file says; the default when it is not there; when it cannot be read, the default
/// with no agent starting agents.
pub fn load(root: &Path) -> Saved {
    match read(root) {
        Ok(saved) => saved.unwrap_or_default(),
        Err(_) => Saved {
            may_start: false,
            ..Saved::default()
        },
    }
}

#[derive(Debug)]
pub enum SaveError {
    /// The file is there but cannot be read: it is left as it is. Why, without its content.
    Unreadable(String),
    Io(io::Error),
}

/// Writes `saved` to the file, unless one is there that cannot be read.
pub fn save(root: &Path, saved: &Saved) -> Result<(), SaveError> {
    read(root).map_err(SaveError::Unreadable)?;
    let always: Vec<[&str; 2]> = saved
        .always
        .iter()
        .map(|(a, b)| [a.as_str(), b.as_str()])
        .collect();
    let body = serde_json::to_vec_pretty(&json!({"v": 1, "reach": saved.reach.word(),
        "always": always, "mayStart": saved.may_start,
        "mayCreateProjects": saved.may_create_projects}))
    .map_err(|e| SaveError::Io(e.into()))?;
    crate::private_file::write_private(&root.join(FILE), &body).map_err(SaveError::Io)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(reach: Reach, always: &[(&str, &str)]) -> Saved {
        Saved {
            reach,
            always: always.iter().map(|(a, b)| pair(a, b)).collect(),
            may_start: true,
            may_create_projects: false,
        }
    }

    #[test]
    fn the_setting_is_kept_and_a_broken_file_is_the_default() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        assert_eq!(load(&root), Saved::default());
        assert_eq!(load(&root).reach, Reach::Ask);
        save(&root, &with(Reach::All, &[])).unwrap();
        assert_eq!(load(&root), with(Reach::All, &[]));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(root.join(FILE))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        // The pairs the user let reach each other for good, whichever asked.
        save(&root, &with(Reach::Linked, &[("hub:3", "hub:1")])).unwrap();
        assert_eq!(load(&root), with(Reach::Linked, &[("hub:1", "hub:3")]));
        let v: Value = serde_json::from_slice(&std::fs::read(root.join(FILE)).unwrap()).unwrap();
        assert_eq!(v["always"], json!([["hub:1", "hub:3"]]));
        // A pair that is not two different keys is left out.
        std::fs::write(
            root.join(FILE),
            r#"{"reach": "ask", "always": [["hub:1"], ["hub:2", "hub:2"], ["hub:4", 5], ["hub:5", "hub:4"]]}"#,
        )
        .unwrap();
        assert_eq!(load(&root), with(Reach::Ask, &[("hub:4", "hub:5")]));
        // Agents starting agents: on unless the file says false; off when it says anything else.
        assert!(load(&root).may_start, "not said: on");
        let off = Saved {
            may_start: false,
            ..with(Reach::Ask, &[])
        };
        save(&root, &off).unwrap();
        assert_eq!(load(&root), off);
        let v: Value = serde_json::from_slice(&std::fs::read(root.join(FILE)).unwrap()).unwrap();
        assert_eq!(v["mayStart"], false);
        std::fs::write(root.join(FILE), r#"{"reach": "ask", "mayStart": "yes"}"#).unwrap();
        assert!(!load(&root).may_start, "not true or false: off");
        // Agents making projects: off unless the file says true.
        assert!(!load(&root).may_create_projects, "not said: off");
        let on = Saved {
            may_create_projects: true,
            ..with(Reach::Ask, &[])
        };
        save(&root, &on).unwrap();
        assert_eq!(load(&root), on);
        let v: Value = serde_json::from_slice(&std::fs::read(root.join(FILE)).unwrap()).unwrap();
        assert_eq!(v["mayCreateProjects"], true);
        std::fs::write(
            root.join(FILE),
            r#"{"reach": "ask", "mayStart": false, "mayCreateProjects": "yes"}"#,
        )
        .unwrap();
        assert!(!load(&root).may_create_projects, "not true: off");
        // A broken file: ask, no pairs, and no agent starts agents.
        for broken in ["", "{", r#"{"reach": "everything"}"#, r#"{"reach": 1}"#] {
            std::fs::write(root.join(FILE), broken).unwrap();
            assert_eq!(load(&root), off, "{broken:?}");
            // Not written over: it stays for the user to see.
            assert!(
                matches!(
                    save(&root, &with(Reach::All, &[])),
                    Err(SaveError::Unreadable(_))
                ),
                "{broken:?}"
            );
            assert_eq!(std::fs::read_to_string(root.join(FILE)).unwrap(), broken);
        }
    }
}
