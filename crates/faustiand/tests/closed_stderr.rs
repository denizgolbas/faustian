//! The hub with its stderr closed (the terminal or the process that started it gone): what it
//! would have said goes nowhere and its exit code is the one it means, not a panic's (101).
//!
//! The real `~/.faustian` is never reached: `--home` and HOME are scratch folders.

use std::process::{Command, Stdio};

/// `faustiand` run with `args` (after `--home <scratch>/root`), its stderr a pipe whose reading
/// end is closed before it starts; its exit code.
fn exit_with_stderr_closed(home: &std::path::Path, args: &[&str]) -> Option<i32> {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let out = Command::new(env!("CARGO_BIN_EXE_faustiand"))
        .arg("--home")
        .arg(home.join("root"))
        .args(args)
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env_remove("FAUSTIAN_HOME")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(writer)
        .output()
        .unwrap();
    out.status.code()
}

#[test]
fn a_hub_whose_stderr_is_closed_exits_with_its_own_code() {
    let home = tempfile::tempdir().unwrap();
    // Its usage, said to the closed stderr.
    assert_eq!(
        exit_with_stderr_closed(home.path(), &["--no-such-flag"]),
        Some(2)
    );
    // A data root that cannot be made (a file is in its place): "cannot start", then 1.
    std::fs::write(home.path().join("root"), b"not a folder").unwrap();
    assert_eq!(exit_with_stderr_closed(home.path(), &[]), Some(1));
}
