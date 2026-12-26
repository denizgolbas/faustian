//! The top bar's crumb (the design's title bar, `design/app/shell.js` `titlebar`): the shown
//! chat's project, with its mark, and its branch. The hub thread asks for them when a chat is
//! shown (`ToHub::Shown`): the chat's `chats.list` row says its `project` and `branch`.

use serde_json::Value;

/// The shown chat's project and branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// The repository the chat's folder is in (a worktree's main repository), else the folder's
    /// own name; the home folder is "Ev klasörü".
    pub project: String,
    /// The branch checked out where it works; none when it is no git folder or its head is
    /// detached.
    pub branch: Option<String>,
}

/// The crumb of a chat as `chats.list` gives it (its `project`, "" for the home folder, and
/// its `branch`); none from a hub that says no project.
pub fn shown(row: &Value) -> Option<Shown> {
    let project = match row["project"].as_str()? {
        "" => crate::lang::say("Ev klasörü", "Home folder").to_string(),
        name => name.to_string(),
    };
    let branch = row["branch"]
        .as_str()
        .filter(|b| !b.is_empty())
        .map(str::to_string);
    Some(Shown { project, branch })
}

/// The project's mark: its first letter, upper case.
pub fn mark(project: &str) -> String {
    project
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_else(|| "·".into())
}

/// The project's colour, one of the design's agent colours (`--a1` … `--a8`), the same for the
/// same name.
pub fn color(project: &str) -> faustian_tokens::Rgba {
    let p = &faustian_tokens::DARK;
    let all = [p.a1, p.a2, p.a3, p.a4, p.a5, p.a6, p.a7, p.a8];
    let sum = project
        .bytes()
        .fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    all[sum as usize % all.len()]
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The row's project and branch; the home folder ("") is "Ev klasörü"; no branch when the
    /// row says none (a detached head, no repository); no crumb from a row with no project.
    #[test]
    fn the_crumb_is_the_chats_project_and_branch() {
        let want = |project: &str, branch: Option<&str>| Shown {
            project: project.into(),
            branch: branch.map(str::to_string),
        };
        let row = |fields: Value| {
            let mut r = json!({"key": "hub:1", "folder": "/x"});
            r.as_object_mut()
                .unwrap()
                .extend(fields.as_object().unwrap().clone());
            r
        };
        assert_eq!(
            shown(&row(json!({"project": "kumbara", "branch": "feat/x"}))),
            Some(want("kumbara", Some("feat/x")))
        );
        assert_eq!(
            shown(&row(json!({"project": "notlar"}))),
            Some(want("notlar", None))
        );
        assert_eq!(
            shown(&row(json!({"project": "", "branch": "main"}))),
            Some(want(
                crate::lang::say("Ev klasörü", "Home folder"),
                Some("main")
            ))
        );
        assert_eq!(shown(&row(json!({}))), None);
    }

    #[test]
    fn a_projects_mark_and_colour_are_steady() {
        assert_eq!(mark("kumbara"), "K");
        assert_eq!(mark("ılık"), "I");
        assert_eq!(color("kumbara"), color("kumbara"));
    }
}
