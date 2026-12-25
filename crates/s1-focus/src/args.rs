//! The binary's arguments. Pure, so they are tested on every OS.

use std::{path::PathBuf, time::Duration};

use crate::{
    keymap::{BUILTIN, DEFAULT},
    mutate::Mutation,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    /// The built-in key table to run with; `klavye` (the one in force) unless named.
    pub keys: String,
    /// A key table file to run with instead: a changed row needs no rebuild.
    pub keys_file: Option<PathBuf>,
    /// Run the scripted focus test, then quit with its verdict as the exit code.
    pub focus_test: bool,
    /// The caller knows that on Linux and Windows the focus test presses real keys and moves
    /// the pointer through the OS, so it belongs in a session of its own (a CI runner, Xvfb).
    /// Required with `--focus-test` there; macOS hands its keys to its own window only.
    pub real_keys: bool,
    /// macOS: never show or focus the window (the hidden mode of UI-S1.1).
    pub hidden: bool,
    /// Quit after this long whatever happened.
    pub exit_after: Option<Duration>,
    /// Write the focus test's report here as JSON.
    pub out: Option<PathBuf>,
    /// Test only (cargo feature `test-hooks`): break the handover on purpose.
    pub mutate: Option<Mutation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Run(Args),
    /// `--list-keys`: the names of the built-in key tables.
    ListKeys,
    /// `--list-faults` (test-hooks): `fault|check that must go red`, one per line.
    ListFaults,
}

pub fn usage() -> String {
    let names: Vec<&str> = BUILTIN.iter().map(|(name, _)| *name).collect();
    format!(
        "usage: faustian-focus [--keys <{}> | --keys-file FILE] [--focus-test [--real-keys]] [--hidden]\n\
         \x20                     [--exit-after-ms N] [--out FILE]\n       faustian-focus --list-keys\n\
         The key table is data: --keys names a built-in one (default {DEFAULT}, the one in force), --keys-file\n\
         reads one from a JSON file in the format of crates/s1-focus/keys/.\n\
         --focus-test presses keys. On Linux and Windows they are real key presses and pointer moves through the OS\n\
         (XTEST, SendInput) and go to whatever has the keyboard: run it only in a session of its own (a CI runner,\n\
         Xvfb) and say so with --real-keys. On macOS the keys are events for the app's own window (use --hidden).",
        names.join("|")
    )
}

pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut out = Args {
        keys: DEFAULT.into(),
        keys_file: None,
        focus_test: false,
        real_keys: false,
        hidden: false,
        exit_after: None,
        out: None,
        mutate: None,
    };
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--list-keys" => return Ok(Command::ListKeys),
            #[cfg(feature = "test-hooks")]
            "--list-faults" => return Ok(Command::ListFaults),
            "--keys" => {
                let name = it.next().ok_or("--keys needs a key table name")?;
                if !BUILTIN.iter().any(|(n, _)| *n == name) {
                    return Err(format!("unknown key table: {name}"));
                }
                out.keys = name;
            }
            "--keys-file" => {
                out.keys_file = Some(it.next().ok_or("--keys-file needs a file")?.into());
            }
            "--focus-test" => out.focus_test = true,
            "--real-keys" => out.real_keys = true,
            "--hidden" => out.hidden = true,
            "--exit-after-ms" => {
                let value = it.next().ok_or("--exit-after-ms needs a number")?;
                let ms: u64 = value
                    .parse()
                    .map_err(|_| format!("bad --exit-after-ms: {value}"))?;
                out.exit_after = Some(Duration::from_millis(ms));
            }
            "--out" => out.out = Some(it.next().ok_or("--out needs a file")?.into()),
            #[cfg(feature = "test-hooks")]
            "--mutate" => {
                let name = it.next().ok_or("--mutate needs a fault name")?;
                out.mutate =
                    Some(Mutation::parse(&name).ok_or_else(|| format!("unknown fault: {name}"))?);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(Command::Run(out))
}

/// Why this run must not start, if so: the focus test on an OS where its keys are real ones,
/// without `--real-keys`.
pub fn refuses(args: &Args, real_key_os: bool) -> Option<&'static str> {
    (args.focus_test && real_key_os && !args.real_keys).then_some(
        "--focus-test presses real keys and moves the pointer through the OS here; run it only \
         in a session of its own (a CI runner, Xvfb) and pass --real-keys",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(v: &[&str]) -> Result<Command, String> {
        parse_args(v.iter().map(|x| x.to_string()))
    }

    #[test]
    fn the_key_table_is_named_or_the_one_in_force() {
        let Command::Run(args) = parse(&[]).unwrap() else {
            panic!("not a run");
        };
        assert_eq!((args.keys.as_str(), args.keys_file), ("klavye", None));
        assert!(parse(&["--keys"]).is_err());
        assert!(
            parse(&["--keys", "qwerty"])
                .unwrap_err()
                .contains("unknown key table")
        );
        for (name, _) in BUILTIN {
            assert!(usage().contains(name));
            let Command::Run(args) = parse(&["--keys", name]).unwrap() else {
                panic!("not a run");
            };
            assert_eq!(args.keys, name);
            assert!(!args.focus_test && !args.hidden);
        }
        let Command::Run(args) = parse(&["--keys-file", "my.json"]).unwrap() else {
            panic!("not a run");
        };
        assert_eq!(args.keys_file, Some("my.json".into()));
        assert!(parse(&["--keys-file"]).is_err());
        assert_eq!(parse(&["--list-keys"]), Ok(Command::ListKeys));
    }

    #[test]
    fn parses_the_flags() {
        let Command::Run(args) = parse(&[
            "--keys",
            "klavye",
            "--focus-test",
            "--hidden",
            "--exit-after-ms",
            "1500",
            "--out",
            "r.json",
        ])
        .unwrap() else {
            panic!("not a run");
        };
        assert!(args.focus_test && args.hidden);
        assert_eq!(args.exit_after, Some(Duration::from_millis(1500)));
        assert_eq!(args.out, Some("r.json".into()));
        assert!(parse(&["--keys", "klavye", "--exit-after-ms", "soon"]).is_err());
        assert!(parse(&["--keys", "klavye", "--nope"]).is_err());
    }

    /// The fault switches exist only in a `test-hooks` build.
    #[test]
    fn faults_only_with_test_hooks() {
        let mutate = parse(&["--keys", "plan03", "--mutate", "no-leave"]);
        let list = parse(&["--list-faults"]);
        #[cfg(feature = "test-hooks")]
        {
            assert!(matches!(mutate, Ok(Command::Run(a)) if a.mutate == Some(Mutation::NoLeave)));
            assert_eq!(list, Ok(Command::ListFaults));
            assert!(parse(&["--keys", "plan03", "--mutate", "nope"]).is_err());
        }
        #[cfg(not(feature = "test-hooks"))]
        {
            assert_eq!(mutate, Err("unknown argument: --mutate".into()));
            assert_eq!(list, Err("unknown argument: --list-faults".into()));
        }
    }
}
