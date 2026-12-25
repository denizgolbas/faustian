//! A small test binary: what `faustian update apply --json` will do, until the CLI exists.
//!
//! ```text
//! faustian-update-test apply --base URL --root ID:BASE64 --run DIR --installed VERSION
//!     [--target T] [--build-channel C] [--channel auto|stable|preview|nightly]
//!     [--version X] [--allow-downgrade] [--allow-major] [--yes]
//!     [--kind detect|mac-app|win-zip|linux-tar|server-bundle|ms-store|snap|apt|homebrew|winget]
//!     [--network unmetered|metered] [--metered ask|wait] [--allow-metered]
//!     [--chunk BYTES] [--tick-ms MS] [--stall-ms MS] [--allow-loopback-http]
//! ```
//!
//! It prints JSONL on stdout (`update.check`, `update.progress`, `update.ask`, `update.staged`,
//! `update.error`) and exits with the CLI's exit code. It stops at "staged" (the verified
//! download): the swap is REL-1.7. Without `--yes` a consent the offer needs is refused with
//! `needs-confirmation` (exit 5), as the CLI will.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use faustian_update::UpdateError;
use faustian_update::client::{CheckLimits, Client};
use faustian_update::download::{self, Cost, Metered, NetworkCost, Options};
use faustian_update::feed::{Channel, Target, UrlPolicy};
use faustian_update::install::{self, InstallKind, Manager, Probe};
use faustian_update::policy::{ChannelSetting, Decision};
use faustian_update::progress;
use faustian_update::sign::PublicKey;
use faustian_update::state::RunDir;
use semver::Version;
use serde_json::json;

struct Fixed(Cost);
impl NetworkCost for Fixed {
    fn cost(&self) -> Cost {
        self.0
    }
}

fn out(v: serde_json::Value) {
    println!("{v}");
}

fn usage(m: &str) -> ExitCode {
    eprintln!("faustian-update-test: {m}");
    ExitCode::from(2)
}

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some("apply") {
        return usage(
            "usage: faustian-update-test apply --base URL --root ID:B64 --run DIR --installed V …",
        );
    }
    let mut a = std::collections::BTreeMap::<String, String>::new();
    let mut flags = std::collections::BTreeSet::<String>::new();
    let mut it = args[1..].iter();
    while let Some(k) = it.next() {
        let Some(k) = k.strip_prefix("--") else {
            return usage(&format!("unexpected {k}"));
        };
        match k {
            "allow-downgrade" | "allow-major" | "yes" | "allow-metered" | "allow-loopback-http" => {
                flags.insert(k.into());
            }
            _ => match it.next() {
                Some(v) => {
                    a.insert(k.into(), v.clone());
                }
                None => return usage(&format!("--{k} needs a value")),
            },
        }
    }
    let need = |k: &str| a.get(k).cloned().ok_or(format!("--{k} is required"));
    let r = (|| -> Result<(Client, Option<Version>, Options), String> {
        let (id, b64) = need("root")?
            .split_once(':')
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .ok_or("--root is ID:BASE64")?;
        let root = PublicKey::from_b64(&id, &b64).map_err(|e| e.to_string())?;
        let installed = Version::parse(&need("installed")?).map_err(|e| e.to_string())?;
        let target = match a.get("target") {
            Some(t) => Target::parse(t).ok_or("bad --target")?,
            None => Target::current().ok_or("unknown target; pass --target")?,
        };
        let build_channel =
            Channel::parse(a.get("build-channel").map_or("preview", String::as_str))
                .ok_or("bad --build-channel")?;
        let kind = match a.get("kind").map_or("detect", String::as_str) {
            "detect" => install::detect(&Probe::current().map_err(|e| e.to_string())?),
            "mac-app" => InstallKind::MacApp {
                bundle: "/Applications/Faustian.app".into(),
            },
            "win-zip" => InstallKind::WinZip {
                dir: PathBuf::from("C:/Faustian"),
            },
            "linux-tar" => InstallKind::LinuxTar {
                root: PathBuf::from("/opt/faustian"),
            },
            "server-bundle" => InstallKind::ServerBundle {
                root: PathBuf::from("/opt/faustian-server"),
            },
            "ms-store" => InstallKind::Managed(Manager::MsStore),
            "snap" => InstallKind::Managed(Manager::Snap),
            "apt" => InstallKind::Managed(Manager::Apt),
            "homebrew" => InstallKind::Managed(Manager::Homebrew),
            "winget" => InstallKind::Managed(Manager::Winget),
            k => return Err(format!("bad --kind {k}")),
        };
        let urls = UrlPolicy {
            allow_loopback_http: flags.contains("allow-loopback-http"),
        };
        let run = RunDir::new(need("run")?);
        if let Some(c) = a.get("channel") {
            let mut st = run.load().map_err(|e| e.to_string())?;
            st.channel = ChannelSetting::parse(c).ok_or("bad --channel")?;
            run.save(&st).map_err(|e| e.to_string())?;
        }
        let pinned = a
            .get("version")
            .map(|v| Version::parse(v))
            .transpose()
            .map_err(|e| e.to_string())?;
        let ms = |k: &str, d: u64| {
            a.get(k)
                .and_then(|v| v.parse().ok())
                .map_or(Duration::from_millis(d), Duration::from_millis)
        };
        let mut opts = Options {
            urls,
            tick: ms("tick-ms", 250),
            stall: ms("stall-ms", 30_000),
            network: Arc::new(Fixed(
                match a.get("network").map_or("unmetered", String::as_str) {
                    "metered" => Cost::Metered,
                    _ => Cost::Unmetered,
                },
            )),
            metered: if a.get("metered").map(String::as_str) == Some("wait") {
                Metered::Wait
            } else {
                Metered::Ask
            },
            ..Options::default()
        };
        if let Some(c) = a.get("chunk") {
            opts.chunk = c.parse().map_err(|_| "bad --chunk")?;
        }
        if opts.stall < Duration::from_secs(1) {
            opts.backoff_base = Duration::from_millis(20);
            opts.backoff_max = Duration::from_millis(200);
        }
        Ok((
            Client {
                roots: vec![root],
                min_keys_serial: faustian_update::keys::MIN_KEYS_SERIAL,
                base: need("base")?,
                run,
                urls,
                kind,
                installed,
                target,
                build_channel,
                limits: CheckLimits::default(),
            },
            pinned,
            opts,
        ))
    })();
    let (client, pinned, opts) = match r {
        Ok(x) => x,
        Err(m) => return usage(&m),
    };
    match apply(&client, pinned, opts, &flags).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            out(progress::error_line(&e));
            ExitCode::from(e.exit())
        }
    }
}

async fn apply(
    client: &Client,
    pinned: Option<Version>,
    opts: Options,
    flags: &std::collections::BTreeSet<String>,
) -> Result<(), UpdateError> {
    let checked = client.check(pinned, &opts).await?;
    let offer = match &checked.decision {
        Decision::Offer(o) => (**o).clone(),
        Decision::UpToDate {
            held_back,
            major_available,
        } => {
            out(
                json!({"v": 1, "type": "update.check", "ok": true, "channel": checked.channel,
                "installed": client.installed.to_string(), "offer": null, "state": "up-to-date",
                "heldBack": held_back.as_ref().map(|v| v.to_string()),
                "majorAvailable": major_available.as_ref().map(|v| v.to_string())}),
            );
            return Ok(());
        }
        Decision::Waiting { until, newest } => {
            out(
                json!({"v": 1, "type": "update.check", "ok": true, "channel": checked.channel,
                "installed": client.installed.to_string(), "offer": null, "state": "waiting",
                "until": until.to_string(), "newest": newest.as_ref().map(|v| v.to_string())}),
            );
            return Ok(());
        }
    };
    let fetch = offer.fetch(&client.installed);
    out(
        json!({"v": 1, "type": "update.check", "ok": true, "channel": checked.channel,
        "installed": client.installed.to_string(), "offer": offer.version().to_string(), "state": "offer",
        "why": offer.why, "consent": offer.consent, "critical": offer.release.critical,
        "intermediate": offer.intermediate,
        "source": match fetch { faustian_update::policy::Fetch::Delta { .. } => "delta", _ => "full" }}),
    );
    let yes = flags.contains("yes");
    offer.check_consent(
        yes && flags.contains("allow-major"),
        flags.contains("allow-downgrade"),
    )?;
    let job = client.job(&offer, &fetch)?;
    let sha = job.sha256.clone();
    let mut h = download::start(job, opts);
    if flags.contains("allow-metered") {
        h.allow_metered();
    }
    // Stream the events while the download runs.
    let mut events = std::mem::replace(&mut h.events, tokio::sync::mpsc::unbounded_channel().1);
    let printer = tokio::spawn(async move {
        while let Some(e) = events.recv().await {
            if let Some(l) = progress::event_line(&e) {
                out(l);
            }
        }
    });
    let (r, _) = h.finish().await;
    let _ = printer.await;
    let path = r?;
    out(progress::staged_line(
        &offer.version().to_string(),
        &path.to_string_lossy(),
        &sha,
    ));
    Ok(())
}
