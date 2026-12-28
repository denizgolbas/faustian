//! Where an agent may have a folder for what it does in another place than its own: a chat it
//! starts (`start_agent`, `crate::hub`'s team ops) or a project it makes (`create_project`,
//! [`crate::projects::make`]). One rule, so the two never part: its own folder, one inside it
//! (when its own is not the computer's root or the home), or a known folder itself (one the
//! hub's chats work in, that it may reach); never Faustian's own data ([`Never`]), nor the root or
//! the home unless that is its own folder. Each caller says a refusal in its own words.

use std::path::{Path, PathBuf};

/// The places an agent is held back from: Faustian's own data (the data root, `~/.faustian*`:
/// the accounts' sign-ins are there; but for the worktrees the hub made for chats,
/// `worktrees/<one>` in the data root), never; and the broad places (the computer's root, the
/// user's home itself), only as the agent's own folder, not what is inside them.
pub struct Never {
    home: Option<PathBuf>,
    data: PathBuf,
}

impl Never {
    /// With the real paths of `home` and the data root `data`.
    pub fn new(home: Option<&Path>, data: &Path) -> Self {
        Never {
            home: home.and_then(|h| std::fs::canonicalize(h).ok()),
            data: std::fs::canonicalize(data).unwrap_or_else(|_| data.to_path_buf()),
        }
    }

    /// Whether the real path `real` is Faustian's own data.
    pub fn data(&self, real: &Path) -> bool {
        let worktrees = self.data.join("worktrees");
        if real.starts_with(&worktrees) && real != worktrees {
            return false;
        }
        if real.starts_with(&self.data) {
            return true;
        }
        self.home
            .as_ref()
            .and_then(|h| real.strip_prefix(h).ok())
            .and_then(|rest| rest.components().next())
            .is_some_and(|c| c.as_os_str().to_string_lossy().starts_with(".faustian"))
    }

    /// Whether the real path `real` is the computer's root or the home itself.
    pub fn broad(&self, real: &Path) -> bool {
        real.parent().is_none() || self.home.as_deref() == Some(real)
    }
}

/// Why a folder is not the agent's to have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outside {
    /// Faustian's own data.
    Data,
    /// The computer's root or the home, and not the agent's own folder.
    Broad,
    /// Neither its folder, one inside it, nor a known folder.
    Elsewhere,
}

/// Whether the real path `real` is the agent's to have, for an agent working in `base`, with
/// the `known` folders (each compared by its real path).
pub fn check(base: &Path, real: &Path, known: &[String], never: &Never) -> Result<(), Outside> {
    if never.data(real) {
        return Err(Outside::Data);
    }
    let real_base = std::fs::canonicalize(base).ok();
    if real_base.as_deref() == Some(real) {
        return Ok(());
    }
    if never.broad(real) {
        return Err(Outside::Broad);
    }
    let in_base = real_base.is_some_and(|b| !never.broad(&b) && real.starts_with(b));
    let known = || {
        known
            .iter()
            .filter(|k| !k.is_empty())
            .any(|k| std::fs::canonicalize(k).is_ok_and(|k| k == real))
    };
    if !in_base && !known() {
        return Err(Outside::Elsewhere);
    }
    Ok(())
}
