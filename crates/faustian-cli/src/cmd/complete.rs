//! `faustian completion <shell>` and the engine its scripts call, `faustian __complete chats|accounts`
//! (rfmv8x, HUB-35). The scripts are v2's: the command words (v2's and v3's), a chat's nickname
//! after a command that takes one, an account after `--account`, a folder after `--folder`.

use crate::cmd::read::value;
use crate::ctx::Ctx;
use crate::docs::CompletionDoc;
use crate::exit::{CliError, code};
use crate::spec::{COMMANDS, V2_FORMS};
use clap::ArgMatches;
use serde_json::{Value, json};
use std::time::Duration;

/// How long `__complete` waits for the hub: a shell waits for it at each Tab.
const COMPLETE_WAIT: Duration = Duration::from_millis(1500);

/// Every command word: v2's first (its order), then v3's nouns and commands.
fn words() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    let mut add = |w: &'static str| {
        if !w.starts_with("__") && !out.contains(&w) {
            out.push(w);
        }
    };
    for (form, _) in V2_FORMS {
        add(form.split(' ').next().unwrap_or(form));
    }
    for w in ["open", "completion", "help"] {
        add(w);
    }
    for c in COMMANDS.iter().filter(|c| !c.hidden) {
        add(c.path.split(' ').next().unwrap_or(c.path));
    }
    out
}

/// v2's one-word commands whose first argument is a chat.
fn chat_words() -> Vec<&'static str> {
    V2_FORMS
        .iter()
        .filter(|(form, args)| {
            !form.contains(' ') && (args.starts_with("<chat>") || args.starts_with("[chat]"))
        })
        .map(|(form, _)| *form)
        .collect()
}

fn zsh() -> String {
    format!(
        r#"#compdef faustian
# Faustian: eval "$(faustian completion zsh)" in ~/.zshrc, after compinit.
_faustian() {{
  local -a names
  if (( CURRENT == 2 )); then
    compadd -- {words}
    _files
    return
  fi
  case "${{words[CURRENT-1]}}" in
    --account) names=("${{(@f)$(faustian __complete accounts 2>/dev/null)}}"); compadd -- ${{names}}; return ;;
    --folder|--attach) _files; return ;;
  esac
  case "${{words[2]}}" in
    {chats})
      if (( CURRENT == 3 )); then
        names=("${{(@f)$(faustian __complete chats 2>/dev/null)}}")
        compadd -- ${{names}}
      fi ;;
    completion) compadd zsh bash fish ;;
    open) _files -/ ;;
  esac
}}
compdef _faustian faustian
"#,
        words = words().join(" "),
        chats = chat_words().join("|"),
    )
}

fn bash() -> String {
    format!(
        r#"# Faustian: eval "$(faustian completion bash)" in ~/.bashrc.
_faustian() {{
  local cur="${{COMP_WORDS[COMP_CWORD]}}" prev="${{COMP_WORDS[COMP_CWORD-1]}}"
  if [ "$COMP_CWORD" -eq 1 ]; then
    COMPREPLY=($(compgen -W "{words}" -- "$cur"))
    return
  fi
  case "$prev" in
    --account) COMPREPLY=($(compgen -W "$(faustian __complete accounts 2>/dev/null | tr ' ' '_')" -- "$cur")); return ;;
    --folder|--attach) COMPREPLY=($(compgen -f -- "$cur")); return ;;
  esac
  case "${{COMP_WORDS[1]}}" in
    {chats})
      if [ "$COMP_CWORD" -eq 2 ]; then
        COMPREPLY=($(compgen -W "$(faustian __complete chats 2>/dev/null | awk '{{print $NF}}')" -- "$cur"))
      fi ;;
    completion) COMPREPLY=($(compgen -W "zsh bash fish" -- "$cur")) ;;
  esac
}}
complete -o default -F _faustian faustian
"#,
        words = words().join(" "),
        chats = chat_words().join("|"),
    )
}

fn fish() -> String {
    format!(
        r#"# Faustian: faustian completion fish > ~/.config/fish/completions/faustian.fish
complete -c faustian -f
complete -c faustian -n "__fish_use_subcommand" -a "{words}"
complete -c faustian -n "__fish_seen_subcommand_from {chats}" -a "(faustian __complete chats 2>/dev/null)"
complete -c faustian -n "__fish_seen_subcommand_from completion" -a "zsh bash fish"
complete -c faustian -l account -x -a "(faustian __complete accounts 2>/dev/null)"
complete -c faustian -l folder -r -a "(__fish_complete_directories)"
complete -c faustian -l json -d "JSON output"
"#,
        words = words().join(" "),
        chats = chat_words().join(" "),
    )
}

/// `faustian completion zsh|bash|fish`: the script, on stdout.
pub fn completion(ctx: &mut Ctx, m: &ArgMatches) -> Result<i32, CliError> {
    let shell = value(m, "shell").unwrap_or_default();
    let script = match shell.as_str() {
        "zsh" => zsh(),
        "bash" => bash(),
        "fish" => fish(),
        "" => return Err(CliError::usage("completion takes zsh, bash or fish")),
        other => {
            return Err(CliError::not_available(format!(
                "completion for {other} is not in this build yet; zsh, bash and fish are"
            )));
        }
    };
    let doc = CompletionDoc { shell, script };
    ctx.out.doc(&doc, |w| w.write_all(doc.script.as_bytes()))?;
    Ok(code::OK)
}

/// `faustian __complete chats|accounts`: the chats' nicknames or the accounts' labels, one a
/// line. Quick and quiet: no hub, an error or a slow answer prints nothing, and it always
/// exits 0 (a shell shows no error at a Tab).
pub fn complete(ctx: &mut Ctx, m: &ArgMatches) -> Result<i32, CliError> {
    let what = m
        .try_get_many::<String>("words")
        .ok()
        .flatten()
        .and_then(|mut w| w.next().cloned())
        .unwrap_or_default();
    let (op, list_key, field) = match what.as_str() {
        "chats" => ("chats.list", "chats", "nickname"),
        "accounts" => ("accounts.list", "accounts", "label"),
        _ => return Ok(code::OK),
    };
    ctx.global.timeout = Some(COMPLETE_WAIT);
    let Ok(data) = ctx.call(op, json!({})) else {
        return Ok(code::OK);
    };
    let rows = match data {
        Value::Array(a) => a,
        Value::Object(mut o) => match o.remove(list_key) {
            Some(Value::Array(a)) => a,
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    let mut out = String::new();
    for r in rows {
        if let Some(s) = r.get(field).and_then(Value::as_str) {
            out.push_str(s);
            out.push('\n');
        }
    }
    let _ = ctx.out.text(&out);
    Ok(code::OK)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_script_asks_for_chats_and_knows_v2s_words() {
        let all = words();
        for w in [
            "status", "chats", "show", "follow", "send", "allow", "start",
        ] {
            assert!(all.contains(&w), "{w} in {all:?}");
        }
        assert!(
            all.contains(&"chat") && all.contains(&"perm"),
            "v3's nouns: {all:?}"
        );
        for script in [zsh(), bash(), fish()] {
            assert!(script.contains("faustian __complete chats"), "{script}");
            assert!(script.contains(&all.join(" ")), "{script}");
        }
        assert!(chat_words().contains(&"follow"));
        assert!(chat_words().contains(&"permissions"));
        assert!(!chat_words().contains(&"chats"));
    }
}
