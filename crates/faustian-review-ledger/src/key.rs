//! The project key: the folder under the review root that holds one project's ledger
//! (plan/04-deep §4.1; schema `x-ledger.projectKey`).

use sha2::{Digest, Sha256};
use std::path::Path;

/// The first 16 hex digits of the sha256 of the canonical root's UTF-8 bytes.
pub fn project_key(canonical_root: &str) -> String {
    let digest = Sha256::digest(canonical_root.as_bytes());
    digest[..8].iter().map(|b| format!("{b:02x}")).collect()
}

/// `\\?\C:\x` → `C:\x` and `\\?\UNC\server\share` → `\\server\share`: the spelling Node's
/// `fs.realpathSync.native` gives, which the hub hashes.
fn without_verbatim(path: &str) -> String {
    if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = path.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        path.to_string()
    }
}

/// A project root as the hub spells it before hashing: symbolic links resolved, as the system
/// spells it. The folder must exist.
pub fn canonical_root(root: &Path) -> std::io::Result<String> {
    let real = std::fs::canonicalize(root)?;
    let text = real.to_string_lossy();
    Ok(if cfg!(windows) {
        without_verbatim(&text)
    } else {
        text.into_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_is_the_start_of_the_sha256() {
        // printf %s /work/project | shasum -a 256
        assert_eq!(project_key("/work/project"), "65d80d2c48b3d23b");
        assert_eq!(project_key("").len(), 16);
    }

    #[test]
    fn the_verbatim_prefix_is_dropped() {
        assert_eq!(without_verbatim(r"\\?\C:\work\project"), r"C:\work\project");
        assert_eq!(without_verbatim(r"\\?\UNC\box\share\p"), r"\\box\share\p");
        assert_eq!(without_verbatim(r"C:\work"), r"C:\work");
        assert_eq!(without_verbatim("/work"), "/work");
    }
}
