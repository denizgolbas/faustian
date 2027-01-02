//! CLI-1.2: the tree built from `spec`, v2's words, every op's command, the global flags, the
//! exit table and the checked-in schema.

use faustian_cli::exit::{CliError, EXITS, code};
use faustian_cli::spec::{COMMANDS, NOUNS, V2_FORMS, V2_HIDDEN};
use faustian_cli::tree::{self, GLOBALS, parse_args};
use faustian_link::LinkError;
use faustian_proto::{CLIENT_CODES, Cli, ClientCode, ERROR_CODES, ErrorCode, OPS};
use serde_json::json;

fn argv(words: &[&str]) -> Vec<String> {
    std::iter::once("faustian")
        .chain(words.iter().copied())
        .map(str::to_string)
        .collect()
}

/// The words of `argv`'s command, as the tree reads them.
fn parse(words: &[&str]) -> Result<Vec<String>, clap::Error> {
    let m = tree::command().try_get_matches_from(tree::prepare(argv(words)))?;
    Ok(tree::words(&m).0)
}

/// `cmd`'s path with a value for each required argument.
fn filled(path: &str, args: &str) -> Vec<String> {
    let mut v: Vec<String> = path.split(' ').map(str::to_string).collect();
    for a in parse_args(args).into_iter().filter(|a| a.required) {
        if a.kind == "flag" {
            v.push(format!("--{}", a.name));
        }
        v.push(a.values.first().cloned().unwrap_or_else(|| "x".into()));
    }
    v
}

#[test]
fn the_tree_is_well_formed() {
    tree::command().debug_assert();
}

#[test]
fn every_command_parses_and_names_itself() {
    for c in COMMANDS {
        let words = filled(c.path, c.args);
        let refs: Vec<&str> = words.iter().map(String::as_str).collect();
        let got = parse(&refs).unwrap_or_else(|e| panic!("{}: {e}", c.path));
        let found = tree::canonical(&got).unwrap_or_else(|| panic!("{}: {got:?}", c.path));
        assert_eq!(found.path, c.path);
    }
    let mut paths: Vec<&str> = COMMANDS.iter().map(|c| c.path).collect();
    paths.sort_unstable();
    let n = paths.len();
    paths.dedup();
    assert_eq!(paths.len(), n, "a path is in the table twice");
}

#[test]
fn v2_words_run_what_they_stand_for() {
    for (word, path) in tree::v2_words() {
        let c = faustian_cli::spec::find(path).unwrap();
        let mut words = vec![word.to_string()];
        words.extend(
            filled(path, c.args)
                .into_iter()
                .skip(path.split(' ').count()),
        );
        let refs: Vec<&str> = words.iter().map(String::as_str).collect();
        let got = parse(&refs).unwrap_or_else(|e| panic!("{word}: {e}"));
        assert_eq!(tree::canonical(&got).map(|c| c.path), Some(path), "{word}");
    }
    assert!(
        V2_HIDDEN
            .iter()
            .all(|(w, _)| tree::v2_words().contains_key(w))
    );
    for (cases, want) in [
        (&["chats"][..], "chat list"),
        (&["send", "c1", "hi"], "chat send"),
        (&["machine", "accept", "--name", "m1"], "computer accept"),
        (&["machines"], "computer list"),
        (&["item", "add", "a title", "--size", "M"], "item create"),
        (&["item", "create", "p", "--title", "t"], "item create"),
        (&["project", "new", "--title", "p"], "project create"),
        (&["items", "--depth", "2"], "item list"),
    ] {
        let got = parse(cases).unwrap_or_else(|e| panic!("{cases:?}: {e}"));
        assert_eq!(
            tree::canonical(&got).map(|c| c.path),
            Some(want),
            "{cases:?}"
        );
    }
}

/// Every v2 form (plan/11 §12: "with the same flags") parses, with every argument v2 took and
/// with only the required ones, into the command it stands for.
#[test]
fn every_v2_form_takes_v2s_arguments() {
    for (form, args) in V2_FORMS {
        let want = COMMANDS
            .iter()
            .find(|c| c.path == *form || c.v2.contains(form))
            .unwrap_or_else(|| panic!("v2's `{form}` is no command's path or v2 form"));
        let specs = parse_args(args);
        let mut full: Vec<String> = form.split(' ').map(str::to_string).collect();
        let mut least = full.clone();
        for a in &specs {
            let value = a.values.first().cloned().unwrap_or_else(|| "x".into());
            if a.kind == "flag" {
                full.push(format!("--{}", a.name));
                if a.value.is_some() {
                    full.push(value.clone());
                }
            } else {
                full.push(value.clone());
                if a.multiple {
                    full.push(value.clone());
                }
                if a.required {
                    least.push(value);
                }
            }
        }
        for argv in [&full, &least] {
            let refs: Vec<&str> = argv.iter().map(String::as_str).collect();
            let got = parse(&refs).unwrap_or_else(|e| panic!("v2 `{}`: {e}", argv.join(" ")));
            assert_eq!(
                tree::canonical(&got).map(|c| c.path),
                Some(want.path),
                "v2 `{}`",
                argv.join(" ")
            );
        }
    }
    // Each v2 form a command names has v2's args here (or is one of v3's with no v2 command).
    for c in COMMANDS {
        for form in c.v2 {
            let known = V2_FORMS.iter().any(|(f, _)| f == form);
            let v3_only = ["rename", "history", "resume", "flag", "forget"].contains(form);
            assert!(
                known || v3_only,
                "`{form}` ({}) has no row in V2_FORMS",
                c.path
            );
        }
    }
}

#[test]
fn every_op_with_a_v2_command_has_it_in_the_tree() {
    let mut with_path = 0;
    for op in OPS {
        match op.cli {
            Cli::Path(p) | Cli::Local(p) => {
                with_path += 1;
                let words: Vec<String> = p.iter().map(|w| w.to_string()).collect();
                assert!(
                    tree::canonical(&words).is_some(),
                    "{}: `faustian {}` is not in the tree",
                    op.name,
                    p.join(" ")
                );
            }
            Cli::None(why) => assert!(!why.is_empty(), "{}: cli.none needs a reason", op.name),
        }
    }
    assert!(with_path > 0);
    let listed: usize = tree::tree_commands().iter().map(|c| c.ops.len()).sum();
    assert_eq!(listed, with_path, "help --json lists each op once");
}

#[test]
fn the_dispatch_rule_and_v2_version_flag() {
    assert_eq!(tree::prepare(argv(&["-v"])), argv(&["--version"]));
    assert_eq!(tree::prepare(argv(&["./src"])), argv(&["open", "./src"]));
    assert_eq!(
        tree::prepare(argv(&["--home", "/h", "-m", "box", "notes.md"])),
        argv(&["--home", "/h", "-m", "box", "open", "notes.md"])
    );
    assert_eq!(
        tree::prepare(argv(&["-q", "status"])),
        argv(&["-q", "status"])
    );
    // `-v` after a command is --verbose.
    assert_eq!(
        tree::prepare(argv(&["status", "-v"])),
        argv(&["status", "-v"])
    );
    for n in NOUNS {
        assert_eq!(
            tree::prepare(argv(&[n.word])),
            argv(&[n.word]),
            "{}",
            n.word
        );
    }
}

#[test]
fn a_noun_alone_runs_its_default_verb() {
    for n in NOUNS {
        let got = tree::noun_alone(&argv(&["--json", n.word]), &[n.word.to_string()]);
        match n.default {
            Some(v) => assert_eq!(got, Some(argv(&["--json", n.word, v])), "{}", n.word),
            None => assert_eq!(got, None, "{}", n.word),
        }
        if let Some(v2) = n.v2 {
            assert!(
                tree::noun_alone(&argv(&[v2]), &[v2.to_string()]).is_some() == n.default.is_some()
            );
        }
    }
}

#[test]
fn global_flags_go_before_or_after_the_command() {
    for g in GLOBALS {
        let mut flag = vec![format!("--{}", g.long)];
        if g.value.is_some() {
            // (A value every flag takes: `--json-version` takes only 1.)
            flag.push("1".into());
        }
        for words in [
            flag.iter()
                .map(String::as_str)
                .chain(["hub", "status"])
                .collect::<Vec<_>>(),
            ["hub", "status"]
                .into_iter()
                .chain(flag.iter().map(String::as_str))
                .collect(),
        ] {
            let m = tree::command()
                .try_get_matches_from(argv(&words))
                .unwrap_or_else(|e| panic!("{words:?}: {e}"));
            let (w, leaf) = tree::words(&m);
            assert_eq!(w, ["hub", "status"], "{words:?}");
            assert!(leaf.value_source(g.long).is_some(), "{words:?}");
        }
        if let Some(s) = g.short {
            let mut words = vec![format!("-{s}")];
            if g.value.is_some() {
                words.push("x".into());
            }
            words.push("status".into());
            let refs: Vec<&str> = words.iter().map(String::as_str).collect();
            assert!(parse(&refs).is_ok(), "{words:?}");
        }
    }
    let specs = tree::global_specs();
    for (name, env) in [
        ("json", "FAUSTIAN_JSON"),
        ("json-version", "FAUSTIAN_JSON_VERSION"),
        ("machine", "FAUSTIAN_MACHINE"),
        ("host", "FAUSTIAN_HOST"),
        ("home", "FAUSTIAN_HOME"),
        ("socket", "FAUSTIAN_SOCKET"),
        ("timeout", "FAUSTIAN_TIMEOUT"),
        ("launch", "FAUSTIAN_LAUNCH"),
        ("no-start", "FAUSTIAN_NO_START"),
    ] {
        let s = specs.iter().find(|s| s.name == name).unwrap();
        assert_eq!(s.env, Some(env), "{name}");
    }
}

#[test]
fn global_read_gives_each_flag() {
    let m = tree::command()
        .try_get_matches_from(argv(&[
            "--json",
            "--fields",
            "key,account.label",
            "-q",
            "--no-color",
            "-m",
            "box",
            "-H",
            "unix:///tmp/h.sock",
            "--home",
            "/tmp/R",
            "--socket",
            "/tmp/s.sock",
            "--timeout",
            "1.5",
            "--launch",
            "--launch-timeout",
            "9",
            "--no-start",
            "-y",
            "status",
            "-vv",
        ]))
        .unwrap();
    let (_, leaf) = tree::words(&m);
    let env = |k: &str| match k {
        "FAUSTIAN_CHAT" => Some("w1:c1".to_string()),
        "FAUSTIAN_TOKEN" => Some("t".to_string()),
        _ => None,
    };
    let g = faustian_cli::ctx::Global::read(leaf, &env).unwrap();
    assert!(g.json && g.quiet && g.no_color && !g.color && g.launch && g.no_start && g.yes);
    assert_eq!(g.fields.unwrap().0.len(), 2);
    assert_eq!(g.machine.as_deref(), Some("box"));
    assert_eq!(g.host.as_deref(), Some("unix:///tmp/h.sock"));
    assert_eq!(g.home.unwrap().to_str(), Some("/tmp/R"));
    assert_eq!(g.socket.unwrap().to_str(), Some("/tmp/s.sock"));
    assert_eq!(g.timeout, Some(std::time::Duration::from_millis(1500)));
    assert_eq!(g.launch_timeout, std::time::Duration::from_secs(9));
    assert_eq!(g.verbose, 2);
    assert_eq!(g.chat.as_deref(), Some("w1:c1"));
    assert_eq!(g.token.as_deref(), Some("t"));

    let bad = |words: &[&str]| {
        let m = tree::command().try_get_matches_from(argv(words)).unwrap();
        let (_, leaf) = tree::words(&m);
        faustian_cli::ctx::Global::read(leaf, &|_| None)
            .unwrap_err()
            .exit
    };
    assert_eq!(bad(&["--json-version", "2", "status"]), code::USAGE);
    assert_eq!(bad(&["--timeout", "soon", "status"]), code::USAGE);
    assert_eq!(bad(&["--fields", "a..b", "status"]), code::USAGE);
}

#[test]
fn host_urls() {
    use faustian_cli::ctx::host_target;
    use faustian_link::Target;
    assert!(
        matches!(host_target("unix:///tmp/h.sock"), Ok(Target::Socket(p)) if p.to_str() == Some("/tmp/h.sock"))
    );
    assert!(
        matches!(host_target("npipe:////./pipe/faustian-x"), Ok(Target::Pipe(p)) if p == r"\\.\pipe\faustian-x")
    );
    assert!(matches!(
        host_target("ssh://me@box:2222"),
        Ok(Target::Ssh(_))
    ));
    for bad in ["tcp://x", "unix://rel", "npipe://x", "box"] {
        assert_eq!(host_target(bad).unwrap_err().exit, code::USAGE, "{bad}");
    }
}

/// The row of `exit` in the table.
fn row(exit: i32) -> &'static [&'static str] {
    EXITS
        .iter()
        .find(|(c, _, _)| *c == exit)
        .unwrap_or_else(|| panic!("no row for exit {exit}"))
        .1
}

#[test]
fn every_hub_error_code_has_its_exit_and_word() {
    for (name, word, exit) in ERROR_CODES {
        let code: ErrorCode = serde_json::from_value(json!(name)).unwrap();
        let detail = word
            .contains("{what}")
            .then(|| json!({"what": "chat"}).as_object().cloned().unwrap());
        let e = CliError::from(LinkError::Hub {
            code: Some(code),
            message: format!("{name} happened"),
            detail,
            retry_after_ms: Some(250),
        });
        let want = word.replace("{what}", "chat");
        assert_eq!((e.code.as_str(), e.exit), (want.as_str(), *exit), "{name}");
        assert!(
            row(*exit).contains(&e.code.as_str()),
            "{name}: {} not in row {exit}",
            e.code
        );
        assert_eq!(e.message, format!("{name} happened"));
        assert_eq!(e.detail.unwrap()["retryAfterMs"], 250);
    }
    // No `what`: the word is `not-found`.
    let e = CliError::hub(ErrorCode::NotFound, "gone", None);
    assert_eq!((e.code.as_str(), e.exit), ("not-found", code::NOT_FOUND));
    // A code this build does not know reads as failed.
    let e = CliError::from(LinkError::Hub {
        code: None,
        message: "new".into(),
        detail: None,
        retry_after_ms: None,
    });
    assert_eq!((e.code.as_str(), e.exit), ("failed", code::FAILED));
}

#[test]
fn every_client_state_has_its_exit_and_word() {
    for (word, exit) in CLIENT_CODES {
        assert!(row(*exit).contains(word), "{word}: not in row {exit}");
    }
    for c in [
        ClientCode::NotRunning,
        ClientCode::Disconnected,
        ClientCode::WrongOwner,
        ClientCode::Interrupted,
    ] {
        let e = CliError::client(c, "x");
        assert!(row(e.exit).contains(&e.code.as_str()), "{c:?}");
    }
    for (e, word, exit) in [
        (LinkError::NotRunning("no socket".into()), "not-running", 3),
        (LinkError::Disconnected("eof".into()), "disconnected", 3),
        (LinkError::Timeout("call".into()), "timeout", 124),
    ] {
        let c = CliError::from(e);
        assert_eq!((c.code.as_str(), c.exit), (word, exit));
    }
    for (c, _, _) in EXITS {
        assert!(
            [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 124, 130].contains(c),
            "{c} is not in plan/11 §4.4"
        );
    }
    assert_eq!(EXITS.len(), 16);
}

#[test]
fn the_checked_in_schema_is_what_this_build_generates() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../schema/cli-output.v1.json"
    );
    let file = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    assert!(
        file == faustian_cli::docs::cli_output_schema_text(),
        "schema/cli-output.v1.json is stale: run `cargo run -p faustian-cli -- schema > schema/cli-output.v1.json`"
    );
    let v: serde_json::Value = serde_json::from_str(&file).unwrap();
    assert_eq!(v["$schema"], "https://json-schema.org/draft/2020-12/schema");
    for t in [
        "error",
        "event",
        "call",
        "version",
        "help",
        "status",
        "hub.status",
        "schema",
    ] {
        assert!(v["$defs"][t].is_object(), "{t}");
        assert!(
            v["oneOf"]
                .as_array()
                .unwrap()
                .contains(&json!({"$ref": format!("#/$defs/{t}")})),
            "{t}"
        );
    }
    assert_eq!(v["$defs"]["envelope"]["properties"]["v"]["const"], 1);
    assert_eq!(v["$defs"]["error"]["properties"]["ok"]["const"], false);
}

/// The help names no data root's path: the default comes from `Root::from_env` at run time (a
/// channel, a platform), so a fixed `~/.faustian-…` would be wrong somewhere, and the golden
/// files would depend on the machine.
#[test]
fn help_names_no_data_root_path() {
    for g in GLOBALS {
        assert!(
            !g.help.contains("~/") && !g.help.contains(".faustian"),
            "--{}: {}",
            g.long,
            g.help
        );
    }
}
