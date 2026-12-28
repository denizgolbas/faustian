//! Deleting a project (dvvkc0): `project.delete {project}`, as v2's `remove` deletes one, the
//! user's only (the "Delete" of the notice that an agent made a project). Only the project's own
//! files go: its `.faustian/project` in the repository, and the `.faustian` around it when
//! nothing else is left in it (attachments and the rest stay), or a personal project's folder in
//! the home; then its runtime folder there (`~/.faustian/projects/<id>`: the runtime file, the
//! plans' versions). The folder's other files, its worktrees and branches stay. The answer is
//! v2's, `{id, folder}`.
//!
//! No link is followed: a project is found only where its folders are folders themselves
//! ([`super::Projects::discover`]), each is looked at again just before it goes, and a link
//! where a folder should be is taken away as a link, never what it points to. A project whose
//! files are anywhere else is refused (`project_delete_outside {project}`), nothing deleted; one
//! that is not there is `project_missing {project}`.

use super::write::{self, bad_coded};
use super::{Projects, folders_of, same_path};
use faustian_hub_wire::HubError;
use serde_json::{Map, Value, json};
use std::path::Path;

/// The ops this module answers.
pub const OPS: [&str; 1] = ["project.delete"];

/// `p` taken away: a folder with all in it (links in it go as links), a link or a file as
/// itself; nothing when it is not there.
fn take_away(p: &Path) -> std::io::Result<()> {
    match std::fs::symlink_metadata(p) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(m) if m.is_dir() => std::fs::remove_dir_all(p),
        Ok(_) => std::fs::remove_file(p),
    }
}

fn not_deleted(what: &Path, e: std::io::Error) -> HubError {
    write::failed(format!("{} could not be deleted: {e}", what.display()))
}

/// `project.delete`: project `project` (its id, folder or title) and its runtime folder are
/// deleted; the answer is its id and folder.
pub fn call(home: Option<&Path>, args: &Map<String, Value>) -> Result<Value, HubError> {
    let _one = write::WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let asked = args.get("project").and_then(Value::as_str).unwrap_or("");
    let all = Projects::discover(home, &folders_of(args));
    let p = match all.project_of(Some(asked)) {
        Ok(p) => p,
        Err(e) if e.code == faustian_proto::ErrorCode::NotFound => {
            let mut e = e;
            e.detail = json!({"code": "project_missing", "args": {"project": asked}})
                .as_object()
                .cloned();
            return Err(e);
        }
        Err(e) => return Err(e),
    };
    let faustian = p.folder.join(".faustian");
    let in_repo = !p.personal && same_path(&p.dir, &faustian.join("project"));
    let personal = p.personal && p.dir.parent().is_some_and(|d| same_path(d, &all.base));
    // Looked at again now: folders themselves, not links.
    let real_dir = super::plain::is_dir(&p.dir) && (!in_repo || super::plain::is_dir(&faustian));
    if !(in_repo || personal) || !real_dir || all.base.as_os_str().is_empty() {
        return Err(bad_coded(
            "project_delete_outside",
            json!({"project": p.id}),
            format!(
                "not allowed: the files of project {} are not where Faustian keeps a project's; nothing was deleted",
                p.id
            ),
        ));
    }
    take_away(&p.dir).map_err(|e| not_deleted(&p.dir, e))?;
    // The .faustian folder the project made, when nothing else is in it now.
    if in_repo {
        let _ = std::fs::remove_dir(&faustian);
    }
    let runtime = all.base.join(&p.id);
    take_away(&runtime).map_err(|e| not_deleted(&runtime, e))?;
    Ok(json!({"id": p.id, "folder": p.folder.to_string_lossy()}))
}
