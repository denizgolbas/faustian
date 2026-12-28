//! Taking a project off the list (dvvkc0): `project.forget {project}`, as v2's `forget` does
//! it, the user's only (the "Projeyi kaldır" of the Projeler page, its box for the files
//! unticked; ticked is [`super::remove`]'s `project.delete`). No file is deleted: its runtime
//! file says `hidden: true`, so the project is listed no more ([`super::Projects::discover`]),
//! and making a project in its folder again brings it back as it was ([`super::make`]). The
//! answer is v2's, `{id, folder, kept: true}`; one that is not there is
//! `project_missing {project}`.

use super::write;
use super::{Projects, folders_of};
use faustian_hub_wire::HubError;
use serde_json::{Map, Value, json};
use std::path::Path;

/// The ops this module answers.
pub const OPS: [&str; 1] = ["project.forget"];

/// `project.forget`: project `project` (its id, folder or title) off the list, its files kept.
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
    if all.base.as_os_str().is_empty() {
        return Err(write::failed(
            "no home folder to keep the project's runtime in",
        ));
    }
    let file = all.base.join(&p.id).join("runtime.json");
    let (old, mut runtime) = super::start::read_runtime(&file, &p.folder);
    runtime.insert("hidden".into(), json!(true));
    super::start::save_runtime(&file, old.as_deref(), &runtime)?;
    Ok(json!({"id": p.id, "folder": p.folder.to_string_lossy(), "kept": true}))
}
