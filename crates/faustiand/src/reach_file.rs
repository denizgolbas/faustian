//! The user's reach setting ([`crate::reach::Reach`]) on disk: `<root>/reach.json`, a 0600 file
//! written through a temporary file and a rename ([`crate::private_file`]),
//! `{"v": 1, "reach": "ask" | "linked" | "all"}`. Only the app's own connection (role `ui`)
//! changes it (`reach.set`): no agent, no MCP tool and no CLI does. A file that is missing,
//! unreadable or says something else is the default (`ask`): a broken file never lets an agent
//! reach more. One that is there but cannot be read is not written over ([`SaveError::Unreadable`]):
//! it stays as it is for the user to see.

use crate::reach::Reach;
use serde_json::{Value, json};
use std::io;
use std::path::Path;

pub const FILE: &str = "reach.json";

/// What the file says: none when it is not there; an error when it is there but cannot be read
/// or says no setting.
fn read(root: &Path) -> Result<Option<Reach>, String> {
    let bytes = match std::fs::read(root.join(FILE)) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let v: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    v["reach"]
        .as_str()
        .and_then(Reach::from_word)
        .map(Some)
        .ok_or_else(|| "it says no setting (ask, linked or all)".to_string())
}

/// The setting the file says; the default when it says none.
pub fn load(root: &Path) -> Reach {
    read(root).ok().flatten().unwrap_or_default()
}

#[derive(Debug)]
pub enum SaveError {
    /// The file is there but cannot be read: it is left as it is. Why, without its content.
    Unreadable(String),
    Io(io::Error),
}

/// Writes `reach` to the file, unless one is there that cannot be read.
pub fn save(root: &Path, reach: Reach) -> Result<(), SaveError> {
    read(root).map_err(SaveError::Unreadable)?;
    let body = serde_json::to_vec_pretty(&json!({"v": 1, "reach": reach.word()}))
        .map_err(|e| SaveError::Io(e.into()))?;
    crate::private_file::write_private(&root.join(FILE), &body).map_err(SaveError::Io)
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
            // Not written over: it stays for the user to see.
            assert!(
                matches!(save(&root, Reach::All), Err(SaveError::Unreadable(_))),
                "{broken:?}"
            );
            assert_eq!(std::fs::read_to_string(root.join(FILE)).unwrap(), broken);
        }
    }
}
