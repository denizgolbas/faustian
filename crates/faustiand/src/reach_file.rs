//! The user's reach setting ([`crate::reach::Reach`]) on disk: `<root>/reach.json`, a 0600 file
//! written through a temporary file and a rename, `{"v": 1, "reach": "ask" | "linked" | "all"}`.
//! Only the app's own connection (role `ui`) changes it (`reach.set`): no agent, no MCP tool and
//! no CLI does. A file that is missing, unreadable or says something else is the default (`ask`):
//! a broken file never lets an agent reach more.

use crate::reach::Reach;
use serde_json::{Value, json};
use std::io::{self, Write};
use std::path::Path;

pub const FILE: &str = "reach.json";

/// The setting the file says; the default when it says none.
pub fn load(root: &Path) -> Reach {
    std::fs::read(root.join(FILE))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v["reach"].as_str().and_then(Reach::from_word))
        .unwrap_or_default()
}

/// Writes `reach` to the file.
pub fn save(root: &Path, reach: Reach) -> io::Result<()> {
    let body = serde_json::to_vec_pretty(&json!({"v": 1, "reach": reach.word()}))?;
    faustian_hub_life::paths::ensure_private_dir(root)?;
    let tmp = root.join(format!("{FILE}.{}.tmp", std::process::id()));
    match std::fs::remove_file(&tmp) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    {
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            o.mode(0o600);
        }
        let mut f = o.open(&tmp)?;
        f.write_all(&body)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, root.join(FILE)).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_is_kept_and_a_broken_file_is_the_default() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        assert_eq!(load(&root), Reach::Ask);
        save(&root, Reach::All).unwrap();
        assert_eq!(load(&root), Reach::All);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(root.join(FILE))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        save(&root, Reach::Linked).unwrap();
        assert_eq!(load(&root), Reach::Linked);
        for broken in ["", "{", r#"{"reach": "everything"}"#, r#"{"reach": 1}"#] {
            std::fs::write(root.join(FILE), broken).unwrap();
            assert_eq!(load(&root), Reach::Ask, "{broken:?}");
        }
    }
}
