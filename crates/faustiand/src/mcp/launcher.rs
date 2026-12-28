//! The command an MCP client outside Faustian runs (HUB-31; v2's `~/.faustian/bin/faustian-mcp`):
//! `R/bin/faustian-mcp`, on Windows `R\bin\faustian-mcp.cmd`. The hub writes it at each start,
//! so the command a client keeps runs the current build wherever it is. It holds only this
//! executable's path and its `mcp --home R` call: no token (the client sets
//! `FAUSTIAN_MCP_TOKEN` itself), no account's data. Owner-only (0700, its folder 0700), written
//! whole and only when it changed.

use std::io;
use std::path::{Path, PathBuf};

/// The command's file name.
pub const NAME: &str = if cfg!(windows) {
    "faustian-mcp.cmd"
} else {
    "faustian-mcp"
};

/// Where the command of the data root `root` is.
pub fn path(root: &Path) -> PathBuf {
    root.join("bin").join(NAME)
}

/// What a client runs for the data root `root`: the command, or on Windows `cmd /c` with it (most
/// clients there cannot start a batch file on their own; v2's `run()`). The settings to paste
/// are made of these.
pub fn run_of(root: &Path) -> (String, Vec<String>) {
    let at = path(root).to_string_lossy().into_owned();
    if cfg!(windows) {
        ("cmd".into(), vec!["/c".into(), at])
    } else {
        (at, vec![])
    }
}

/// What the command says above its call (v2's words).
const ABOUT: [&str; 3] = [
    "The Faustian MCP server, for MCP clients outside Faustian. Faustian writes this file each time",
    "it starts, so it runs the current build. Set FAUSTIAN_MCP_TOKEN to the token that",
    "\"Faustian: Connect An MCP Client\" gave.",
];

/// The Unix command: `exe mcp --home root`, each path in single quotes (a `'` in it closed,
/// escaped and opened again), the client's arguments after.
pub fn sh_text(exe: &Path, root: &Path) -> String {
    let quote = |p: &Path| format!("'{}'", p.to_string_lossy().replace('\'', r"'\''"));
    let mut lines = vec!["#!/bin/sh".to_string()];
    lines.extend(ABOUT.iter().map(|l| format!("# {l}")));
    lines.push(format!(
        "exec {} mcp --home {} \"$@\"",
        quote(exe),
        quote(root)
    ));
    lines.push(String::new());
    lines.join("\n")
}

/// The Windows command: `"exe" mcp --home "root"`, each path in double quotes (a Windows path
/// has none in it; spaces, `&`, `^` and `(` are plain inside them) with `%` doubled (a batch
/// file expands `%…%` even there), the client's arguments after.
pub fn cmd_text(exe: &Path, root: &Path) -> String {
    let quote = |p: &Path| format!("\"{}\"", p.to_string_lossy().replace('%', "%%"));
    let mut lines = vec!["@echo off".to_string()];
    lines.extend(ABOUT.iter().map(|l| format!("rem {l}")));
    lines.push(format!("{} mcp --home {} %*", quote(exe), quote(root)));
    lines.push(String::new());
    lines.join("\r\n")
}

/// Writes the command of `root` for the executable `exe` (this platform's kind), unless it says
/// that already; where it is.
pub fn write(root: &Path, exe: &Path) -> io::Result<PathBuf> {
    let at = path(root);
    let text = if cfg!(windows) {
        cmd_text(exe, root)
    } else {
        sh_text(exe, root)
    };
    if std::fs::read(&at).ok().as_deref() != Some(text.as_bytes()) {
        crate::private_file::write_private_as(&at, text.as_bytes(), 0o700)?;
    }
    Ok(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unix_command_quotes_its_paths_and_passes_the_clients_arguments() {
        let text = sh_text(
            Path::new("/Applications/My Apps/it's/faustian-app"),
            Path::new("/Users/a b/.faustian-preview"),
        );
        let last = text.lines().last().unwrap();
        assert_eq!(
            last,
            r#"exec '/Applications/My Apps/it'\''s/faustian-app' mcp --home '/Users/a b/.faustian-preview' "$@""#
        );
        assert!(text.starts_with("#!/bin/sh\n# The Faustian MCP server"));
        assert!(text.ends_with('\n'));
    }

    #[test]
    fn the_windows_command_quotes_paths_with_spaces_and_keeps_a_percent_sign() {
        let text = cmd_text(
            Path::new(r"C:\Program Files\Faustian (x) & 100%\faustian-app.exe"),
            Path::new(r"C:\Users\A B\.faustian-preview"),
        );
        let lines: Vec<&str> = text.split("\r\n").collect();
        assert_eq!(lines[0], "@echo off");
        assert!(
            lines[1..4].iter().all(|l| l.starts_with("rem ")),
            "{lines:?}"
        );
        assert_eq!(
            lines[4],
            r#""C:\Program Files\Faustian (x) & 100%%\faustian-app.exe" mcp --home "C:\Users\A B\.faustian-preview" %*"#
        );
        assert_eq!(lines[5], "", "ends with a line break");
        assert!(!text.replace("\r\n", "").contains('\n'), "CRLF only");
    }

    #[test]
    fn the_command_is_written_whole_the_users_only_and_again_only_when_it_changed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("r");
        let at = write(&root, Path::new("/opt/one/faustian-app")).unwrap();
        assert_eq!(at, root.join("bin").join(NAME));
        let first = std::fs::read_to_string(&at).unwrap();
        assert!(first.contains("one"), "{first}");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&at), 0o700);
            assert_eq!(mode(at.parent().unwrap()), 0o700);
        }
        // The same build again: not written (its time stays).
        let made = std::fs::metadata(&at).unwrap().modified().unwrap();
        let ino = file_id(&at);
        write(&root, Path::new("/opt/one/faustian-app")).unwrap();
        assert_eq!(std::fs::metadata(&at).unwrap().modified().unwrap(), made);
        assert_eq!(file_id(&at), ino);
        // A build elsewhere: the command follows it.
        write(&root, Path::new("/opt/two/faustian-app")).unwrap();
        let now = std::fs::read_to_string(&at).unwrap();
        assert!(now.contains("two") && !now.contains("one"), "{now}");
        let left: Vec<_> = std::fs::read_dir(at.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left, [NAME], "no temporary file is left");
    }

    #[cfg(unix)]
    fn file_id(p: &Path) -> u64 {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata(p).unwrap().ino()
    }

    #[cfg(not(unix))]
    fn file_id(_: &Path) -> u64 {
        0
    }
}
