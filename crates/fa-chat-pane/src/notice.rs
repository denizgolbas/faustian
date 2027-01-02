//! A notice of the hub's in the user's language (h5mf9j). faustiand writes a notice's `text` in
//! English and, beside it, a stable `code` with `args`, its variable parts by name (the codes:
//! `NoticeItem` in `schema/chat-items.json`). The page gets the line for the code in the
//! language of [`crate::outcome::language`]; a notice with no code, with one this pane does not
//! know, or with an arg missing keeps the hub's text. English is the hub's own line, but for
//! the account's limit, whose time the pane says as the chat's last line does.

use jiff::{Timestamp, tz::TimeZone};
use serde_json::Value;

use crate::outcome::{Lang, language, opens_at};

/// `item` as the page gets it: a notice's `text` in the user's language when its code is known.
/// An agent that did not start says why in short, and what to do; the agent's own words are its
/// `detail`, under a closed "Ayrıntı" (`detailLabel`) on the page. So are the agent's words of a
/// sign-in it refused (`sign_in_needed`, `sign_in_again`: `error`). A notice that asks for a
/// command in a terminal has it as `command` too, to copy.
pub fn for_page(item: &Value) -> Value {
    let mut out = item.clone();
    // The command a notice asks to run in a terminal, on its own under the line with a
    // "Kopyala" (the page's `copyCode`): to install, to sign in, to reinstall the adapter.
    let command = match item["code"].as_str() {
        Some(
            "setup_needed" | "sign_in_needed" | "sign_in_again" | "session_failed"
            | "adapter_from_v2",
        ) => &item["args"]["command"],
        Some("agent_did_not_start" | "agent_too_slow" | "adapter_version") => {
            &item["args"]["install"]
        }
        _ => &Value::Null,
    };
    if let Some(c) = command.as_str().map(str::trim).filter(|c| !c.is_empty()) {
        out["command"] = Value::String(c.to_string());
    }
    let detail = |out: &mut Value, words: &str| {
        let words = words.trim();
        if !words.is_empty() {
            out["detail"] = Value::String(words.to_string());
            out["detailLabel"] = Value::String(
                if language() == Lang::Tr {
                    "Ayrıntı"
                } else {
                    "Details"
                }
                .into(),
            );
        }
    };
    if item["code"] == "agent_did_not_start"
        && let Some((text, words)) = did_not_start(language(), &item["args"])
    {
        out["text"] = Value::String(text);
        detail(&mut out, &words);
        return out;
    }
    // The chat this one took the work over from: its note has v2's "Sohbeti aç"
    // (`openHandedFrom`), which the pane answers from the chat's meta.
    if item["code"] == "handed_from" {
        out["handedFrom"] = Value::Bool(true);
    }
    let said = item["code"]
        .as_str()
        .and_then(|code| words_in(language(), code, &item["args"]));
    if let Some(text) = said {
        out["text"] = Value::String(text);
        // The pane's line leaves the agent's words of a refused sign-in out, and the system's of
        // a chat not saved: they are its detail.
        if matches!(
            item["code"].as_str(),
            Some("sign_in_needed" | "sign_in_again" | "not_saved")
        ) && let Some(words) = item["args"]["error"].as_str()
        {
            detail(&mut out, words);
        }
        // The adapter's own words of a notice it said, under its title.
        if item["code"] == "agent_notice"
            && let Some(words) = item["args"]["description"].as_str()
        {
            detail(&mut out, words);
        }
    }
    out
}

/// The Turkish of a title the agent's adapter says (`agent_notice`), as Claude's adapter says
/// them (0.116.0); `None` for another (an MCP server's or a hook's, with a name in it).
fn notice_title(title: &str) -> Option<&'static str> {
    Some(match title.trim() {
        "Model fallback" => "Yedek modele geçildi",
        "Auto mode unavailable" => "Otomatik kip kullanılamıyor",
        "Fast mode turned off" => "Hızlı kip kapandı",
        "Remote Control connected" => "Remote Control bağlandı",
        "Could not start Remote Control" => "Remote Control başlatılamadı",
        "Task stopped by user" => "Görevi kullanıcı durdurdu",
        "Some subagent history is not available" => "Alt ajanların geçmişinin bir kısmı yok",
        _ => return None,
    })
}

/// Why the hub refused a message (`chat.send`'s and `agent.start`'s error `detail {code,
/// args}`), in `lang`: the message longer than `chat.draftMax`, or its attachments: too many, a file that is gone, one whose type is no media
/// type, one that came broken, one too large (the hub says the most a file may be in `max`, the
/// limit `chat.dropMax`, 50 MB unless set, for every type, and that limit's key in `setting`,
/// which the line names so the user knows what to change), one that could not be kept. An attachment is an image or any other
/// file, so the lines name neither. `None`
/// for another code, an arg that is missing, and English: the hub's message stays.
pub fn refused_in(lang: Lang, detail: &Value) -> Option<String> {
    if lang == Lang::En {
        return None;
    }
    let args = &detail["args"];
    let s = |key: &str| args[key].as_str();
    let mb = |key: &str| args[key].as_f64().map(|bytes| bytes / 1_048_576.0);
    Some(match detail["code"].as_str()? {
        "attachment_too_many" => {
            format!(
                "Bir mesajda en çok {} dosya olabilir.",
                args["max"].as_u64()?
            )
        }
        "attachment_missing" => format!(
            "\"{}\" dosyası yerinde yok (ya da tam yol değil); yeniden ekle.",
            s("path")?
        ),
        "attachment_bad_type" => format!(
            "\"{}\" türünü \"{}\" diye bildiriyor; bu bir medya türü değil (text/plain gibi \
             olmalı).",
            s("name")?,
            s("mimeType")?
        ),
        "attachment_bad_data" => format!("\"{}\" bozuk geldi; yeniden yapıştır.", s("name")?),
        "attachment_too_large" => {
            let line = format!(
                "\"{}\" {:.1} MB; en çok {:.0} MB olabilir",
                s("name")?,
                mb("size")?,
                mb("max")?
            );
            match s("setting") {
                Some(key) => format!("{line} (ayar: {key})."),
                None => format!("{line}."),
            }
        }
        "attachment_save_failed" => {
            format!("\"{}\" saklanamadı: {}", s("name")?, s("error")?)
        }
        // The message itself is longer than `chat.draftMax` (100,000 characters unless set): it
        // comes back to the box whole, and the line names the limit.
        "message_too_long" => format!(
            "Mesaj {} karakter; en çok {} karakter olabilir (ayar: {}).",
            args["length"].as_u64()?,
            args["max"].as_u64()?,
            s("setting")?
        ),
        // Not the window that started the hub (plan/19): it answers no card and sets no
        // automatic approval.
        "proven_window_only" => "Bunu yalnız hub'ı başlatan Faustian penceresi yapabilir. \
                                 Faustian penceresinden onaylayın."
            .into(),
        _ => return None,
    })
}

/// A message of the hub's own among the user's (its `label` says whose: "Handover", the request
/// for a summary the old chat's agent gets), with that label in the user's language. The
/// message itself is what the agent was told, as it was told.
pub fn labelled(item: &Value) -> Value {
    let mut out = item.clone();
    if language() == Lang::Tr && item["label"] == "Handover" {
        out["label"] = Value::String("Devir".into());
    }
    out
}

/// `agent_did_not_start` by the hub's `kind` of it, in `lang`: why in short (its process exited
/// with a code, or a signal stopped it when `code` is null; its command was not found; it may
/// not be run; another reason) and what to do (reinstall the adapter, then send again, or that
/// the message waits: [`waits`]); and the agent's own words (`error`), for under the line. `None` without a kind this pane knows (the
/// line with the agent's words, [`words_in`], or the hub's).
pub fn did_not_start(lang: Lang, args: &Value) -> Option<(String, String)> {
    let error = args["error"].as_str()?;
    let install = args["install"].as_str()?;
    let tr = lang == Lang::Tr;
    let why = match (args["kind"].as_str()?, args["code"].as_i64(), tr) {
        ("exited", Some(code), true) => format!("Ajan başlamadı: {code} koduyla kapandı."),
        ("exited", Some(code), false) => {
            format!("The agent did not start: its process exited with code {code}.")
        }
        ("exited", None, true) => "Ajan başlamadı: bir sinyalle durduruldu.".into(),
        ("exited", None, false) => {
            "The agent did not start: its process was stopped by a signal.".into()
        }
        ("not_found", _, true) => "Ajan başlamadı: komutu bulunamadı.".into(),
        ("not_found", _, false) => "The agent did not start: its command was not found.".into(),
        ("no_permission", _, true) => "Ajan başlamadı: komutunu çalıştırma izni yok.".into(),
        ("no_permission", _, false) => {
            "The agent did not start: there is no permission to run its command.".into()
        }
        ("other", _, true) => "Ajan başlamadı.".into(),
        ("other", _, false) => "The agent did not start.".into(),
        _ => return None,
    };
    if install.trim().is_empty() {
        return None;
    }
    Some((
        format!("{why} {}", reinstall(lang, waits(args))),
        error.trim().to_string(),
    ))
}

/// The hub's `queued` of a start that failed: the chat's message waits (it reached no agent)
/// and goes once the agent starts, by itself once an install or a sign-in is done. False, or
/// not said (an older hub): nothing waits, the message is sent again.
fn waits(args: &Value) -> bool {
    args["queued"].as_bool() == Some(true)
}

/// How to run the command a notice asks for. The command is not in the line: the page draws it
/// on its own under it, to copy as it is ([`for_page`]'s `command`; a stop after it in the line
/// went with it).
fn run_below(lang: Lang) -> &'static str {
    match (lang, cfg!(windows)) {
        (Lang::Tr, false) => "bir terminalde aşağıdaki komutu çalıştır",
        (Lang::Tr, true) => "PowerShell'de aşağıdaki komutu çalıştır",
        (Lang::En, false) => "run the command below in a terminal",
        (Lang::En, true) => "run the command below in PowerShell",
    }
}

/// Reinstalling the adapter, with the command below, then sending again; or, when the message
/// waits (`queued`), that it goes once the agent starts.
fn reinstall(lang: Lang, queued: bool) -> &'static str {
    match (lang, queued) {
        (Lang::Tr, false) => {
            "Sürerse Claude Code bağdaştırıcısını aşağıdaki komutla yeniden kur. Sonra mesajını \
             yeniden gönder."
        }
        (Lang::Tr, true) => {
            "Sürerse Claude Code bağdaştırıcısını aşağıdaki komutla yeniden kur. Mesajın \
             sırada; ajan başlayınca gönderilecek."
        }
        (Lang::En, false) => {
            "If it keeps happening, reinstall Claude Code's adapter with the command below. \
             Then send your message again."
        }
        (Lang::En, true) => {
            "If it keeps happening, reinstall Claude Code's adapter with the command below. \
             Your message waits and goes once the agent starts."
        }
    }
}

/// The lines of the notices that ask for a command in a terminal, in both languages (the hub's
/// own English line has the command in it): to sign in, to install what is lacking, to
/// reinstall the adapter. The command is drawn under the line ([`run_below`]); `None` without
/// it (the hub's line stays), but for a step the hub says only the page of.
fn command_words(lang: Lang, code: &str, args: &Value) -> Option<String> {
    let s = |key: &str| args[key].as_str();
    let command = || s("command").filter(|c| !c.trim().is_empty());
    let install = || s("install").filter(|c| !c.trim().is_empty());
    let tr = lang == Lang::Tr;
    let run = run_below(lang);
    // Then the message is sent again; or it waits, and goes by itself once the step this line
    // asks for is done (the hub sees an install and a sign-in): `queued`.
    let again = match (waits(args), code, tr) {
        (true, "setup_needed", true) => {
            "Mesajın sırada; kurulum bitince kendiliğinden gönderilecek."
        }
        (true, "setup_needed", false) => {
            "Your message waits and goes by itself once it is installed."
        }
        (true, "sign_in_needed", true) => {
            "Mesajın sırada; giriş bitince kendiliğinden gönderilecek."
        }
        (true, "sign_in_needed", false) => {
            "Your message waits and goes by itself once you are signed in."
        }
        (_, _, true) => "Sonra mesajını yeniden gönder.",
        (_, _, false) => "Then send your message again.",
    };
    let reinstall = |lang| reinstall(lang, waits(args));
    // What to type once Claude Code is open: `/login`, or nothing in a fresh account folder,
    // where it opens on its sign-in by itself (`then` empty; an older hub does not say: /login).
    let fresh = s("then").is_some_and(|t| t.trim().is_empty());
    let login = |to: &str, tr_to: &str| {
        command()?;
        Some(match (tr, fresh) {
            (true, false) => format!("{tr_to} {run}, Claude açılınca /login yaz. {again}"),
            (true, true) => format!("{tr_to} {run}; Claude giriş ekranını açar. {again}"),
            (false, false) => format!("{to}, {run}, and type /login when Claude opens. {again}"),
            (false, true) => format!("{to}, {run}; Claude opens on its sign-in. {again}"),
        })
    };
    // A sentence's end after words that are not ours (an error's text may have its own stop).
    let stop = |text: &str| {
        let t = text.trim_end();
        if t.ends_with(['.', '!', '?']) {
            t.to_string()
        } else {
            format!("{t}.")
        }
    };
    Some(match code {
        // Not signed in, as the account's folder says; or, when it could not say, as the agent
        // said when asked (`error`: its words, the page's detail).
        "sign_in_needed" => {
            let a = s("account")?;
            let then = login("To sign in", "Giriş için")?;
            let asked = s("error").is_some_and(|e| !e.trim().is_empty());
            match (tr, asked) {
                (true, false) => {
                    format!("\"{a}\" hesabı Claude Code'a henüz giriş yapmamış. {then}")
                }
                (true, true) => format!(
                    "\"{a}\" hesabı Claude Code'a giriş yapmamış: ajan girişi kabul etmedi. {then}"
                ),
                (false, false) => {
                    format!("The account \"{a}\" is not signed in to Claude Code yet. {then}")
                }
                (false, true) => format!(
                    "The account \"{a}\" is not signed in to Claude Code: the agent did not take \
                     its sign-in. {then}"
                ),
            }
        }
        // The account's sign-in ended while its chat was at work (it ran out, or the owner
        // signed out in a terminal): the turn ended for it. What the agent said of it
        // (`error`) is the detail's, not this line's.
        "sign_in_again" => {
            let a = s("account")?;
            let then = login("To sign in again", "Yeniden giriş için")?;
            if tr {
                format!("\"{a}\" hesabının Claude Code girişi sona ermiş. {then}")
            } else {
                format!("The Claude Code sign-in of the account \"{a}\" has ended. {then}")
            }
        }
        "session_failed" => {
            let e = stop(s("error")?);
            let then = login(
                "If the account's sign-in has expired, to sign in again",
                "Hesabın girişinin süresi dolduysa yeniden giriş için",
            )?;
            if tr {
                format!("Ajan oturumunu başlatamadı: {e} {then}")
            } else {
                format!("The agent could not start its session: {e} {then}")
            }
        }
        // What the computer still lacks for an agent to start, one step at a time (the
        // `claude` command, Node.js, the adapter; then the sign-in, above): the thing, and how
        // to install it: the command for a terminal, and the page that says how when there is
        // one too (Node.js: not everyone has Homebrew), else the page alone.
        "setup_needed" => {
            let what = match (s("what")?, tr) {
                ("claude", true) => {
                    "Claude Code (`claude` komutu) kurulu değil; giriş için gerekli."
                }
                ("claude", false) => {
                    "Claude Code (the `claude` command) is not installed; signing in needs it."
                }
                ("node", true) => {
                    "Node.js (`node`) bulunamadı; Claude Code'un bağdaştırıcısı onunla çalışıyor."
                }
                ("node", false) => {
                    "Node.js (`node`) was not found; Claude Code's adapter runs on it."
                }
                ("adapter", true) => "Claude Code'un ACP bağdaştırıcısı kurulu değil.",
                ("adapter", false) => "Claude Code's ACP adapter is not installed.",
                _ => return None,
            };
            let url = s("url").filter(|u| !u.trim().is_empty());
            let how = match (command(), url, tr) {
                (Some(_), Some(u), true) => {
                    format!("Kurmak için {run} (ya da başka bir yol için {u} sayfasına bak).")
                }
                (Some(_), Some(u), false) => {
                    format!("To install it, {run} (or see {u} for another way).")
                }
                (Some(_), None, true) => format!("Kurmak için {run}."),
                (Some(_), None, false) => format!("To install it, {run}."),
                (None, Some(u), true) => format!("{u} sayfasındaki gibi kur."),
                (None, Some(u), false) => format!("See {u} for how to install it."),
                (None, None, true) => "Kur.".to_string(),
                (None, None, false) => "Install it.".to_string(),
            };
            format!("{what} {how} {again}")
        }
        "agent_did_not_start" => {
            install()?;
            let e = stop(s("error")?);
            if tr {
                format!("Ajan başlamadı: {e} {}", reinstall(lang))
            } else {
                format!("The agent did not start: {e} {}", reinstall(lang))
            }
        }
        // The adapter installed is of another version than the one Faustian is tried with
        // (`found`: null when its package does not say): said once a start, with the command
        // that installs the one tried.
        "adapter_version" => {
            install()?;
            let tried = s("tried")?;
            let found = s("found").filter(|f| !f.trim().is_empty());
            match (found, tr) {
                (Some(f), true) => format!(
                    "Claude Code'un kurulu ACP bağdaştırıcısı {f} sürümünde; Faustian {tried} ile \
                     denendi. Bir şey çalışmazsa bu sürümü aşağıdaki komutla kur."
                ),
                (None, true) => format!(
                    "Claude Code'un kurulu ACP bağdaştırıcısı sürümünü söylemiyor; Faustian \
                     {tried} ile denendi. Bir şey çalışmazsa bu sürümü aşağıdaki komutla kur."
                ),
                (Some(f), false) => format!(
                    "Claude Code's ACP adapter {f} is installed; Faustian is tried with {tried}. \
                     If something does not work, install that one with the command below."
                ),
                (None, false) => format!(
                    "The installed Claude Code ACP adapter does not say its version; Faustian \
                     is tried with {tried}. If something does not work, install that one with \
                     the command below."
                ),
            }
        }
        // The adapter is v2's install (read only, never written): said once a start, with the
        // command that installs v3's own. Not an error; the agent starts. Its folder (`path`, in
        // the owner's home) is not in the line: "v2'nin kurulumu" says which one.
        "adapter_from_v2" => {
            command()?;
            if tr {
                "Bağdaştırıcı v2'nin kurulumundan kullanılıyor (yalnız okunuyor). v3'e kendi \
                 bağdaştırıcısını kurmak için aşağıdaki komutu çalıştır."
                    .to_string()
            } else {
                "Using v2's adapter install (read only). To install one for v3, run the command \
                 below."
                    .to_string()
            }
        }
        "agent_too_slow" => {
            install()?;
            let seconds = args["seconds"].as_f64()?;
            let during = match (s("during")?, tr) {
                ("starting", true) => "başlarken",
                ("loading", true) => "önceki oturumunu alırken",
                ("opening", true) => "oturumunu başlatırken",
                ("starting", false) => "starting",
                ("loading", false) => "loading its previous session",
                ("opening", false) => "opening its session",
                _ => return None,
            };
            if tr {
                format!(
                    "Ajan {during} {seconds} saniye içinde cevap vermedi. {}",
                    reinstall(lang)
                )
            } else {
                format!(
                    "The agent did not answer within {seconds} seconds while {during}. {}",
                    reinstall(lang)
                )
            }
        }
        _ => return None,
    })
}

const AGAIN: &str = "Sonra mesajını yeniden gönder.";
const ANEW: &str = "Yeniden başlatmak için mesajını yeniden gönder.";

/// An agent's own name of a work mode ("Manual", "Auto", "default", "plan"…) as the new agent
/// dialog and the chat's mode chip name it, in `lang`; a name it does not know stays as it is.
/// The chip's Turkish names are chat-skin.js's `MODE_NAMES`, its English ones chat/a11y.js's
/// `MODE_EN`: the three say one name for one mode.
pub fn mode_name(lang: Lang, agent: &str) -> String {
    let t = agent.trim();
    let l = t.to_lowercase();
    let squeezed: String = l.chars().filter(|c| c.is_alphanumeric()).collect();
    let (tr, en) = match squeezed.as_str() {
        "default" | "ask" | "alwaysask" | "manual" => ("Her şeyi sor", "Ask every time"),
        "acceptedits" | "autoedit" => ("Düzenlemeleri onayla", "Approve edits"),
        "plan" | "planmode" => ("Önce plan", "Plan first"),
        "readonly" => ("Salt okuma", "Reading only"),
        "auto" => ("Otomatik", "Automatic"),
        s if ["bypass", "yolo", "fullaccess", "dontask"]
            .iter()
            .any(|w| s.contains(w)) =>
        {
            ("Sormadan", "Without asking")
        }
        _ => return t.to_string(),
    };
    match lang {
        Lang::Tr => tr,
        Lang::En => en,
    }
    .to_string()
}

/// An agent's reasoning effort ("low", "High", "xhigh", "max"…, its value or its name) as the
/// user reads it in `lang`: Turkish says the level ("yüksek", as design/ shows it after
/// "efor"); English and a level it does not know keep `name`, the agent's own.
pub fn effort_name(lang: Lang, value: &str, name: &str) -> String {
    if lang == Lang::En {
        return name.to_string();
    }
    let squeezed = |s: &str| -> String {
        s.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect()
    };
    let level = |s: &str| match squeezed(s).as_str() {
        "low" | "minimal" => Some("düşük"),
        "medium" | "mid" => Some("orta"),
        "high" => Some("yüksek"),
        "xhigh" | "extrahigh" | "veryhigh" => Some("çok yüksek"),
        "max" | "maximum" => Some("en yüksek"),
        _ => None,
    };
    level(value)
        .or_else(|| level(name))
        .map_or_else(|| name.to_string(), str::to_string)
}

/// An agent's model (its value and name) as the user reads it in `lang`: the one it picks itself
/// (value "default", Claude's "Default (recommended)") is "Varsayılan model" in Turkish, as
/// design/ and the app's own words say it; English and the models it names keep `name`.
pub fn model_name(lang: Lang, value: &str, name: &str) -> String {
    let default = value.eq_ignore_ascii_case("default")
        || (value.is_empty() && name.to_lowercase().starts_with("default"));
    match (lang, default) {
        (Lang::Tr, true) => "Varsayılan model".to_string(),
        _ => name.to_string(),
    }
}

/// An account's use past a share of its limit (`quotaWarn {at, name, group?, percent,
/// resetsAt}`, srgfc4's), in `lang`, as the accounts view's row says it; with `account` (its
/// name), as the chat's notice says it. The higher shares (90% and over: the default warns at 80
/// and 95) are "near the limit"; the time it resets in the user's own time ("07:00", "yarın
/// 07:00", "2 Oca 07:00"), none when not said or past. `None` without a window or a percent.
pub fn quota_line(lang: Lang, w: &Value, account: Option<&str>) -> Option<String> {
    quota_line_at(lang, w, account, Timestamp::now(), &TimeZone::system())
}

/// [`quota_line`] at `now` in `tz`.
pub fn quota_line_at(
    lang: Lang,
    w: &Value,
    account: Option<&str>,
    now: Timestamp,
    tz: &TimeZone,
) -> Option<String> {
    let percent = w["percent"]
        .as_f64()
        .filter(|p| p.is_finite())?
        .floor()
        .max(0.0);
    let hours = match w["name"].as_str()? {
        "win5h" => true,
        "winWeek" => false,
        _ => return None,
    };
    let near = w["at"].as_i64().unwrap_or(0) >= 90;
    let group = w["group"]
        .as_str()
        .map(str::trim)
        .filter(|g| !g.is_empty())
        .map(|g| format!(" ({g})"))
        .unwrap_or_default();
    let resets = w["resetsAt"]
        .as_i64()
        .and_then(|ms| Timestamp::from_millisecond(ms).ok())
        .filter(|at| *at > now)
        .map(|at| opens_at(lang, at, now, tz));
    Some(match lang {
        Lang::Tr => {
            let window = if hours { "5 saatlik" } else { "haftalık" };
            let level = if near {
                "Sınır dolmak üzere"
            } else {
                "Kullanım yüksek"
            };
            let head = match account {
                Some(a) => format!("\"{a}\" hesabı, {}", level.to_lowercase()),
                None => level.to_string(),
            };
            let mut line = format!("{head}: {window}{group} sınırın %{percent} kadarı kullanıldı.");
            if let Some(at) = resets {
                line.push_str(&format!(" Sıfırlanma: {at}."));
            }
            line
        }
        Lang::En => {
            let window = if hours { "5-hour" } else { "weekly" };
            let level = if near {
                "Near the limit"
            } else {
                "Usage is high"
            };
            let head = match account {
                Some(a) => format!("The \"{a}\" account, {}", level.to_lowercase()),
                None => level.to_string(),
            };
            let mut line = format!("{head}: {percent}% of the {window}{group} limit is used.");
            if let Some(at) = resets {
                line.push_str(&format!(" Resets {at}."));
            }
            line
        }
    })
}

/// The line for `code` with `args` in `lang`, if this pane has one of its own.
pub fn words_in(lang: Lang, code: &str, args: &Value) -> Option<String> {
    words_at(lang, code, args, Timestamp::now(), &TimeZone::system())
}

/// [`words_in`] at `now` in `tz`: a limit's line says when it opens as the chat's last line
/// does ("07:00", "yarın 07:00", "2 Oca 07:00").
pub fn words_at(
    lang: Lang,
    code: &str,
    args: &Value,
    now: Timestamp,
    tz: &TimeZone,
) -> Option<String> {
    // The account's limit (instead of a failed or refused turn that was one), in both
    // languages: when it opens, if the agent said so (`resetsAt`, ms; null when not), in the
    // user's own time.
    // The chat's file could not be written (a data folder that is read only): it goes on in
    // memory and is saved once it can be. The system's words (`error`) are the detail; the
    // notice is `resolved` (hidden) once it is saved again.
    if code == "not_saved" {
        return Some(
            match lang {
                Lang::Tr => {
                    "Bu sohbet kaydedilemedi. Hub çalıştıkça bellekte duruyor; veri klasörü \
                     yazılabilir olunca kaydedilecek."
                }
                Lang::En => {
                    "This chat could not be saved. It is kept while the hub runs and saved once \
                     its data folder can be written again."
                }
            }
            .to_string(),
        );
    }
    // The user stopped the turn and its agent did not end it in time: the hub gave it up and
    // the chat is free again (v2's `stopForced`, its words).
    if code == "stop_forced" {
        return Some(
            match lang {
                Lang::Tr => "Ajan durdurma isteğine cevap vermedi; sohbet yeniden serbest.",
                Lang::En => "The agent did not answer the stop; the chat is free again.",
            }
            .to_string(),
        );
    }
    // What the agent's adapter tells the user (`agent_notice {severity, title, description}`):
    // a title it is known to say is said in Turkish, its description (the adapter's own words)
    // is the detail under it (`for_page`). Another title, and English, keep the hub's line
    // ("title: description").
    if code == "agent_notice" {
        return match lang {
            Lang::Tr => notice_title(args["title"].as_str()?).map(str::to_string),
            Lang::En => None,
        };
    }
    if code == "usage_limit" {
        let opens = args["resetsAt"]
            .as_i64()
            .and_then(|ms| Timestamp::from_millisecond(ms).ok())
            .map(|at| opens_at(lang, at, now, tz));
        return Some(match (lang, opens) {
            (Lang::Tr, Some(at)) => format!("Hesabın kullanım limiti doldu; {at}'de açılır."),
            (Lang::Tr, None) => "Hesabın kullanım limiti doldu.".to_string(),
            (Lang::En, Some(at)) => {
                format!("The account's usage limit is reached; it opens at {at}.")
            }
            (Lang::En, None) => "The account's usage limit is reached.".to_string(),
        });
    }
    // An account's use past a share of its limit (srgfc4's `quota_warn {account, label?, at,
    // name, group?, percent, resetsAt}`), in both languages: its name, the window, how much is
    // used and when it resets, as the account's row says it ([`quota_line_at`]).
    if code == "quota_warn" {
        let account = args["label"]
            .as_str()
            .or(args["account"].as_str())
            .map(str::trim)
            .filter(|a| !a.is_empty())?;
        return quota_line_at(lang, args, Some(account), now, tz);
    }
    if matches!(
        code,
        "sign_in_needed"
            | "sign_in_again"
            | "session_failed"
            | "setup_needed"
            | "agent_did_not_start"
            | "agent_too_slow"
            | "adapter_version"
            | "adapter_from_v2"
    ) {
        return command_words(lang, code, args);
    }
    // The card of an agent that would reach this chat outside its work (g19yb1's
    // `reach_ask {from, fromName, op, …}`, a permission item): what it asks, by op, in both
    // languages. Its options are [`reach_option_in`]'s, its closed line [`reach_closed_in`]'s.
    if code == "reach_ask" {
        return reach_asks(lang, args);
    }
    // The card of an agent that would make or change more work items than it may (dvvkc0's
    // `more_items {what, count, most, fromName}`, a permission item): v2's words
    // (`mcpMoreItemsCall`, `mcpMoreItemsChat`). Its options are [`reach_option_in`]'s too.
    if code == "more_items" {
        return more_items_asks(lang, args);
    }
    // The card of an agent that would loosen a protective or security limit (0zx3k0's
    // `set_limit {key, class, old, new, fromName}`, a permission item): the limit and its
    // values as the hub says them. Its options are [`reach_option_in`]'s too.
    if code == "set_limit" {
        return set_limit_asks(lang, args);
    }
    // The line an agent's change of a limit leaves in its chat (0zx3k0's `limit_set_by_agent
    // {key, class, old, new, approval}`): in Turkish; the hub's English line stays.
    if code == "limit_set_by_agent" {
        return limit_set_line(lang, args);
    }
    // The line an agent's refused loosening leaves in its chat (`limit_refused_for_agent {key,
    // class, old, wanted, oldParts, wantedParts, reason}`): in Turkish; the hub's English stays.
    if code == "limit_refused_for_agent" {
        return limit_refused_line(lang, args);
    }
    let s = |key: &str| args[key].as_str();
    // A mode the agent named, as the dialog and the chip name it.
    let mode = |key: &str| s(key).map(|m| mode_name(lang, m));
    if lang == Lang::En {
        // The hub's English line says the agent's own mode names ("Auto", "Manual"); the chip
        // says the dialog's.
        return Some(match code {
            "auto_mode_stuck" => {
                let why = match s("error")? {
                    "" => String::new(),
                    e => format!(" ({e})"),
                };
                format!(
                    "The agent started in \"{}\", which acts without asking, and could not be \
                     set to \"{}\"{why}; it was stopped. Send your message again to start it \
                     anew.",
                    mode("from")?,
                    mode("to")?
                )
            }
            "auto_mode_set_back" => format!(
                "The agent started in \"{}\", which acts without asking; the chat is set to \
                 \"{}\". Choose another mode in the chat's settings.",
                mode("from")?,
                mode("to")?
            ),
            "setting_auto_mode" => format!(
                "The mode \"{}\" acts without asking, so the chat starts in \"{}\"; choose it \
                 in the chat's settings.",
                mode("value")?,
                mode("current")?
            ),
            _ => return None,
        });
    }
    // A sentence's end after words that are not ours (an error's text may have its own stop).
    let stop = |text: &str| {
        let t = text.trim_end();
        if t.ends_with(['.', '!', '?']) {
            t.to_string()
        } else {
            format!("{t}.")
        }
    };
    // (name, Name) of a setting's kind.
    let kind = |k: &str| match k {
        "model" => Some(("model", "Model")),
        "effort" => Some(("düşünme düzeyi", "Düşünme düzeyi")),
        "mode" => Some(("kip", "Kip")),
        _ => None,
    };
    Some(match code {
        "start_failed" => format!("Ajan başlatılamadı: {} {AGAIN}", stop(s("error")?)),
        "session_not_resumed" => {
            let then = "yukarıdaki konuşma olmadan yeni bir oturum başlatıyor.";
            match s("error")? {
                "" => format!("Bu ajan önceki oturumunu sürdüremiyor; {then}"),
                e => format!("Ajan önceki oturumunu sürdüremedi ({e}); {then}"),
            }
        }
        "auto_mode_stuck" => {
            let why = match s("error")? {
                "" => String::new(),
                e => format!(" ({e})"),
            };
            format!(
                "Ajan sormadan iş yapan \"{}\" kipinde başladı ve \"{}\" kipine \
                 alınamadı{why}; durduruldu. {ANEW}",
                mode("from")?,
                mode("to")?
            )
        }
        "auto_mode_set_back" => format!(
            "Ajan sormadan iş yapan \"{}\" kipinde başladı; sohbet \"{}\" kipine alındı. Başka \
             bir kipi sohbetin ayarlarından seçebilirsin.",
            mode("from")?,
            mode("to")?
        ),
        "setting_missing" => format!(
            "Ajanın {} ayarı yok; \"{}\" ayarlanmadı.",
            kind(s("kind")?)?.0,
            s("value")?
        ),
        "setting_not_offered" => {
            let k = s("kind")?;
            let current = match k {
                "mode" => format!("\"{}\"", mode("current")?),
                "model" => model_name(Lang::Tr, "", s("current")?),
                _ => s("current")?.to_string(),
            };
            format!(
                "\"{}\" ajanın sunduğu bir {} değil; sohbet {current} ile başlıyor.",
                s("value")?,
                kind(k)?.0,
            )
        }
        "setting_auto_mode" => format!(
            "\"{}\" kipi sormadan iş yapar; sohbet \"{}\" kipinde başlıyor. İstersen sohbetin \
             ayarlarından seç.",
            mode("value")?,
            mode("current")?
        ),
        "setting_failed" => {
            let why = match s("error")? {
                "" => "ajan zamanında cevap vermedi.".to_string(),
                e => stop(e),
            };
            format!(
                "{} \"{}\" olarak ayarlanamadı: {why}",
                kind(s("kind")?)?.1,
                s("value")?
            )
        }
        "turn_ended" => match s("reason")? {
            "" => "Tur neden belirtilmeden bitti.".to_string(),
            "max_tokens" => "Tur bitti: cevap uzunluk sınırına takıldı.".to_string(),
            "max_turn_requests" => "Tur bitti: adım sınırına ulaşıldı.".to_string(),
            "refusal" => "Tur bitti: ajan devam etmeyi reddetti.".to_string(),
            r => format!("Tur bitti: {r}"),
        },
        "turn_failed" => format!("Tur başarısız oldu: {}", s("error")?),
        "agent_exited" => {
            let code = match args["code"].as_i64() {
                Some(c) => format!(" (kod {c})"),
                None => String::new(),
            };
            match s("error")? {
                "" => format!("Ajan süreci kapandı{code}. {ANEW}"),
                e => format!("Ajan süreci kapandı{code}: {} {ANEW}", stop(e)),
            }
        }
        // Which way the handover took, said in the new chat: the old chat's transcript, a
        // summary its agent wrote, or a summary this chat writes itself because the old one
        // could not (`reason`: its account's limit, or it failed).
        "handover_way" => {
            let name = s("name")?;
            match (s("way")?, s("reason")?) {
                ("transcript", _) => "Devir, sohbetin dökümüyle yapıldı.".to_string(),
                ("summary", _) => format!("Devir, {name} sohbetinin yazdığı özetle yapıldı."),
                ("summary_by_next", "limit") => format!(
                    "{name} özet yazamadı: hesabının kullanım limiti dolu. Dökümü bu sohbet \
                     kendisi özetliyor."
                ),
                ("summary_by_next", _) => {
                    format!("{name} özet yazamadı. Dökümü bu sohbet kendisi özetliyor.")
                }
                _ => return None,
            }
        }
        "handed_from" => format!(
            "{} ({}) sohbetinden devralındı: {}",
            s("name")?,
            s("account")?,
            s("title").filter(|t| !t.is_empty()).unwrap_or("—")
        ),
        "handed_to" => {
            let name = s("name")?;
            format!(
                "{} hesabına devredildi ({name}). {name} işe koyulunca bu sohbet kapanır; \
                 geçmişte kalır.",
                s("account")?
            )
        }
        "handover_failed" => format!("{} işe koyulamadı; bu sohbet açık kalıyor.", s("name")?),
        // The chat's automatic approval turned on or off (`chat.autoApprove`), in v2's words
        // (`autoApproveOn`, `autoApproveOff`); the hub's English is v2's too.
        "auto_approve_on" => {
            "Bu sohbette izin istekleri artık otomatik onaylanıyor (bir kez izin ver).".to_string()
        }
        "auto_approve_off" => "Bu sohbette izin istekleri yeniden soruluyor.".to_string(),
        // A chat an agent of the team started says so at its head: who, and that it runs with
        // that chat's account in that chat's folder.
        "started_by" => format!(
            "Bu sohbeti {} başlattı: ekibin bir ajanı, onun hesabıyla, onun klasöründe.",
            s("name")?
        ),
        // An agent of the team stopped this chat's turn (its `stop` tool): who.
        "stopped_by" => format!("Bu turu {} durdurdu: ekibin bir ajanı.", s("name")?),
        // An MCP client outside Faustian started this chat (its start_agent), or stopped its
        // turn: its name ("Desk (MCP)"), and the account it started it with.
        "started_by_client" => format!(
            "Bu sohbeti {} {} ile başlattı: Faustian'ın dışındaki bir MCP istemcisi.",
            s("name")?,
            s("account")?
        ),
        "stopped_by_client" => format!(
            "Bu turu {} durdurdu: Faustian'ın dışındaki bir MCP istemcisi.",
            s("name")?
        ),
        // A team's agents wrote to one another as many times in a row as they may: the chain
        // stops in this chat until its owner writes.
        "team_hops" => format!(
            "Ajanların birbirine yazdığı mesajlar burada durdu: art arda en çok {} olabilir. \
             Devam etmesi için ajana yaz.",
            args["max"].as_u64()?
        ),
        // An item's agent ended its reply with an `ITEM:` line that was not read, or that its
        // item or role did not let it make: v2's `wiProtocolProblem` and `wiProtocolRefused`
        // (their inner words are the hub's, in English, as v2 gives them).
        "item_line_not_read" => format!("İş: okunamadı: {}", s("problem")?),
        "item_line_refused" => format!("İş: {}", s("error")?),
        // A reviewer's findings and verdict, sent together: v2's `wiVerdictApplied` (with
        // `wiStatus`'s word), `wiVerdictRecommended` and `wiFindingsLogged`.
        "item_review_applied" => format!(
            "İnceleme uygulandı: {}.",
            match s("status")? {
                "accepted" => "Kabul edildi",
                "reopened" => "Geri gönderildi",
                _ => return None,
            }
        ),
        "item_review_recommended" => format!(
            "İnceleme kaydedildi; \"{}\" kararı kullanıcı için bir öneri.",
            s("verdict")?
        ),
        "item_findings_logged" => format!("{} bulgu kaydedildi.", args["count"].as_u64()?),
        // A planner's `faustian-items` block made its item's draft: v2's `wiDraftsMade`.
        "item_drafts_made" => format!(
            "Projeye {} taslak iş eklendi. Planı Projeler görünümünde kabul et.",
            args["count"].as_u64()?
        ),
        // A card no one answered in time: its notice (the card's own line is
        // [`reach_closed_in`]'s).
        "reach_timeout" => format!("Cevap verilmedi; {} bu sohbete ulaşamadı.", s("fromName")?),
        // A card open when the hub ended: refused when it started again.
        "reach_restart" => format!(
            "Faustian yeniden başladı; kart cevapsız kapandı. {} bu sohbete ulaşamadı.",
            s("fromName")?
        ),
        // A HEIC picture the hub kept as it came, sent as a file (the agents read none): turned
        // into a JPEG on macOS only, or `sips` could not read it. The system's words stay out.
        "attachment_not_converted" => match s("reason")? {
            "no_converter" => format!(
                "\"{}\" bir HEIC resmi; ajanlar bunu okuyamıyor. Faustian HEIC'i yalnızca \
                 macOS'ta JPEG'e çeviriyor, bu yüzden dosya olarak gidiyor.",
                s("name")?
            ),
            _ => format!(
                "\"{}\" bir HEIC resmi; ajanlar bunu okuyamıyor ve JPEG'e çevrilemedi, bu \
                 yüzden dosya olarak gidiyor.",
                s("name")?
            ),
        },
        // A balance card's free model (`chat.balanceFree`): on, and the message goes again; or
        // the agent did not take it. In v2's words (`balanceFreeOn`, `balanceFreeRefused`).
        "balance_free_on" => format!(
            "Ücretsiz model {} seçildi; son mesaj yeniden gönderiliyor.",
            s("name")?
        ),
        "balance_free_refused" => "Ajan ücretsiz modele geçmedi; başka bir hesap seç.".to_string(),
        // `agent_note` is the adapter's own line; a code that came after this table.
        _ => return None,
    })
}

/// A balance card as the page draws it: with v2's line of what happened and the way on in the
/// user's language (`text`, v2's `balanceFailed` and `balanceFailedHint`, or
/// `balanceFailedNoFree` when the card has no free model), which faustiand's card does not carry
/// (the agent's own words are its `reason`, under it). One with a `text` keeps it.
pub fn balance_card(item: &Value) -> Value {
    let mut out = item.clone();
    if item["text"].as_str().is_some_and(|t| !t.is_empty()) {
        return out;
    }
    let free = item["free"].is_object();
    let text = match (language(), free) {
        (Lang::Tr, true) => {
            "Hesabın bu model için bakiyesi ya da kredisi kalmadı. Ücretsiz bir modelle devam \
             edebilir ya da sohbeti başka bir hesaba devredebilirsin."
        }
        (Lang::Tr, false) => {
            "Hesabın bu model için bakiyesi ya da kredisi kalmadı. Bu ajan ücretsiz model \
             sunmuyor: sohbeti başka bir hesaba devredebilirsin."
        }
        (Lang::En, true) => {
            "The account has no balance or credit left for this model. Continue on a free \
             model, or hand the chat to another account."
        }
        (Lang::En, false) => {
            "The account has no balance or credit left for this model. This agent offers no \
             free model: hand the chat to another account."
        }
    };
    out["text"] = Value::String(text.into());
    out
}

/// Why `chat.balanceFree` did not put a balance card's free model on, by the hub's error `code`,
/// in `lang` (said beside the message box; the card still asks): the card is gone (NOT_FOUND),
/// answered already (CONFLICT), offers no free model (REFUSED), or its chat's agent is not
/// running (FAILED). Any other, or none, says only that it could not.
pub fn balance_free_failed(lang: Lang, code: Option<&str>) -> String {
    let tr = lang == Lang::Tr;
    match (code, tr) {
        (Some("NOT_FOUND"), true) => "Bu bakiye kartı artık yok.",
        (Some("NOT_FOUND"), false) => "This balance card is gone.",
        (Some("CONFLICT"), true) => "Bu kart zaten cevaplandı.",
        (Some("CONFLICT"), false) => "This card was answered already.",
        (Some("REFUSED"), true) => {
            "Bu ajan ücretsiz model sunmuyor: sohbeti başka bir hesaba devredebilirsin."
        }
        (Some("REFUSED"), false) => {
            "This agent offers no free model: hand the chat to another account."
        }
        (Some("FAILED"), true) => {
            "Ajan çalışmıyor, ücretsiz modele geçilemedi. Sohbet yeniden çalışınca tekrar dene."
        }
        (Some("FAILED"), false) => {
            "The agent is not running, so the free model could not be put on. Try again once \
             the chat runs."
        }
        (_, true) => "Ücretsiz modele geçilemedi.",
        (_, false) => "The free model could not be put on.",
    }
    .to_string()
}

/// A `reach_ask` card's question in `lang`, by its `op`: `read`, `message`, `stop`, `flag`
/// (`flag` starred or important, `on`) or `option` (`settings` and their `names`, said as the
/// dialog and the chat's chips say them). None for an op this pane does not know, or no name.
fn reach_asks(lang: Lang, args: &Value) -> Option<String> {
    let name = args["fromName"].as_str().filter(|n| !n.is_empty())?;
    let tr = lang == Lang::Tr;
    let asks =
        |tr_words: &str, en_words: &str| format!("{name} {}", if tr { tr_words } else { en_words });
    Some(match args["op"].as_str()? {
        "read" => asks(
            "bu sohbetin mesajlarını okumak istiyor.",
            "wants to read this chat's messages.",
        ),
        "message" => asks(
            "bu sohbete mesaj göndermek istiyor.",
            "wants to send this chat a message.",
        ),
        "stop" => asks(
            "bu sohbette süren turu durdurmak istiyor.",
            "wants to stop the turn running in this chat.",
        ),
        "flag" => {
            let on = args["on"].as_bool().unwrap_or(true);
            match (args["flag"].as_str()?, on) {
                ("starred", true) => asks(
                    "bu sohbeti takibe almak istiyor.",
                    "wants to follow this chat.",
                ),
                ("starred", false) => asks(
                    "bu sohbeti takipten çıkarmak istiyor.",
                    "wants to stop following this chat.",
                ),
                ("important", true) => asks(
                    "bu sohbeti önemli olarak işaretlemek istiyor.",
                    "wants to mark this chat important.",
                ),
                ("important", false) => asks(
                    "bu sohbetin önemli işaretini kaldırmak istiyor.",
                    "wants to remove this chat's important mark.",
                ),
                _ => return None,
            }
        }
        "option" => {
            let set = |k: &str| args["settings"][k].as_str();
            let named = |k: &str| args["names"][k].as_str();
            let mut what = Vec::new();
            if let Some(v) = set("model") {
                what.push(format!(
                    "model {}",
                    model_name(lang, v, named("model").unwrap_or(v))
                ));
            }
            if let Some(v) = set("effort") {
                what.push(format!(
                    "{} {}",
                    if tr { "efor" } else { "effort" },
                    effort_name(lang, v, named("effort").unwrap_or(v))
                ));
            }
            if let Some(v) = set("mode") {
                what.push(format!(
                    "{} {}",
                    if tr { "kip" } else { "mode" },
                    mode_name(lang, named("mode").unwrap_or(v))
                ));
            }
            let head = asks(
                "bu sohbetin ayarlarını değiştirmek istiyor",
                "wants to change this chat's settings",
            );
            match what.is_empty() {
                true => format!("{head}."),
                false => format!("{head}: {}.", what.join(", ")),
            }
        }
        _ => return None,
    })
}

/// A `more_items` card's question in `lang`: the agent (`fromName`) would change `count` items
/// in one call (`what: "call"`), or reach `count` items made in its chat (`"chat"`), or
/// start an agent past the deepest chain (`"nested"`). v2's words. None with no name, count or a `what` not known.
fn more_items_asks(lang: Lang, args: &Value) -> Option<String> {
    let name = args["fromName"].as_str().filter(|n| !n.is_empty())?;
    let count = args["count"].as_u64()?;
    Some(match (lang, args["what"].as_str()?) {
        (Lang::Tr, "call") => {
            format!(
                "{name}, tek seferde {count} iş kalemini değiştirmek istiyor. İzin verilsin mi?"
            )
        }
        (Lang::Tr, "chat") => format!(
            "{name}, bu sohbette oluşturduğu iş kalemlerini {count} yapmak üzere. Daha fazla \
             oluştursun mu?"
        ),
        (Lang::En, "call") => {
            format!("{name} wants to change {count} work items in one go. Allow?")
        }
        (Lang::En, "chat") => format!(
            "{name} is about to reach {count} work items created in this chat. Let it create more?"
        ),
        // A start past the deepest chain of agents starting agents (`agents.nestedStart`).
        (Lang::Tr, "nested") => format!(
            "{name} başka bir ajan tarafından başlatıldı ve kendisi de ajan başlatmak istiyor. \
             İzin verilsin mi?"
        ),
        (Lang::En, "nested") => format!(
            "{name} was started by another agent and wants to start an agent itself. Allow?"
        ),
        _ => return None,
    })
}

/// A `set_limit` card's question in `lang`: the agent (`fromName`) would change the limit `key`
/// (its `label` when the hub names it) from `old` to `new`, values the hub writes with their
/// units; a security limit (`class`) only the user allows. None with a part missing or a class
/// not known (the hub's `title` is said then).
fn set_limit_asks(lang: Lang, args: &Value) -> Option<String> {
    let s = |k: &str| args[k].as_str().filter(|v| !v.is_empty());
    let (name, old, new) = (s("fromName")?, s("old")?, s("new")?);
    // In the user's words from the parts the hub gives; its own words when they are not known.
    let old = limit_value_in(lang, &args["oldParts"]).unwrap_or_else(|| old.to_string());
    let new = limit_value_in(lang, &args["newParts"]).unwrap_or_else(|| new.to_string());
    let key = s("label").or(s("key"))?;
    Some(match (lang, s("class")?) {
        (Lang::Tr, "protective") => format!(
            "{name} koruyucu bir limiti değiştirmek istiyor: {key}, {old} → {new}. İzin verilsin \
             mi?"
        ),
        (Lang::Tr, "security") => format!(
            "{name} bir güvenlik limitini değiştirmek istiyor: {key}, {old} → {new}. Bunu yalnız \
             sen onaylayabilirsin. İzin verilsin mi?"
        ),
        (Lang::En, "protective") => {
            format!("{name} wants to change a protective limit: {key} from {old} to {new}. Allow?")
        }
        (Lang::En, "security") => format!(
            "{name} wants to change a security limit: {key} from {old} to {new}. Only you can \
             allow it. Allow?"
        ),
        _ => return None,
    })
}

/// A limit's value in `lang` from its parts (0zx3k0's `oldParts`/`newParts`, faustiand
/// `limits::shown_parts`): one per part or list value, `{n?, unit, of?}`, said one after the
/// other ("boyut 512 KB, süre 7 gün", "%80, %95", "sınır yok", "sor"). None in English (the
/// hub's own words are English), for no parts, and for a part with a word not known here: the
/// hub's `old`/`new` is said then.
fn limit_value_in(lang: Lang, parts: &Value) -> Option<String> {
    if lang == Lang::En {
        return None;
    }
    let parts = parts.as_array().filter(|p| !p.is_empty())?;
    let said: Option<Vec<String>> = parts.iter().map(limit_part_tr).collect();
    Some(said?.join(", "))
}

/// A limit's value part with no number in Turkish, by its `unit`: no limit, or a choice's word
/// (the hub's closed list, faustiand `limits::PART_UNITS`).
const LIMIT_WORDS_TR: &[(&str, &str)] = &[
    ("no_limit", "sınır yok"),
    ("ask", "sor"),
    ("always", "her zaman"),
    ("never", "asla"),
    ("off", "kapalı"),
    ("on", "açık"),
    ("all", "tümü"),
    ("pairing", "eşleştirme"),
    ("no", "hayır"),
    ("stable", "kararlı"),
    ("beta", "beta"),
    ("keep", "koru"),
    ("clean", "temizle"),
];

/// A number's unit of a limit's value part in Turkish, said after it ("30 mesaj/sa"), by its
/// `unit` (`PART_UNITS` too); [`LIMIT_BEFORE_TR`]'s are said before it.
const LIMIT_UNITS_TR: &[(&str, &str)] = &[
    ("agents", "ajan"),
    ("cards", "kart"),
    ("characters", "karakter"),
    ("commits", "commit"),
    ("devices", "cihaz"),
    ("files", "dosya"),
    ("islands", "ada"),
    ("items", "öğe"),
    ("jobs", "iş"),
    ("lines", "satır"),
    ("messages", "mesaj"),
    ("panes", "bölme"),
    ("steps", "adım"),
    ("times", "kez"),
    ("tokens", "token"),
    ("versions", "sürüm"),
    ("windows", "pencere"),
    ("words", "kelime"),
    ("worktrees", "worktree"),
    ("kb", "KB"),
    ("mb", "MB"),
    ("gb", "GB"),
    ("px", "px"),
    ("seconds", "sn"),
    ("minutes", "dk"),
    ("hours", "sa"),
    ("days", "gün"),
    ("fps", "fps"),
    ("agents_per_hour", "ajan/sa"),
    ("messages_per_hour", "mesaj/sa"),
    ("reads_per_minute", "okuma/dk"),
    ("requests_per_10_seconds", "istek/10 sn"),
    ("usd", "USD"),
];

/// A number's unit said before it: "%80", "port 3000", "saat 9".
const LIMIT_BEFORE_TR: &[(&str, &str)] = &[
    ("percent", "%"),
    ("port", "port "),
    ("hour_of_day", "saat "),
];

/// Which part of a value of more than one, by its `of` (faustiand `limits::PART_OF`).
const LIMIT_OF_TR: &[(&str, &str)] = &[
    ("size", "boyut"),
    ("age", "süre"),
    ("files", "dosya"),
    ("from", "başlangıç"),
    ("to", "bitiş"),
];

fn tr_of(table: &[(&str, &'static str)], word: &str) -> Option<&'static str> {
    table.iter().find(|(w, _)| *w == word).map(|(_, tr)| *tr)
}

/// One part of a limit's value in Turkish: its number in its unit, a choice's word or "sınır
/// yok", after which part it is (`of`) in a value of more than one. None for a word not known
/// here, or a number missing or given where none goes.
fn limit_part_tr(part: &Value) -> Option<String> {
    let unit = part["unit"].as_str()?;
    let value = match part.get("n").filter(|n| !n.is_null()) {
        None => tr_of(LIMIT_WORDS_TR, unit)?.to_string(),
        Some(n) => {
            let n = n.as_i64()?;
            match tr_of(LIMIT_BEFORE_TR, unit) {
                Some(before) => format!("{before}{n}"),
                None => format!("{n} {}", tr_of(LIMIT_UNITS_TR, unit)?),
            }
        }
    };
    match part["of"].as_str() {
        None => Some(value),
        // "3 dosya" says which part by itself.
        Some("files") if unit == "files" => Some(value),
        Some(of) => Some(format!("{} {value}", tr_of(LIMIT_OF_TR, of)?)),
    }
}

/// A `limit_refused_for_agent` line in `lang`: this chat's agent wanted to change the limit
/// `key` (its `label` when the hub names it) from `old` to `wanted` (in Turkish from
/// `oldParts`/`wantedParts`, else the hub's words), and was refused at once, as an agent cannot
/// loosen it (`reason: "agent_cannot_loosen"`): only the user does. None in English (the hub's
/// line is English), for another reason, and with a part missing.
fn limit_refused_line(lang: Lang, args: &Value) -> Option<String> {
    if lang == Lang::En || args["reason"].as_str() != Some("agent_cannot_loosen") {
        return None;
    }
    let s = |k: &str| args[k].as_str().filter(|v| !v.is_empty());
    let (old, wanted) = (s("old")?, s("wanted")?);
    let old = limit_value_in(lang, &args["oldParts"]).unwrap_or_else(|| old.to_string());
    let wanted = limit_value_in(lang, &args["wantedParts"]).unwrap_or_else(|| wanted.to_string());
    let key = s("label").or(s("key"))?;
    Some(format!(
        "Bu sohbetin ajanı {key} limitini {old} → {wanted} yapmak istedi: reddedildi, ajan bunu \
         gevşetemez; yalnız sen Ayarlar'dan ya da CLI'dan değiştirebilirsin."
    ))
}

/// A `limit_set_by_agent` line in `lang`: this chat's agent changed the limit `key` (its `label`
/// when the hub names it) from `old` to `new` (in Turkish from `oldParts`/`newParts`, as the
/// card says them, else the hub's words), and why at once or not: the user allowed it on its
/// card (`approval: "card"`), a neutral limit (`class`), else a tighter value. None in English
/// (the hub's line is English), and with a part missing or not known.
fn limit_set_line(lang: Lang, args: &Value) -> Option<String> {
    if lang == Lang::En {
        return None;
    }
    let s = |k: &str| args[k].as_str().filter(|v| !v.is_empty());
    let (old, new) = (s("old")?, s("new")?);
    let old = limit_value_in(lang, &args["oldParts"]).unwrap_or_else(|| old.to_string());
    let new = limit_value_in(lang, &args["newParts"]).unwrap_or_else(|| new.to_string());
    let key = s("label").or(s("key"))?;
    let how = match (s("approval")?, s("class")?) {
        ("card", "neutral" | "protective" | "security") => "kartında sen izin verdin",
        ("none", "neutral") => "nötr bir limit, hemen uygulandı",
        ("none", "protective" | "security") => "daha sıkı bir değer, hemen uygulandı",
        _ => return None,
    };
    Some(format!(
        "Bu sohbetin ajanı {key} limitini değiştirdi: {old} → {new} ({how})."
    ))
}

/// A card's option in `lang`, by its code and the option's `kind`; `None` for one this pane
/// does not know (the hub's `name` is said then). A `reach_ask` card's "Allow" lets the two
/// reach each other for an hour, so it says so; a `more_items` card's are v2's
/// (`mcpReachAllow`, `mcpReachDeny`), and a `set_limit` card's the same.
pub fn reach_option_in(lang: Lang, code: &str, kind: &str) -> Option<&'static str> {
    if code == "more_items" || code == "set_limit" {
        return Some(match (lang, kind) {
            (Lang::Tr, "allow_once") => "İzin Ver",
            (Lang::Tr, "reject_once") => "Reddet",
            (Lang::En, "allow_once") => "Allow",
            (Lang::En, "reject_once") => "Deny",
            _ => return None,
        });
    }
    if code != "reach_ask" {
        return None;
    }
    Some(match (lang, kind) {
        (Lang::Tr, "allow_once") => "1 saat izin ver",
        (Lang::Tr, "allow_always") => "Her zaman izin ver",
        (Lang::Tr, "reject_once") => "Reddet",
        (Lang::En, "allow_once") => "Allow for an hour",
        (Lang::En, "allow_always") => "Always allow",
        (Lang::En, "reject_once") => "Deny",
        _ => return None,
    })
}

/// Why a `reach_ask` card closed with no one's answer, its decision line in `lang` (short: the
/// chat's notice says the rest): no answer came in time (`decidedBy: "timeout"`), the hub
/// started again (`"restart"`), or a chat of the two was closed (`state: "cancelled"`, `why`
/// `"cancelled"`). None for another why.
pub fn reach_closed_in(lang: Lang, why: &str) -> Option<&'static str> {
    Some(match (lang, why) {
        (Lang::Tr, "timeout") => "Reddedildi (cevap gelmedi)",
        (Lang::Tr, "restart") => "Kapandı (Faustian yeniden başladı)",
        (Lang::Tr, "cancelled") => "İptal (sohbet kapatıldı)",
        (Lang::En, "timeout") => "Denied (no answer came)",
        (Lang::En, "restart") => "Closed (Faustian started again)",
        (Lang::En, "cancelled") => "Cancelled (the chat was closed)",
        _ => return None,
    })
}

/// Why a `more_items` card closed with no one's answer, as [`reach_closed_in`] says it, but for
/// the hub starting again: the agent is told it was refused then (the hub writes `reject_once`),
/// so the card says "Reddedildi", as it does when no answer came.
pub fn more_closed_in(lang: Lang, why: &str) -> Option<&'static str> {
    match (lang, why) {
        (Lang::Tr, "restart") => Some("Reddedildi (Faustian yeniden başladı)"),
        (Lang::En, "restart") => Some("Denied (Faustian started again)"),
        _ => reach_closed_in(lang, why),
    }
}

/// The user's reach setting (`reach.get`/`reach.set`'s `reach`) in `lang`.
pub fn reach_setting_in(lang: Lang, setting: &str) -> Option<&'static str> {
    Some(match (lang, setting) {
        (Lang::Tr, "ask") => "Her seferinde sor",
        (Lang::Tr, "linked") => "Yalnız aynı işteki ajanlar",
        (Lang::Tr, "all") => "Tüm ajanlar",
        (Lang::En, "ask") => "Ask each time",
        (Lang::En, "linked") => "Only agents on the same work",
        (Lang::En, "all") => "All agents",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A limit's value from its parts, in Turkish: a number in its unit, a choice's word, "sınır
    /// yok", parts of a value of more than one by name, a list one after the other; the hub's
    /// words in English and for a word not known here.
    #[test]
    fn a_limits_value_is_said_in_turkish_from_its_parts() {
        let tr = |parts: Value| limit_value_in(Lang::Tr, &parts);
        assert_eq!(
            tr(json!([{"n": 30, "unit": "messages_per_hour"}])).as_deref(),
            Some("30 mesaj/sa")
        );
        assert_eq!(
            tr(json!([{"n": 15, "unit": "minutes"}])).as_deref(),
            Some("15 dk")
        );
        assert_eq!(
            tr(json!([{"unit": "no_limit"}])).as_deref(),
            Some("sınır yok")
        );
        assert_eq!(tr(json!([{"unit": "ask"}])).as_deref(), Some("sor"));
        assert_eq!(
            tr(json!([{"n": 80, "unit": "percent"}, {"n": 95, "unit": "percent"}])).as_deref(),
            Some("%80, %95")
        );
        assert_eq!(
            tr(json!([{"n": 1024, "unit": "kb", "of": "size"}, {"n": 14, "unit": "days", "of": "age"}]))
                .as_deref(),
            Some("boyut 1024 KB, süre 14 gün")
        );
        assert_eq!(
            tr(json!([{"n": 9, "unit": "hour_of_day", "of": "from"}, {"n": 17, "unit": "hour_of_day", "of": "to"}]))
                .as_deref(),
            Some("başlangıç saat 9, bitiş saat 17")
        );
        assert_eq!(
            tr(json!([{"n": 10, "unit": "mb", "of": "size"}, {"n": 3, "unit": "files", "of": "files"}]))
                .as_deref(),
            Some("boyut 10 MB, 3 dosya")
        );
        assert_eq!(
            tr(json!([{"n": 3000, "unit": "port", "of": "from"}])).as_deref(),
            Some("başlangıç port 3000")
        );
        // Not said here: the hub's words instead.
        assert_eq!(
            limit_value_in(Lang::En, &json!([{"n": 15, "unit": "minutes"}])),
            None
        );
        assert_eq!(tr(json!([])), None);
        assert_eq!(tr(Value::Null), None);
        assert_eq!(
            tr(json!([{"n": 15, "unit": "minutes"}, {"n": 1, "unit": "parsecs"}])),
            None
        );
        assert_eq!(tr(json!([{"n": 1, "unit": "kb", "of": "colour"}])), None);
        assert_eq!(
            tr(json!([{"unit": "minutes"}])),
            None,
            "a number's unit with no number"
        );
        assert_eq!(
            tr(json!([{"n": 1, "unit": "ask"}])),
            None,
            "a choice with a number"
        );
    }

    /// The words said here are the hub's closed lists (faustiand `limits::PART_UNITS`,
    /// `PART_OF`), no more and no fewer: a word the hub adds fails this test until it has its
    /// Turkish, and one it drops until it is taken out here.
    #[test]
    fn the_words_said_for_a_limits_parts_are_the_hubs_lists() {
        use std::collections::BTreeSet;
        let hub = include_str!("../../faustiand/src/limits.rs");
        let list = |name: &str| -> BTreeSet<String> {
            let at = hub
                .find(&format!("pub const {name}: &[&str] = &["))
                .unwrap_or_else(|| panic!("{name} is not in faustiand's limits.rs"));
            let rest = &hub[at..];
            let body = &rest[rest.find("&[").unwrap() + 2..rest.find("];").unwrap()];
            body.split('"')
                .skip(1)
                .step_by(2)
                .map(str::to_string)
                .collect()
        };
        let words = |tables: &[&[(&str, &str)]]| -> BTreeSet<String> {
            tables
                .iter()
                .flat_map(|t| t.iter().map(|(w, _)| w.to_string()))
                .collect()
        };
        let units = list("PART_UNITS");
        assert!(units.len() > 30, "{units:?}");
        let here = words(&[LIMIT_WORDS_TR, LIMIT_UNITS_TR, LIMIT_BEFORE_TR]);
        assert_eq!(
            here.difference(&units).collect::<Vec<_>>(),
            Vec::<&String>::new(),
            "said here, not the hub's"
        );
        assert_eq!(
            units.difference(&here).collect::<Vec<_>>(),
            Vec::<&String>::new(),
            "the hub's, with no Turkish"
        );
        assert_eq!(words(&[LIMIT_OF_TR]), list("PART_OF"));
        // Each in one table only: a word is a number's unit or a part with none.
        let all = LIMIT_WORDS_TR.len() + LIMIT_UNITS_TR.len() + LIMIT_BEFORE_TR.len();
        assert_eq!(all, here.len(), "a word in two tables");
    }

    /// An agent's change of a limit, as its chat's line says it: why it went at once or not,
    /// the limit's name when the hub gives one; the hub's English line in English, and for a
    /// part missing or not known.
    #[test]
    fn an_agents_limit_change_is_said_in_turkish_with_why_it_went() {
        let line = |class: &str, approval: &str| {
            json!({"key": "ui.fontSize", "class": class, "old": "13", "new": "16",
                "approval": approval})
        };
        let tr = |args: &Value| words_in(Lang::Tr, "limit_set_by_agent", args);
        assert_eq!(
            tr(&line("neutral", "none")).as_deref(),
            Some(
                "Bu sohbetin ajanı ui.fontSize limitini değiştirdi: 13 → 16 (nötr bir limit, \
                 hemen uygulandı)."
            )
        );
        assert_eq!(
            tr(&line("protective", "none")).as_deref(),
            Some(
                "Bu sohbetin ajanı ui.fontSize limitini değiştirdi: 13 → 16 (daha sıkı bir değer, \
                 hemen uygulandı)."
            )
        );
        assert_eq!(
            tr(&line("security", "card")).as_deref(),
            Some(
                "Bu sohbetin ajanı ui.fontSize limitini değiştirdi: 13 → 16 (kartında sen izin verdin)."
            )
        );
        let mut named = line("neutral", "none");
        named["label"] = "Yazı boyutu".into();
        assert_eq!(
            tr(&named).as_deref(),
            Some(
                "Bu sohbetin ajanı Yazı boyutu limitini değiştirdi: 13 → 16 (nötr bir limit, \
                 hemen uygulandı)."
            )
        );
        assert_eq!(
            words_in(Lang::En, "limit_set_by_agent", &line("neutral", "none")),
            None
        );
        // Its values from their parts, as its card says them; a part not known here keeps the
        // hub's words for that value only.
        let mut parts = line("protective", "none");
        parts["old"] = "no limit".into();
        parts["new"] = "30 messages/h".into();
        parts["oldParts"] = json!([{"unit": "no_limit"}]);
        parts["newParts"] = json!([{"n": 30, "unit": "messages_per_hour"}]);
        assert_eq!(
            tr(&parts).as_deref(),
            Some(
                "Bu sohbetin ajanı ui.fontSize limitini değiştirdi: sınır yok → 30 mesaj/sa (daha \
                 sıkı bir değer, hemen uygulandı)."
            )
        );
        parts["newParts"] = json!([{"n": 30, "unit": "parsecs"}]);
        assert_eq!(
            tr(&parts).as_deref(),
            Some(
                "Bu sohbetin ajanı ui.fontSize limitini değiştirdi: sınır yok → 30 messages/h \
                 (daha sıkı bir değer, hemen uygulandı)."
            )
        );
        assert_eq!(tr(&line("neutral", "else")), None);
        assert_eq!(tr(&line("else", "none")), None);
        for part in ["key", "class", "old", "new", "approval"] {
            let mut cut = line("neutral", "none");
            cut.as_object_mut().unwrap().remove(part);
            assert_eq!(tr(&cut), None, "{part}");
        }
        // As the page gets it: the line's text in Turkish.
        let item = json!({"id": "x", "n": 3, "rev": 0, "kind": "notice",
            "code": "limit_set_by_agent", "args": line("neutral", "none"),
            "text": "This chat's agent changed ui.fontSize from 13 to 16: a neutral limit, changed at once."});
        assert_eq!(
            for_page(&item)["text"],
            "Bu sohbetin ajanı ui.fontSize limitini değiştirdi: 13 → 16 (nötr bir limit, \
             hemen uygulandı)."
        );
    }

    /// An agent's loosening the hub refused, as its chat's line says it: its values from their
    /// parts, the limit's name when the hub gives one, only the user may; the hub's English line
    /// in English, for another reason, and for a part missing.
    #[test]
    fn an_agents_refused_loosening_is_said_in_turkish() {
        let line = || {
            json!({"key": "git.pushNeedsApproval", "class": "security", "old": "on",
                "wanted": "off", "oldParts": [{"unit": "on"}], "wantedParts": [{"unit": "off"}],
                "reason": "agent_cannot_loosen"})
        };
        let tr = |args: &Value| words_in(Lang::Tr, "limit_refused_for_agent", args);
        let said = |key: &str, old: &str, wanted: &str| {
            format!(
                "Bu sohbetin ajanı {key} limitini {old} → {wanted} yapmak istedi: reddedildi, \
                 ajan bunu gevşetemez; yalnız sen Ayarlar'dan ya da CLI'dan değiştirebilirsin."
            )
        };
        assert_eq!(
            tr(&line()),
            Some(said("git.pushNeedsApproval", "açık", "kapalı"))
        );
        let mut named = line();
        named["label"] = "Push onayı".into();
        assert_eq!(tr(&named), Some(said("Push onayı", "açık", "kapalı")));
        // A part not known here: the hub's words, for that value only.
        let mut unknown = line();
        unknown["wantedParts"] = json!([{"unit": "sometimes"}]);
        assert_eq!(
            tr(&unknown),
            Some(said("git.pushNeedsApproval", "açık", "off"))
        );
        let mut no_parts = line();
        no_parts.as_object_mut().unwrap().remove("oldParts");
        assert_eq!(
            tr(&no_parts),
            Some(said("git.pushNeedsApproval", "on", "kapalı"))
        );
        assert_eq!(words_in(Lang::En, "limit_refused_for_agent", &line()), None);
        let mut other = line();
        other["reason"] = "else".into();
        assert_eq!(tr(&other), None);
        for part in ["key", "old", "wanted", "reason"] {
            let mut cut = line();
            cut.as_object_mut().unwrap().remove(part);
            assert_eq!(tr(&cut), None, "{part}");
        }
        // As the page gets it: the line's text in Turkish.
        let item = json!({"id": "x", "n": 3, "rev": 0, "kind": "notice",
            "code": "limit_refused_for_agent", "args": line(),
            "text": "This chat's agent wanted to change git.pushNeedsApproval from on to off: \
                refused, an agent cannot loosen it; only you do, in the settings or the CLI."});
        assert_eq!(
            for_page(&item)["text"],
            said("git.pushNeedsApproval", "açık", "kapalı")
        );
    }

    #[test]
    fn a_notice_with_a_known_code_is_said_in_turkish_and_keeps_its_parts() {
        let tr = |code: &str, args: Value| words_in(Lang::Tr, code, &args);
        assert_eq!(
            tr("agent_exited", json!({"code": 3, "error": ""})).as_deref(),
            Some("Ajan süreci kapandı (kod 3). Yeniden başlatmak için mesajını yeniden gönder.")
        );
        assert_eq!(
            tr("agent_exited", json!({"code": null, "error": "boom"})).as_deref(),
            Some("Ajan süreci kapandı: boom. Yeniden başlatmak için mesajını yeniden gönder.")
        );
        // A command to run in a terminal is not in the line (a stop after it went with it when
        // copied): the page draws it under the line, `command`.
        let run = run_below(Lang::Tr);
        let sign_in = tr(
            "sign_in_needed",
            json!({"account": "is", "command": "CLAUDE_CONFIG_DIR='/x' claude"}),
        )
        .unwrap();
        assert_eq!(
            sign_in,
            format!(
                "\"is\" hesabı Claude Code'a henüz giriş yapmamış. Giriş için {run}, Claude \
                 açılınca /login yaz. Sonra mesajını yeniden gönder."
            )
        );
        // The sign-in that ended while the chat was at work: the same hint.
        let again = tr(
            "sign_in_again",
            json!({"account": "is", "command": "CLAUDE_CONFIG_DIR='/x' claude",
                "error": "the agent answered with error -32000: Authentication required"}),
        )
        .unwrap();
        assert_eq!(
            again,
            format!(
                "\"is\" hesabının Claude Code girişi sona ermiş. Yeniden giriş için {run}, \
                 Claude açılınca /login yaz. Sonra mesajını yeniden gönder."
            )
        );
        // What is still to install, a step at a time: the command for a terminal when the hub
        // has one, and the page that says how when it has one too; else the page.
        assert_eq!(
            tr(
                "setup_needed",
                json!({"what": "claude", "command": "curl -fsSL https://claude.ai/install.sh | bash", "url": ""})
            ),
            Some(format!(
                "Claude Code (`claude` komutu) kurulu değil; giriş için gerekli. Kurmak için \
                 {run}. Sonra mesajını yeniden gönder."
            ))
        );
        assert_eq!(
            tr(
                "setup_needed",
                json!({"what": "node", "command": "brew install node", "url": "https://nodejs.org"})
            ),
            Some(format!(
                "Node.js (`node`) bulunamadı; Claude Code'un bağdaştırıcısı onunla çalışıyor. \
                 Kurmak için {run} (ya da başka bir yol için https://nodejs.org sayfasına bak). \
                 Sonra mesajını yeniden gönder."
            ))
        );
        assert_eq!(
            tr(
                "setup_needed",
                json!({"what": "node", "command": "", "url": "https://nodejs.org"})
            )
            .as_deref(),
            Some(
                "Node.js (`node`) bulunamadı; Claude Code'un bağdaştırıcısı onunla çalışıyor. \
                 https://nodejs.org sayfasındaki gibi kur. Sonra mesajını yeniden gönder."
            )
        );
        assert_eq!(
            tr(
                "setup_needed",
                json!({"what": "adapter", "command": "npm install x", "url": ""})
            ),
            Some(format!(
                "Claude Code'un ACP bağdaştırıcısı kurulu değil. Kurmak için {run}. Sonra \
                 mesajını yeniden gönder."
            ))
        );
        // In English too (the hub's own line has the command in it).
        assert_eq!(
            words_in(
                Lang::En,
                "setup_needed",
                &json!({"what": "node", "command": "brew install node", "url": "https://nodejs.org"})
            ),
            Some(format!(
                "Node.js (`node`) was not found; Claude Code's adapter runs on it. To install \
                 it, {} (or see https://nodejs.org for another way). Then send your message again.",
                run_below(Lang::En)
            ))
        );
        let en = words_in(
            Lang::En,
            "sign_in_needed",
            &json!({"account": "is", "command": "CLAUDE_CONFIG_DIR='/x' claude"}),
        )
        .unwrap();
        assert!(
            en.starts_with("The account \"is\" is not signed in"),
            "{en}"
        );
        // No command, nothing to run below: the hub's line stays.
        assert_eq!(
            tr("sign_in_needed", json!({"account": "is", "command": " "})),
            None
        );
        // Something else to install, which this pane has no words for: the hub's line stays.
        assert_eq!(
            tr(
                "setup_needed",
                json!({"what": "git", "command": "", "url": ""})
            ),
            None
        );
        assert_eq!(
            tr("turn_failed", json!({"error": "boom"})).as_deref(),
            Some("Tur başarısız oldu: boom")
        );
        assert_eq!(
            tr(
                "agent_too_slow",
                json!({"seconds": 30.0, "during": "opening", "install": "npm i x"})
            )
            .as_deref(),
            Some(
                "Ajan oturumunu başlatırken 30 saniye içinde cevap vermedi. Sürerse Claude Code \
                 bağdaştırıcısını aşağıdaki komutla yeniden kur. Sonra mesajını yeniden gönder."
            )
        );
        assert_eq!(
            tr(
                "setting_failed",
                json!({"kind": "effort", "value": "high", "error": ""})
            )
            .as_deref(),
            Some("Düşünme düzeyi \"high\" olarak ayarlanamadı: ajan zamanında cevap vermedi.")
        );
        assert_eq!(
            tr(
                "handed_from",
                json!({"name": "Chat 1", "account": "is", "title": ""})
            )
            .as_deref(),
            Some("Chat 1 (is) sohbetinden devralındı: —")
        );
    }

    /// A turn the hub gave up (its agent did not answer the stop) is said in v2's words, with
    /// no args.
    #[test]
    fn a_stop_the_agent_did_not_answer_says_the_chat_is_free_again() {
        let tz = TimeZone::get("Europe/Istanbul").unwrap();
        let now = Timestamp::now();
        let say = |lang| words_at(lang, "stop_forced", &json!({}), now, &tz);
        assert_eq!(
            say(Lang::Tr).as_deref(),
            Some("Ajan durdurma isteğine cevap vermedi; sohbet yeniden serbest.")
        );
        assert_eq!(
            say(Lang::En).as_deref(),
            Some("The agent did not answer the stop; the chat is free again.")
        );
    }

    #[test]
    fn a_quota_warning_says_the_window_the_use_and_when_it_resets() {
        let tz = TimeZone::get("Europe/Istanbul").unwrap();
        let now: Timestamp = "2026-01-01T09:00:00+03:00".parse().unwrap();
        let at = |when: &str| when.parse::<Timestamp>().unwrap().as_millisecond();
        let notice = |lang, args: Value| words_at(lang, "quota_warn", &args, now, &tz);
        let w = json!({"account": "is", "at": 80, "name": "win5h", "percent": 82.7,
            "resetsAt": at("2026-01-01T14:00:00+03:00")});
        assert_eq!(
            notice(Lang::Tr, w.clone()).as_deref(),
            Some(
                "\"is\" hesabı, kullanım yüksek: 5 saatlik sınırın %82 kadarı kullanıldı. Sıfırlanma: 14:00."
            )
        );
        assert_eq!(
            notice(Lang::En, w.clone()).as_deref(),
            Some(
                "The \"is\" account, usage is high: 82% of the 5-hour limit is used. Resets 14:00."
            )
        );
        // Its name when the hub gives it; the higher share; a model's week, tomorrow.
        let w = json!({"account": "is", "label": "İş", "at": 95, "name": "winWeek",
            "group": "Opus", "percent": 96, "resetsAt": at("2026-01-02T07:00:00+03:00")});
        assert_eq!(
            notice(Lang::Tr, w.clone()).as_deref(),
            Some(
                "\"İş\" hesabı, sınır dolmak üzere: haftalık (Opus) sınırın %96 kadarı kullanıldı. Sıfırlanma: yarın 07:00."
            )
        );
        assert_eq!(
            notice(Lang::En, w).as_deref(),
            Some(
                "The \"İş\" account, near the limit: 96% of the weekly (Opus) limit is used. Resets tomorrow 07:00."
            )
        );
        // The account's row: no name; no reset said (or one past), no time.
        let row = |lang, w: Value| quota_line_at(lang, &w, None, now, &tz);
        assert_eq!(
            row(
                Lang::Tr,
                json!({"at": 80, "name": "winWeek", "percent": 80})
            )
            .as_deref(),
            Some("Kullanım yüksek: haftalık sınırın %80 kadarı kullanıldı.")
        );
        assert_eq!(
            row(
                Lang::En,
                json!({"at": 95, "name": "win5h", "percent": 99.9,
                "resetsAt": at("2025-12-31T09:00:00+03:00")})
            )
            .as_deref(),
            Some("Near the limit: 99% of the 5-hour limit is used.")
        );
        assert_eq!(row(Lang::Tr, json!({"at": 80, "name": "win5h"})), None);
        assert_eq!(
            notice(Lang::Tr, json!({"at": 80, "name": "win5h", "percent": 81})),
            None
        );
    }

    #[test]
    fn a_limit_says_when_it_opens_as_the_chats_last_line_does() {
        let tz = TimeZone::get("Europe/Istanbul").unwrap();
        let now: Timestamp = "2026-01-01T09:00:00+03:00".parse().unwrap();
        let at = |when: &str| when.parse::<Timestamp>().unwrap().as_millisecond();
        let say = |args: Value| words_at(Lang::Tr, "usage_limit", &args, now, &tz);
        assert_eq!(
            say(json!({"resetsAt": at("2026-01-01T19:00:00+03:00"), "error": "x"})).as_deref(),
            Some("Hesabın kullanım limiti doldu; 19:00'de açılır.")
        );
        assert_eq!(
            say(json!({"resetsAt": at("2026-01-02T07:00:00+03:00"), "error": "x"})).as_deref(),
            Some("Hesabın kullanım limiti doldu; yarın 07:00'de açılır.")
        );
        assert_eq!(
            say(json!({"resetsAt": null, "error": "x"})).as_deref(),
            Some("Hesabın kullanım limiti doldu.")
        );
        let en = |args: Value| words_at(Lang::En, "usage_limit", &args, now, &tz);
        assert_eq!(
            en(json!({"resetsAt": at("2026-01-02T07:00:00+03:00")})).as_deref(),
            Some("The account's usage limit is reached; it opens at tomorrow 07:00.")
        );
        assert_eq!(
            en(json!({"resetsAt": null})).as_deref(),
            Some("The account's usage limit is reached.")
        );
    }

    #[test]
    fn a_refused_attachment_is_said_in_turkish_by_its_code() {
        let say =
            |code: &str, args: Value| refused_in(Lang::Tr, &json!({"code": code, "args": args}));
        assert_eq!(
            say("attachment_too_many", json!({"max": 10})).as_deref(),
            Some("Bir mesajda en çok 10 dosya olabilir.")
        );
        assert_eq!(
            say("attachment_missing", json!({"path": "/w/a.txt"})).as_deref(),
            Some("\"/w/a.txt\" dosyası yerinde yok (ya da tam yol değil); yeniden ekle.")
        );
        assert_eq!(
            say(
                "attachment_bad_type",
                json!({"name": "a.dat", "mimeType": "text"})
            )
            .as_deref(),
            Some(
                "\"a.dat\" türünü \"text\" diye bildiriyor; bu bir medya türü değil (text/plain \
                 gibi olmalı)."
            )
        );
        assert_eq!(
            say("attachment_bad_data", json!({"name": "a.png"})).as_deref(),
            Some("\"a.png\" bozuk geldi; yeniden yapıştır.")
        );
        assert_eq!(
            say(
                "attachment_too_large",
                json!({"name": "a.png", "size": 6_815_744, "max": 5_242_880})
            )
            .as_deref(),
            Some("\"a.png\" 6.5 MB; en çok 5 MB olabilir.")
        );
        // The most a file may be is the hub's word (`max`), not the line's, and the line names
        // the limit that sets it.
        assert_eq!(
            say(
                "attachment_too_large",
                json!({"name": "a.zip", "size": 62_914_560, "max": 52_428_800,
                    "setting": "chat.dropMax"})
            )
            .as_deref(),
            Some("\"a.zip\" 60.0 MB; en çok 50 MB olabilir (ayar: chat.dropMax).")
        );
        assert_eq!(
            say(
                "attachment_save_failed",
                json!({"name": "a.png", "error": "disk full"})
            )
            .as_deref(),
            Some("\"a.png\" saklanamadı: disk full")
        );
        // The message itself longer than chat.draftMax: the line names the limit.
        assert_eq!(
            say(
                "message_too_long",
                json!({"length": 10_001, "max": 10_000, "setting": "chat.draftMax"})
            )
            .as_deref(),
            Some("Mesaj 10001 karakter; en çok 10000 karakter olabilir (ayar: chat.draftMax).")
        );
        // Another code, an arg that is missing, English: the hub's message.
        assert_eq!(say("a_new_code", json!({})), None);
        assert_eq!(say("attachment_too_large", json!({"name": "a.png"})), None);
        assert_eq!(say("message_too_long", json!({"length": 10_001})), None);
        let known = json!({"code": "attachment_too_many", "args": {"max": 10}});
        assert_eq!(refused_in(Lang::En, &known), None);
    }

    #[test]
    fn the_hubs_own_message_has_its_label_in_turkish() {
        let ask =
            json!({"kind": "user", "id": "u1", "text": "Write a summary.", "label": "Handover"});
        let page = labelled(&ask);
        assert_eq!(
            (&page["label"], &page["text"]),
            (&json!("Devir"), &ask["text"])
        );
        // The user's own message, and another label, stay.
        let mine = json!({"kind": "user", "id": "u2", "text": "merhaba"});
        assert_eq!(labelled(&mine), mine);
        let other = json!({"kind": "user", "id": "u3", "text": "x", "label": "Phone"});
        assert_eq!(labelled(&other), other);
    }

    #[test]
    fn who_stopped_a_turn_is_said_in_turkish() {
        let args = json!({"name": "Chat 1", "chat": "hub:1"});
        assert_eq!(
            words_in(Lang::Tr, "stopped_by", &args).as_deref(),
            Some("Bu turu Chat 1 durdurdu: ekibin bir ajanı.")
        );
        assert_eq!(words_in(Lang::En, "stopped_by", &args), None);
        assert_eq!(words_in(Lang::Tr, "stopped_by", &json!({})), None);
    }

    /// An MCP client outside Faustian that started a chat or stopped a turn (HUB-31): said in
    /// Turkish by its name, and the account it started it with; English is the hub's own line,
    /// and a notice without them keeps the hub's too.
    #[test]
    fn an_outside_clients_start_and_stop_are_said_in_turkish() {
        let args = json!({"name": "Desk (MCP)", "account": "Claude Code · İş"});
        assert_eq!(
            words_in(Lang::Tr, "started_by_client", &args).as_deref(),
            Some(
                "Bu sohbeti Desk (MCP) Claude Code · İş ile başlattı: Faustian'ın dışındaki bir \
                 MCP istemcisi."
            )
        );
        assert_eq!(
            words_in(Lang::Tr, "stopped_by_client", &args).as_deref(),
            Some("Bu turu Desk (MCP) durdurdu: Faustian'ın dışındaki bir MCP istemcisi.")
        );
        for code in ["started_by_client", "stopped_by_client"] {
            assert_eq!(words_in(Lang::En, code, &args), None, "{code}");
            assert_eq!(words_in(Lang::Tr, code, &json!({})), None, "{code}");
        }
        assert_eq!(
            words_in(
                Lang::Tr,
                "started_by_client",
                &json!({"name": "Desk (MCP)"})
            ),
            None
        );
    }

    /// g19yb1's card (`reach_ask`): what the agent asks, by op, in Turkish and in English; its
    /// options by kind ("Allow" is for an hour); the notices and the card's short line of one
    /// not answered, closed by a restart or by a closed chat; the reach setting's names.
    #[test]
    fn an_agents_reach_card_says_what_it_asks_in_turkish() {
        let card = |op: Value| {
            let mut args = json!({"from": "hub:1", "fromName": "Chat 1"});
            args.as_object_mut()
                .unwrap()
                .extend(op.as_object().unwrap().clone());
            words_in(Lang::Tr, "reach_ask", &args)
        };
        let cases = [
            (
                json!({"op": "read"}),
                "Chat 1 bu sohbetin mesajlarını okumak istiyor.",
            ),
            (
                json!({"op": "message", "text": "selam"}),
                "Chat 1 bu sohbete mesaj göndermek istiyor.",
            ),
            (
                json!({"op": "stop"}),
                "Chat 1 bu sohbette süren turu durdurmak istiyor.",
            ),
            (
                json!({"op": "flag", "flag": "starred", "on": true}),
                "Chat 1 bu sohbeti takibe almak istiyor.",
            ),
            (
                json!({"op": "flag", "flag": "starred", "on": false}),
                "Chat 1 bu sohbeti takipten çıkarmak istiyor.",
            ),
            (
                json!({"op": "flag", "flag": "important", "on": true}),
                "Chat 1 bu sohbeti önemli olarak işaretlemek istiyor.",
            ),
            (
                json!({"op": "flag", "flag": "important", "on": false}),
                "Chat 1 bu sohbetin önemli işaretini kaldırmak istiyor.",
            ),
            (
                json!({"op": "option", "settings": {"model": "opus", "effort": "high", "mode": "plan"},
                    "names": {"model": "Opus", "effort": "High", "mode": "Plan"}}),
                "Chat 1 bu sohbetin ayarlarını değiştirmek istiyor: model Opus, efor yüksek, kip Önce plan.",
            ),
            (
                json!({"op": "option", "settings": {"model": "default"}, "names": {}}),
                "Chat 1 bu sohbetin ayarlarını değiştirmek istiyor: model Varsayılan model.",
            ),
            (
                json!({"op": "option", "settings": {}, "names": {}}),
                "Chat 1 bu sohbetin ayarlarını değiştirmek istiyor.",
            ),
        ];
        for (op, said) in cases {
            assert_eq!(card(op.clone()).as_deref(), Some(said), "{op}");
        }
        for op in [
            json!({"op": "fly"}),
            json!({"op": "flag", "flag": "pinned"}),
            json!({}),
        ] {
            assert_eq!(card(op.clone()), None, "{op}");
        }
        assert_eq!(
            words_in(Lang::Tr, "reach_ask", &json!({"op": "read"})),
            None
        );
        let en = |op: Value| {
            let mut args = json!({"from": "hub:1", "fromName": "Chat 1"});
            args.as_object_mut()
                .unwrap()
                .extend(op.as_object().unwrap().clone());
            words_in(Lang::En, "reach_ask", &args)
        };
        let cases = [
            (
                json!({"op": "read"}),
                "Chat 1 wants to read this chat's messages.",
            ),
            (
                json!({"op": "message", "text": "hi"}),
                "Chat 1 wants to send this chat a message.",
            ),
            (
                json!({"op": "stop"}),
                "Chat 1 wants to stop the turn running in this chat.",
            ),
            (
                json!({"op": "flag", "flag": "starred", "on": true}),
                "Chat 1 wants to follow this chat.",
            ),
            (
                json!({"op": "flag", "flag": "starred", "on": false}),
                "Chat 1 wants to stop following this chat.",
            ),
            (
                json!({"op": "flag", "flag": "important", "on": true}),
                "Chat 1 wants to mark this chat important.",
            ),
            (
                json!({"op": "flag", "flag": "important", "on": false}),
                "Chat 1 wants to remove this chat's important mark.",
            ),
            (
                json!({"op": "option", "settings": {"model": "opus", "effort": "high", "mode": "plan"},
                    "names": {"model": "Opus", "effort": "High", "mode": "Plan"}}),
                "Chat 1 wants to change this chat's settings: model Opus, effort High, mode Plan first.",
            ),
            (
                json!({"op": "option", "settings": {}, "names": {}}),
                "Chat 1 wants to change this chat's settings.",
            ),
        ];
        for (op, said) in cases {
            assert_eq!(en(op.clone()).as_deref(), Some(said), "{op}");
        }
        assert_eq!(en(json!({"op": "fly"})), None);

        let opts: Vec<_> = ["allow_once", "allow_always", "reject_once", "other"]
            .iter()
            .map(|k| reach_option_in(Lang::Tr, "reach_ask", k))
            .collect();
        assert_eq!(
            opts,
            [
                Some("1 saat izin ver"),
                Some("Her zaman izin ver"),
                Some("Reddet"),
                None
            ]
        );
        assert_eq!(
            ["allow_once", "allow_always", "reject_once", "other"].map(|k| reach_option_in(
                Lang::En,
                "reach_ask",
                k
            )),
            [
                Some("Allow for an hour"),
                Some("Always allow"),
                Some("Deny"),
                None
            ]
        );
        assert_eq!(reach_option_in(Lang::Tr, "other_card", "allow_once"), None);

        let from = json!({"from": "hub:1", "fromName": "Chat 1"});
        assert_eq!(
            words_in(Lang::Tr, "reach_timeout", &from).as_deref(),
            Some("Cevap verilmedi; Chat 1 bu sohbete ulaşamadı.")
        );
        assert_eq!(
            words_in(Lang::Tr, "reach_restart", &from).as_deref(),
            Some("Faustian yeniden başladı; kart cevapsız kapandı. Chat 1 bu sohbete ulaşamadı.")
        );
        assert_eq!(words_in(Lang::En, "reach_timeout", &from), None);
        assert_eq!(
            ["timeout", "restart", "cancelled", "you"].map(|w| reach_closed_in(Lang::Tr, w)),
            [
                Some("Reddedildi (cevap gelmedi)"),
                Some("Kapandı (Faustian yeniden başladı)"),
                Some("İptal (sohbet kapatıldı)"),
                None
            ]
        );
        assert_eq!(
            ["timeout", "restart", "cancelled", "you"].map(|w| reach_closed_in(Lang::En, w)),
            [
                Some("Denied (no answer came)"),
                Some("Closed (Faustian started again)"),
                Some("Cancelled (the chat was closed)"),
                None
            ]
        );

        assert_eq!(
            ["ask", "linked", "all", "x"].map(|k| reach_setting_in(Lang::Tr, k)),
            [
                Some("Her seferinde sor"),
                Some("Yalnız aynı işteki ajanlar"),
                Some("Tüm ajanlar"),
                None
            ]
        );
        assert_eq!(
            reach_setting_in(Lang::En, "linked"),
            Some("Only agents on the same work")
        );
    }

    #[test]
    fn who_started_a_teams_chat_is_said_in_turkish() {
        let args = json!({"name": "Chat 1", "chat": "hub:1"});
        assert_eq!(
            words_in(Lang::Tr, "started_by", &args).as_deref(),
            Some("Bu sohbeti Chat 1 başlattı: ekibin bir ajanı, onun hesabıyla, onun klasöründe.")
        );
        // English is the hub's own line; a notice with no name keeps the hub's too.
        assert_eq!(words_in(Lang::En, "started_by", &args), None);
        assert_eq!(
            words_in(Lang::Tr, "started_by", &json!({"chat": "hub:1"})),
            None
        );
    }

    #[test]
    fn a_heic_picture_that_went_as_it_came_is_said_in_turkish() {
        let say = |reason: &str| {
            let args = json!({"name": "photo.HEIC", "reason": reason, "error": "sips could not read it (exit status: 13)"});
            words_in(Lang::Tr, "attachment_not_converted", &args)
        };
        assert_eq!(
            say("no_converter").as_deref(),
            Some(
                "\"photo.HEIC\" bir HEIC resmi; ajanlar bunu okuyamıyor. Faustian HEIC'i yalnızca \
                 macOS'ta JPEG'e çeviriyor, bu yüzden dosya olarak gidiyor."
            )
        );
        // The system's words are not said.
        assert_eq!(
            say("failed").as_deref(),
            Some(
                "\"photo.HEIC\" bir HEIC resmi; ajanlar bunu okuyamıyor ve JPEG'e çevrilemedi, bu \
                 yüzden dosya olarak gidiyor."
            )
        );
        // English is the hub's own line; a notice with no name keeps the hub's too.
        assert_eq!(
            words_in(
                Lang::En,
                "attachment_not_converted",
                &json!({"name": "a", "reason": "failed"})
            ),
            None
        );
        assert_eq!(
            words_in(
                Lang::Tr,
                "attachment_not_converted",
                &json!({"reason": "failed"})
            ),
            None
        );
    }

    #[test]
    fn a_balance_card_says_what_happened_and_the_way_on_in_v2s_words() {
        crate::outcome::set_language(Lang::Tr);
        let card = json!({"kind": "balance", "state": "ask", "reason": "402", "retry": "x"});
        assert_eq!(
            balance_card(&card)["text"],
            "Hesabın bu model için bakiyesi ya da kredisi kalmadı. Bu ajan ücretsiz model \
             sunmuyor: sohbeti başka bir hesaba devredebilirsin."
        );
        let mut free = card.clone();
        free["free"] = json!({"id": "model", "value": "zen-free", "name": "Zen (free)"});
        let out = balance_card(&free);
        assert_eq!(
            out["text"],
            "Hesabın bu model için bakiyesi ya da kredisi kalmadı. Ücretsiz bir modelle devam \
             edebilir ya da sohbeti başka bir hesaba devredebilirsin."
        );
        assert_eq!(
            (&out["reason"], &out["free"]),
            (&free["reason"], &free["free"])
        );
        // One that says it already keeps it.
        let mut said = card.clone();
        said["text"] = json!("as it came");
        assert_eq!(balance_card(&said)["text"], "as it came");
    }

    #[test]
    fn a_balance_cards_free_model_is_said_in_turkish_and_why_it_could_not_be_put_on() {
        assert_eq!(
            words_in(
                Lang::Tr,
                "balance_free_on",
                &json!({"model": "zen-free", "name": "Zen (free)"})
            )
            .as_deref(),
            Some("Ücretsiz model Zen (free) seçildi; son mesaj yeniden gönderiliyor.")
        );
        assert_eq!(
            words_in(
                Lang::Tr,
                "balance_free_refused",
                &json!({"model": "zen-free"})
            )
            .as_deref(),
            Some("Ajan ücretsiz modele geçmedi; başka bir hesap seç.")
        );
        // English is the hub's own line; a notice with no name keeps the hub's too.
        assert_eq!(
            words_in(Lang::En, "balance_free_on", &json!({"name": "Zen"})),
            None
        );
        assert_eq!(
            words_in(Lang::Tr, "balance_free_on", &json!({"model": "z"})),
            None
        );
        // Each of chat.balanceFree's refusals by its code, never the hub's raw message.
        for (code, tr, en) in [
            (
                "NOT_FOUND",
                "Bu bakiye kartı artık yok.",
                "This balance card is gone.",
            ),
            (
                "CONFLICT",
                "Bu kart zaten cevaplandı.",
                "This card was answered already.",
            ),
            (
                "REFUSED",
                "Bu ajan ücretsiz model sunmuyor: sohbeti başka bir hesaba devredebilirsin.",
                "This agent offers no free model: hand the chat to another account.",
            ),
            (
                "FAILED",
                "Ajan çalışmıyor, ücretsiz modele geçilemedi. Sohbet yeniden çalışınca tekrar dene.",
                "The agent is not running, so the free model could not be put on. Try again once \
                 the chat runs.",
            ),
        ] {
            assert_eq!(balance_free_failed(Lang::Tr, Some(code)), tr, "{code}");
            assert_eq!(balance_free_failed(Lang::En, Some(code)), en, "{code}");
        }
        assert_eq!(
            balance_free_failed(Lang::Tr, None),
            "Ücretsiz modele geçilemedi."
        );
        assert_eq!(
            balance_free_failed(Lang::Tr, Some("TIMEOUT")),
            "Ücretsiz modele geçilemedi."
        );
    }

    /// v2's `wiProtocolProblem` and `wiProtocolRefused` in Turkish (i18n.js).
    #[test]
    fn an_item_line_not_read_or_refused_is_said_in_turkish_as_v2_says_it() {
        let problem = json!({"problem": "not understood: ITEM: nonsense"});
        assert_eq!(
            words_in(Lang::Tr, "item_line_not_read", &problem).as_deref(),
            Some("İş: okunamadı: not understood: ITEM: nonsense")
        );
        let error = json!({"error": "not allowed: an agent may not set status done here"});
        assert_eq!(
            words_in(Lang::Tr, "item_line_refused", &error).as_deref(),
            Some("İş: not allowed: an agent may not set status done here")
        );
        // English is the hub's own line (v2's "Work item: …"); so is one with its arg missing.
        assert_eq!(words_in(Lang::En, "item_line_refused", &error), None);
        assert_eq!(words_in(Lang::Tr, "item_line_refused", &json!({})), None);
    }

    /// v2's `wiDraftsMade` in Turkish (i18n.js).
    #[test]
    fn a_planners_drafts_are_said_in_turkish_as_v2_says_them() {
        assert_eq!(
            words_in(Lang::Tr, "item_drafts_made", &json!({"count": 3})).as_deref(),
            Some("Projeye 3 taslak iş eklendi. Planı Projeler görünümünde kabul et.")
        );
        assert_eq!(
            words_in(Lang::En, "item_drafts_made", &json!({"count": 3})),
            None
        );
        assert_eq!(words_in(Lang::Tr, "item_drafts_made", &json!({})), None);
    }

    /// v2's `wiVerdictApplied`, `wiVerdictRecommended` and `wiFindingsLogged` in Turkish.
    #[test]
    fn a_reviewers_findings_and_verdict_are_said_in_turkish_as_v2_says_them() {
        let said = |code: &str, args: Value| words_in(Lang::Tr, code, &args);
        assert_eq!(
            said("item_review_applied", json!({"status": "accepted"})).as_deref(),
            Some("İnceleme uygulandı: Kabul edildi.")
        );
        assert_eq!(
            said("item_review_applied", json!({"status": "reopened"})).as_deref(),
            Some("İnceleme uygulandı: Geri gönderildi.")
        );
        assert_eq!(
            said("item_review_recommended", json!({"verdict": "accept"})).as_deref(),
            Some("İnceleme kaydedildi; \"accept\" kararı kullanıcı için bir öneri.")
        );
        assert_eq!(
            said("item_findings_logged", json!({"count": 2})).as_deref(),
            Some("2 bulgu kaydedildi.")
        );
        // A status it has no word for, or English, is the hub's own line.
        assert_eq!(said("item_review_applied", json!({"status": "done"})), None);
        assert_eq!(
            words_in(Lang::En, "item_findings_logged", &json!({"count": 2})),
            None
        );
    }

    #[test]
    fn the_end_of_the_agents_chain_is_said_in_turkish() {
        assert_eq!(
            words_in(Lang::Tr, "team_hops", &json!({"max": 6})).as_deref(),
            Some(
                "Ajanların birbirine yazdığı mesajlar burada durdu: art arda en çok 6 olabilir. \
                 Devam etmesi için ajana yaz."
            )
        );
        // English is the hub's own line; so is a notice whose `max` is no number.
        assert_eq!(words_in(Lang::En, "team_hops", &json!({"max": 6})), None);
        assert_eq!(
            words_in(Lang::Tr, "team_hops", &json!({"max": "six"})),
            None
        );
    }

    #[test]
    fn the_handovers_way_is_said_in_turkish() {
        let say = |way: &str, reason: &str| {
            let args = json!({"way": way, "reason": reason, "name": "Chat 1"});
            words_in(Lang::Tr, "handover_way", &args)
        };
        assert_eq!(
            say("transcript", "").as_deref(),
            Some("Devir, sohbetin dökümüyle yapıldı.")
        );
        assert_eq!(
            say("summary", "").as_deref(),
            Some("Devir, Chat 1 sohbetinin yazdığı özetle yapıldı.")
        );
        assert_eq!(
            say("summary_by_next", "limit").as_deref(),
            Some(
                "Chat 1 özet yazamadı: hesabının kullanım limiti dolu. Dökümü bu sohbet \
                 kendisi özetliyor."
            )
        );
        assert_eq!(
            say("summary_by_next", "failed").as_deref(),
            Some("Chat 1 özet yazamadı. Dökümü bu sohbet kendisi özetliyor.")
        );
        // A way that came after this table keeps the hub's line.
        assert_eq!(say("by_pigeon", ""), None);
    }

    /// An agent that did not start says why in short by the hub's `kind`, then what to do, in
    /// both languages; the agent's own words are kept apart, for under the line. A kind this
    /// pane does not know (or none) leaves the line as it was, with the agent's words in it.
    #[test]
    fn an_agent_that_did_not_start_says_why_in_short_and_keeps_its_words_apart() {
        let args = |kind: Value, code: Value| {
            json!({"kind": kind, "code": code, "error": " spawn claude-agent-acp: No such file ",
                "install": "npm i -g x"})
        };
        let tr = |kind: &str, code: Value| {
            did_not_start(Lang::Tr, &args(json!(kind), code)).map(|(line, _)| line)
        };
        // The command is under the line, not in it (`command`, [`for_page`]).
        let then = "Sürerse Claude Code bağdaştırıcısını aşağıdaki komutla yeniden kur. Sonra \
                    mesajını yeniden gönder.";
        for (kind, code, why) in [
            ("exited", json!(1), "Ajan başlamadı: 1 koduyla kapandı."),
            (
                "exited",
                Value::Null,
                "Ajan başlamadı: bir sinyalle durduruldu.",
            ),
            (
                "not_found",
                Value::Null,
                "Ajan başlamadı: komutu bulunamadı.",
            ),
            (
                "no_permission",
                Value::Null,
                "Ajan başlamadı: komutunu çalıştırma izni yok.",
            ),
            ("other", Value::Null, "Ajan başlamadı."),
        ] {
            assert_eq!(
                tr(kind, code).as_deref(),
                Some(format!("{why} {then}").as_str())
            );
        }
        let (line, words) = did_not_start(Lang::En, &args(json!("exited"), json!(127))).unwrap();
        assert_eq!(
            line,
            "The agent did not start: its process exited with code 127. If it keeps happening, \
             reinstall Claude Code's adapter with the command below. Then send your message \
             again."
        );
        assert_eq!(words, "spawn claude-agent-acp: No such file");
        assert_eq!(tr("napping", json!(1)), None);
        assert_eq!(
            did_not_start(Lang::Tr, &json!({"error": "e", "install": "i"})),
            None
        );

        // On the page: the short line, the agent's words as its detail under "Ayrıntı".
        crate::outcome::set_language(Lang::Tr);
        let item = |args: Value| {
            json!({"kind": "notice", "id": "n1", "text": "the hub's line",
            "code": "agent_did_not_start", "args": args})
        };
        let page = for_page(&item(args(json!("not_found"), Value::Null)));
        assert!(
            page["text"]
                .as_str()
                .unwrap()
                .starts_with("Ajan başlamadı: komutu bulunamadı. ")
        );
        assert_eq!(page["detail"], "spawn claude-agent-acp: No such file");
        assert_eq!(page["detailLabel"], "Ayrıntı");
        // No kind: the line as before, the agent's words in it, nothing under it.
        let old = for_page(&item(json!({"error": "boom", "install": "i"})));
        assert!(old["text"].as_str().unwrap().contains("boom"), "{old}");
        assert!(old.get("detail").is_none(), "{old}");
    }

    /// Every code of the schema's list has a line (but the adapter's own note).
    #[test]
    fn every_code_the_hub_writes_has_a_line() {
        let args = json!({
            "account": "a", "command": "c", "error": "e", "install": "i", "seconds": 5.0,
            "during": "starting", "from": "f", "to": "t", "kind": "mode", "value": "v",
            "current": "cur", "reason": "r", "code": 1, "name": "n", "title": "ti", "note": "no",
            "way": "summary", "max": 3, "what": "node", "url": "u", "tried": "0.116.0",
            "path": "p",
        });
        for code in [
            "sign_in_needed",
            "sign_in_again",
            "setup_needed",
            "adapter_version",
            "adapter_from_v2",
            "not_saved",
            "start_failed",
            "agent_did_not_start",
            "agent_too_slow",
            "session_not_resumed",
            "session_failed",
            "auto_mode_stuck",
            "auto_mode_set_back",
            "setting_missing",
            "setting_not_offered",
            "setting_auto_mode",
            "setting_failed",
            "turn_ended",
            "turn_failed",
            "usage_limit",
            "agent_exited",
            "handed_from",
            "handed_to",
            "handover_failed",
            "handover_way",
            "team_hops",
            "started_by",
            "stopped_by",
            "stop_forced",
        ] {
            assert!(words_in(Lang::Tr, code, &args).is_some(), "{code}");
        }
        assert_eq!(words_in(Lang::Tr, "agent_note", &args), None);
    }

    /// The agent's reasoning efforts ("High") are said in Turkish as levels, by their value
    /// or their name; English and an effort not known keep the agent's name.
    #[test]
    fn an_effort_is_said_as_a_level() {
        for (value, name, tr) in [
            ("low", "Low", "düşük"),
            ("medium", "Medium", "orta"),
            ("high", "High", "yüksek"),
            ("xhigh", "Extra high", "çok yüksek"),
            ("max", "Max", "en yüksek"),
            ("e2", "High", "yüksek"),
            ("full", "Full", "Full"),
        ] {
            assert_eq!(effort_name(Lang::Tr, value, name), tr, "{value}");
            assert_eq!(effort_name(Lang::En, value, name), name, "{value}");
        }
        // A page row's levels: the names change, the values stay.
        let meta = crate::pane::page_meta(&json!({"options": [{"id": "effort",
            "category": "thought_level", "current": "high", "currentName": "High",
            "choices": [{"value": "low", "name": "Low"}, {"value": "high", "name": "High"}]},
            {"id": "model", "category": "model", "current": "opus", "currentName": "High",
            "choices": [{"value": "opus", "name": "High"}]}]}));
        let effort = &meta["options"][0];
        assert_eq!(
            (&effort["currentName"], &effort["current"]),
            (&json!("yüksek"), &json!("high"))
        );
        assert_eq!(
            effort["choices"][0],
            json!({"value": "low", "name": "düşük"})
        );
        // Not the model's row.
        assert_eq!(meta["options"][1]["currentName"], "High");
    }

    /// The agent's own mode names ("Auto", "Manual") are said as the new agent dialog and the
    /// chat's chip say them, in both languages; a name not known stays.
    #[test]
    fn a_mode_is_named_as_the_dialog_names_it() {
        let set_back = json!({"from": "Auto", "to": "Manual"});
        assert_eq!(
            words_in(Lang::Tr, "auto_mode_set_back", &set_back).unwrap(),
            "Ajan sormadan iş yapan \"Otomatik\" kipinde başladı; sohbet \"Her şeyi sor\" kipine \
             alındı. Başka bir kipi sohbetin ayarlarından seçebilirsin."
        );
        let en = words_in(Lang::En, "auto_mode_set_back", &set_back).unwrap();
        assert!(
            en.starts_with("The agent started in \"Automatic\"")
                && en.contains("set to \"Ask every time\"."),
            "{en}"
        );
        let stuck = json!({"from": "bypassPermissions", "to": "default", "error": ""});
        let tr = words_in(Lang::Tr, "auto_mode_stuck", &stuck).unwrap();
        assert!(
            tr.contains("\"Sormadan\" kipinde")
                && tr.contains("\"Her şeyi sor\" kipine alınamadı;"),
            "{tr}"
        );
        let asked = json!({"value": "bypassPermissions", "current": "Manual"});
        let tr = words_in(Lang::Tr, "setting_auto_mode", &asked).unwrap();
        assert!(
            tr.starts_with("\"Sormadan\" kipi") && tr.contains("\"Her şeyi sor\" kipinde"),
            "{tr}"
        );
        let not = json!({"kind": "mode", "value": "turbo", "current": "plan"});
        let tr = words_in(Lang::Tr, "setting_not_offered", &not).unwrap();
        assert_eq!(
            tr,
            "\"turbo\" ajanın sunduğu bir kip değil; sohbet \"Önce plan\" ile başlıyor."
        );
        let model = json!({"kind": "model", "value": "x", "current": "Opus 5.5"});
        let tr = words_in(Lang::Tr, "setting_not_offered", &model).unwrap();
        assert!(tr.ends_with("sohbet Opus 5.5 ile başlıyor."), "{tr}");
        let model = json!({"kind": "model", "value": "x", "current": "Default (recommended)"});
        let tr = words_in(Lang::Tr, "setting_not_offered", &model).unwrap();
        assert!(
            tr.ends_with("sohbet Varsayılan model ile başlıyor."),
            "{tr}"
        );
        for (value, name, tr, en) in [
            (
                "default",
                "Default (recommended)",
                "Varsayılan model",
                "Default (recommended)",
            ),
            ("", "Default", "Varsayılan model", "Default"),
            ("opus", "Opus", "Opus", "Opus"),
        ] {
            assert_eq!(
                (
                    model_name(Lang::Tr, value, name),
                    model_name(Lang::En, value, name)
                ),
                (tr.into(), en.into())
            );
        }
        for (agent, tr, en) in [
            ("acceptEdits", "Düzenlemeleri onayla", "Approve edits"),
            ("read-only", "Salt okuma", "Reading only"),
            (" auto ", "Otomatik", "Automatic"),
            ("Turbo", "Turbo", "Turbo"),
        ] {
            assert_eq!(
                (mode_name(Lang::Tr, agent), mode_name(Lang::En, agent)),
                (tr.into(), en.into())
            );
        }
        // An English line it has none of stays the hub's.
        assert_eq!(
            words_in(
                Lang::En,
                "setting_missing",
                &json!({"kind": "mode", "value": "v"})
            ),
            None
        );
    }

    /// A sign-in the agent refused (not one the folder told) says so; the agent's words stay
    /// apart, under "Ayrıntı".
    #[test]
    fn a_sign_in_the_agent_refused_says_so_and_keeps_its_words_apart() {
        let args = |error: Value| json!({"account": "a", "command": "c", "then": "/login", "error": error});
        let tr = words_in(
            Lang::Tr,
            "sign_in_needed",
            &args(json!("Authentication required")),
        )
        .unwrap();
        assert!(
            tr.starts_with("\"a\" hesabı Claude Code'a giriş yapmamış: ajan girişi kabul etmedi.")
                && !tr.contains("Authentication required"),
            "{tr}"
        );
        let en = words_in(
            Lang::En,
            "sign_in_needed",
            &args(json!("Authentication required")),
        )
        .unwrap();
        assert!(
            en.contains("the agent did not take its sign-in.") && !en.contains("Authentication"),
            "{en}"
        );
        // Known from the folder: as before.
        for none in [Value::Null, json!(""), json!("  ")] {
            let line = words_in(Lang::Tr, "sign_in_needed", &args(none)).unwrap();
            assert!(line.contains("henüz giriş yapmamış."), "{line}");
        }
        // The page: the agent's words under "Ayrıntı" (the language of the tests: Turkish).
        let page = for_page(&json!({"kind": "notice", "code": "sign_in_needed",
            "text": "x", "args": args(json!(" Authentication required "))}));
        assert_eq!(
            (&page["detail"], &page["detailLabel"]),
            (&json!("Authentication required"), &json!("Ayrıntı"))
        );
        let again = for_page(
            &json!({"kind": "notice", "code": "sign_in_again", "text": "x",
            "args": {"account": "a", "command": "c", "error": "token expired"}}),
        );
        assert_eq!(again["detail"], "token expired");
        let none = for_page(
            &json!({"kind": "notice", "code": "sign_in_needed", "text": "x",
            "args": {"account": "a", "command": "c"}}),
        );
        assert!(none.get("detail").is_none(), "{none}");
    }

    #[test]
    fn a_message_that_waits_is_said_to_go_by_itself_or_once_the_agent_starts() {
        let with = |queued: Value| {
            move |mut args: Value| {
                args["queued"] = queued.clone();
                args
            }
        };
        let setup = json!({"what": "node", "command": "brew install node", "url": ""});
        let sign_in = json!({"account": "a", "command": "c", "then": "/login"});
        let slow = json!({"seconds": 30.0, "during": "starting", "install": "npm i -g x"});
        let exited = json!({"kind": "exited", "code": 1, "error": "e", "install": "npm i -g x"});
        // Waits: by itself once the install or the sign-in is done; once the agent starts.
        let q = with(json!(true));
        for (lang, code, args, end) in [
            (
                Lang::Tr,
                "setup_needed",
                &setup,
                "Mesajın sırada; kurulum bitince kendiliğinden gönderilecek.",
            ),
            (
                Lang::En,
                "setup_needed",
                &setup,
                "Your message waits and goes by itself once it is installed.",
            ),
            (
                Lang::Tr,
                "sign_in_needed",
                &sign_in,
                "Mesajın sırada; giriş bitince kendiliğinden gönderilecek.",
            ),
            (
                Lang::En,
                "sign_in_needed",
                &sign_in,
                "Your message waits and goes by itself once you are signed in.",
            ),
            (
                Lang::Tr,
                "agent_too_slow",
                &slow,
                "Mesajın sırada; ajan başlayınca gönderilecek.",
            ),
            (
                Lang::En,
                "agent_too_slow",
                &slow,
                "Your message waits and goes once the agent starts.",
            ),
            (
                Lang::Tr,
                "agent_did_not_start",
                &exited,
                "Mesajın sırada; ajan başlayınca gönderilecek.",
            ),
        ] {
            let line = words_in(lang, code, &q(args.clone())).unwrap();
            assert!(
                line.ends_with(end) && !line.contains("gönder.") && !line.contains("send your"),
                "{code}: {line}"
            );
        }
        let (line, _) = did_not_start(Lang::En, &q(exited.clone())).unwrap();
        assert!(
            line.ends_with("Your message waits and goes once the agent starts."),
            "{line}"
        );
        // Nothing waits (false, or a hub that does not say): the message is sent again.
        for args in [with(json!(false))(setup.clone()), setup.clone()] {
            let line = words_in(Lang::Tr, "setup_needed", &args).unwrap();
            assert!(line.ends_with("Sonra mesajını yeniden gönder."), "{line}");
        }
        let line = words_in(Lang::En, "agent_too_slow", &with(json!(false))(slow)).unwrap();
        assert!(line.ends_with("Then send your message again."), "{line}");
    }

    #[test]
    fn a_fresh_account_folders_sign_in_does_not_say_to_type_login() {
        let args = |then: Value| json!({"account": "a", "command": "c", "then": then});
        let seen = words_in(Lang::Tr, "sign_in_needed", &args(json!("/login"))).unwrap();
        assert!(seen.contains("Claude açılınca /login yaz."), "{seen}");
        let fresh = words_in(Lang::Tr, "sign_in_needed", &args(json!(""))).unwrap();
        assert!(
            !fresh.contains("/login") && fresh.contains("Claude giriş ekranını açar."),
            "{fresh}"
        );
        let en = words_in(Lang::En, "sign_in_needed", &args(json!(""))).unwrap();
        assert!(
            !en.contains("/login") && en.contains("Claude opens on its sign-in."),
            "{en}"
        );
        // A hub that does not say: as before.
        let old = words_in(
            Lang::Tr,
            "sign_in_needed",
            &json!({"account": "a", "command": "c"}),
        )
        .unwrap();
        assert!(old.contains("/login"), "{old}");
        let again = words_in(
            Lang::Tr,
            "sign_in_again",
            &json!({"account": "a", "command": "c", "then": "", "error": "e"}),
        )
        .unwrap();
        assert!(!again.contains("/login"), "{again}");
    }

    #[test]
    fn an_adapter_of_another_version_is_said_with_the_command_below() {
        let args = |found: Value| json!({"found": found, "tried": "0.116.0", "install": "npm i x@0.116.0"});
        assert_eq!(
            words_in(Lang::Tr, "adapter_version", &args(json!("0.100.0"))).as_deref(),
            Some(
                "Claude Code'un kurulu ACP bağdaştırıcısı 0.100.0 sürümünde; Faustian 0.116.0 \
                 ile denendi. Bir şey çalışmazsa bu sürümü aşağıdaki komutla kur."
            )
        );
        let none = words_in(Lang::Tr, "adapter_version", &args(Value::Null)).unwrap();
        assert!(
            none.starts_with("Claude Code'un kurulu ACP bağdaştırıcısı sürümünü söylemiyor;"),
            "{none}"
        );
        let en = words_in(Lang::En, "adapter_version", &args(json!("0.100.0"))).unwrap();
        assert!(
            en.starts_with("Claude Code's ACP adapter 0.100.0 is installed;")
                && en.ends_with("with the command below."),
            "{en}"
        );
        // Not the command in the line: it is drawn under it, to copy as it is.
        for line in [&none, &en] {
            assert!(!line.contains("npm i"), "{line}");
        }
    }

    /// A chat not saved is said in the user's language; the system's words are its detail,
    /// not in the line.
    #[test]
    fn a_chat_not_saved_says_so_with_the_systems_words_as_its_detail() {
        let it = json!({"kind": "notice", "id": "n1", "code": "not_saved",
            "text": "This chat could not be saved (Permission denied (os error 13)). It is kept while the hub runs and saved once its data folder can be written again.",
            "args": {"error": "Permission denied (os error 13)"}});
        assert_eq!(
            words_in(Lang::Tr, "not_saved", &it["args"]).as_deref(),
            Some(
                "Bu sohbet kaydedilemedi. Hub çalıştıkça bellekte duruyor; veri klasörü \
                 yazılabilir olunca kaydedilecek."
            )
        );
        let en = words_in(Lang::En, "not_saved", &it["args"]).unwrap();
        assert!(!en.contains("os error"), "{en}");
        let page = for_page(&it);
        assert_eq!(page["detail"], "Permission denied (os error 13)", "{page}");
        assert!(page.get("command").is_none(), "{page}");
    }

    /// A title the adapter is known to say is said in Turkish with its description as the
    /// detail; another title, and English, keep the hub's line.
    #[test]
    fn an_agent_notice_says_a_known_title_in_turkish_and_its_words_below() {
        crate::outcome::set_language(Lang::Tr);
        let it = |title: &str, description: &str| {
            json!({"kind": "notice", "id": "n1", "code": "agent_notice",
                "text": if description.is_empty() { title.to_string() } else { format!("{title}: {description}") },
                "args": {"severity": "warning", "title": title, "description": description}})
        };
        let page = for_page(&it(
            "Model fallback",
            "Opus is overloaded; this turn used Sonnet.",
        ));
        assert_eq!(page["text"], "Yedek modele geçildi");
        assert_eq!(page["detail"], "Opus is overloaded; this turn used Sonnet.");
        assert_eq!(page["detailLabel"], "Ayrıntı");
        let bare = for_page(&it("Task stopped by user", ""));
        assert_eq!(bare["text"], "Görevi kullanıcı durdurdu");
        assert!(bare.get("detail").is_none(), "{bare}");
        let mcp = for_page(&it("MCP server \"x\" failed to start", "spawn ENOENT"));
        assert_eq!(
            mcp["text"],
            "MCP server \"x\" failed to start: spawn ENOENT"
        );
        assert!(mcp.get("detail").is_none(), "{mcp}");
        for title in [
            "Model fallback",
            "Auto mode unavailable",
            "Fast mode turned off",
            "Remote Control connected",
            "Could not start Remote Control",
            "Task stopped by user",
            "Some subagent history is not available",
        ] {
            let args = json!({"severity": "info", "title": title, "description": ""});
            assert!(
                words_in(Lang::Tr, "agent_notice", &args).is_some(),
                "{title}"
            );
            assert_eq!(words_in(Lang::En, "agent_notice", &args), None, "{title}");
        }
    }

    #[test]
    fn an_adapter_from_v2s_install_is_said_with_the_command_below() {
        let it = json!({"kind": "notice", "id": "n1", "text": "the hub's line", "code": "adapter_from_v2",
            "args": {"path": "/v2/adapters", "command": " npm i x "}});
        let tr = words_in(Lang::Tr, "adapter_from_v2", &it["args"]).unwrap();
        assert_eq!(
            tr,
            "Bağdaştırıcı v2'nin kurulumundan kullanılıyor (yalnız okunuyor). v3'e kendi \
             bağdaştırıcısını kurmak için aşağıdaki komutu çalıştır."
        );
        let en = words_in(Lang::En, "adapter_from_v2", &it["args"]).unwrap();
        assert!(en.ends_with("run the command below."), "{en}");
        // Not the command in the line: it is drawn under it, to copy as it is; nor the folder,
        // which is in the owner's home.
        for line in [&tr, &en] {
            assert!(
                !line.contains("npm i") && !line.contains("/v2/adapters"),
                "{line}"
            );
        }
        assert_eq!(for_page(&it)["command"], "npm i x");
        // Without the command, the hub's line stays.
        for args in [
            json!({"path": "/v2/adapters"}),
            json!({"command": " ", "path": "/v2/adapters"}),
        ] {
            assert_eq!(words_in(Lang::Tr, "adapter_from_v2", &args), None);
        }
    }

    /// A notice that asks for a command in a terminal has it on its own, to copy: the install
    /// step, the sign-in, the adapter to reinstall; another has none, nor an empty one.
    #[test]
    fn a_notice_that_asks_for_a_command_has_it_to_copy() {
        let item = |code: &str, args: Value| json!({"kind": "notice", "id": "n1", "text": "the hub's line", "code": code, "args": args});
        let sign_in = json!({"account": "a", "command": " CLAUDE_CONFIG_DIR='/x' claude "});
        for (it, want) in [
            (
                item(
                    "setup_needed",
                    json!({"what": "node", "command": "brew install node", "url": ""}),
                ),
                json!("brew install node"),
            ),
            (
                item("sign_in_needed", sign_in.clone()),
                json!("CLAUDE_CONFIG_DIR='/x' claude"),
            ),
            (
                item(
                    "sign_in_again",
                    json!({"account": "a", "command": "c", "error": "e"}),
                ),
                json!("c"),
            ),
            (
                item(
                    "agent_did_not_start",
                    json!({"error": "e", "install": "npm i -g x", "kind": "other"}),
                ),
                json!("npm i -g x"),
            ),
            (
                item(
                    "adapter_version",
                    json!({"found": "0.100.0", "tried": "0.116.0", "install": "npm i x@0.116.0"}),
                ),
                json!("npm i x@0.116.0"),
            ),
            // Node.js on Linux: no command, the page that says how is in the line.
            (
                item(
                    "setup_needed",
                    json!({"what": "node", "command": "", "url": "https://nodejs.org"}),
                ),
                Value::Null,
            ),
            (
                item("turn_failed", json!({"command": "c", "error": "e"})),
                Value::Null,
            ),
        ] {
            let page = for_page(&it);
            assert_eq!(
                page.get("command").cloned().unwrap_or(Value::Null),
                want,
                "{it}"
            );
        }
    }

    #[test]
    fn the_hubs_text_stays_when_there_is_no_line_for_it() {
        let item = |code: Value, args: Value| json!({"kind": "notice", "id": "n1", "text": "the hub's line", "code": code, "args": args});
        // No code, a code that is not known, an arg that is missing, and English.
        for it in [
            json!({"kind": "notice", "id": "n1", "text": "the hub's line"}),
            item(json!("a_new_code"), json!({})),
            item(json!("turn_failed"), json!({})),
            item(
                json!("agent_too_slow"),
                json!({"seconds": 5, "during": "napping", "install": "i"}),
            ),
        ] {
            assert_eq!(for_page(&it)["text"], "the hub's line", "{it}");
        }
        assert_eq!(
            words_in(Lang::En, "turn_failed", &json!({"error": "boom"})),
            None
        );
        let known = for_page(&item(json!("turn_failed"), json!({"error": "boom"})));
        assert_eq!(known["text"], "Tur başarısız oldu: boom");
        assert_eq!(
            (&known["id"], &known["code"]),
            (&json!("n1"), &json!("turn_failed"))
        );
    }
}
