//! `s8-rel`: the spike's stand-in for `xtask feed` and for the updater's verify-and-swap step.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
    time::{SystemTime, UNIX_EPOCH},
};

use s8_rel::{Feed, FeedSig, TargetEntry};

const VERSION: &str = match option_env!("S8_VERSION") {
    Some(v) => v,
    None => "0.0.0-dev",
};

const USAGE: &str = "usage:
  s8-rel --version
  s8-rel keygen <prefix>                      writes <prefix>.key (secret) and <prefix>.pub
  s8-rel sign-keys --root-key <file> <keys.json>          writes <keys.json>.sig
  s8-rel feed-add --feed <feed.json> --target <t> --version <v> --file <path> [--tag <tag>]
  s8-rel sign-feed --key-id <id> --key <file|env:NAME> <feed.json>   writes <feed.json>.sig
  s8-rel verify --root-pub <b64|file> --keys <keys.json> --feed <feed.json>
  s8-rel apply  --root-pub <b64|file> --keys <keys.json> --feed <feed.json> --target <t> --dir <downloads> [--exe <path>]
               verifies the chain and the file's sha256, then swaps --exe (default: this program)";

struct Opts {
    flags: BTreeMap<String, String>,
    rest: Vec<String>,
}

impl Opts {
    fn parse(args: &[String]) -> Result<Self, String> {
        let mut flags = BTreeMap::new();
        let mut rest = Vec::new();
        let mut it = args.iter();
        while let Some(a) = it.next() {
            if let Some(name) = a.strip_prefix("--") {
                let value = it.next().ok_or(format!("--{name} needs a value"))?;
                flags.insert(name.to_string(), value.clone());
            } else {
                rest.push(a.clone());
            }
        }
        Ok(Self { flags, rest })
    }
    fn get(&self, name: &str) -> Result<&str, String> {
        self.flags
            .get(name)
            .map(String::as_str)
            .ok_or(format!("missing --{name}"))
    }
    fn one(&self) -> Result<&str, String> {
        match self.rest.as_slice() {
            [x] => Ok(x),
            _ => Err("expected exactly one file argument".into()),
        }
    }
}

fn sig_path(path: &str) -> PathBuf {
    PathBuf::from(format!("{path}.sig"))
}

/// A value given inline, as `env:NAME`, or as a file path.
fn secret(spec: &str) -> Result<String, String> {
    if let Some(name) = spec.strip_prefix("env:") {
        return std::env::var(name).map_err(|_| format!("environment variable {name} is not set"));
    }
    if Path::new(spec).is_file() {
        return fs::read_to_string(spec).map_err(|e| format!("{spec}: {e}"));
    }
    Ok(spec.to_string())
}

fn read(path: &str) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("{path}: {e}"))
}

fn verified(o: &Opts) -> Result<Feed, String> {
    let keys = o.get("keys")?;
    let feed = o.get("feed")?;
    s8_rel::verify_chain(
        &secret(o.get("root-pub")?)?,
        &read(keys)?,
        &String::from_utf8_lossy(&read(&format!("{keys}.sig"))?),
        &read(feed)?,
        &read(&format!("{feed}.sig"))?,
        &s8_rel::today(),
    )
    .map_err(|e| e.to_string())
}

fn run(args: &[String]) -> Result<(), String> {
    let (cmd, tail) = args.split_first().ok_or(USAGE.to_string())?;
    let o = Opts::parse(tail)?;
    match cmd.as_str() {
        "--version" => println!("s8-rel {VERSION}"),
        "keygen" => {
            let prefix = o.one()?;
            let (secret, public) = s8_rel::keygen().map_err(|e| e.to_string())?;
            fs::write(format!("{prefix}.key"), secret).map_err(|e| e.to_string())?;
            fs::write(format!("{prefix}.pub"), &public).map_err(|e| e.to_string())?;
            println!("{public}");
        }
        "sign-keys" => {
            let path = o.one()?;
            let sig = s8_rel::sign(&secret(o.get("root-key")?)?, &read(path)?).map_err(|e| e.to_string())?;
            fs::write(sig_path(path), sig).map_err(|e| e.to_string())?;
        }
        "feed-add" => {
            let path = o.get("feed")?;
            let mut feed: Feed = match fs::read(path) {
                Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string())?,
                Err(_) => Feed {
                    v: 1,
                    channel: "test".into(),
                    targets: BTreeMap::new(),
                },
            };
            let file = Path::new(o.get("file")?);
            let (sha256, size) = s8_rel::sha256_hex(file).map_err(|e| e.to_string())?;
            let published = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            feed.targets.insert(
                o.get("target")?.to_string(),
                TargetEntry {
                    version: o.get("version")?.to_string(),
                    file: file
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    sha256,
                    size,
                    tag: o.flags.get("tag").cloned().unwrap_or_default(),
                    published,
                },
            );
            let mut out = serde_json::to_vec_pretty(&feed).map_err(|e| e.to_string())?;
            out.push(b'\n');
            fs::write(path, out).map_err(|e| e.to_string())?;
        }
        "sign-feed" => {
            let path = o.one()?;
            let sig = s8_rel::sign(&secret(o.get("key")?)?, &read(path)?).map_err(|e| e.to_string())?;
            let body = serde_json::to_vec(&FeedSig {
                key: o.get("key-id")?.to_string(),
                sig,
            })
            .map_err(|e| e.to_string())?;
            fs::write(sig_path(path), body).map_err(|e| e.to_string())?;
        }
        "verify" => {
            let feed = verified(&o)?;
            for (target, e) in &feed.targets {
                println!("ok {target} {} {} {}", e.version, e.file, e.sha256);
            }
        }
        "apply" => {
            let feed = verified(&o)?;
            let target = o.get("target")?;
            let entry = feed
                .targets
                .get(target)
                .ok_or(format!("the feed has no entry for target {target}"))?;
            let file = Path::new(o.get("dir")?).join(&entry.file);
            s8_rel::check_artifact(entry, &file).map_err(|e| e.to_string())?;
            let exe = match o.flags.get("exe") {
                Some(p) => PathBuf::from(p),
                None => std::env::current_exe().map_err(|e| e.to_string())?,
            };
            s8_rel::swap(&exe, &file).map_err(|e| e.to_string())?;
            println!("updated {} to {}", exe.display(), entry.version);
        }
        _ => return Err(USAGE.to_string()),
    }
    Ok(())
}

fn main() -> ExitCode {
    // A swap done by a still-running older image leaves `<exe>.old` behind (Windows).
    if let Ok(exe) = std::env::current_exe() {
        s8_rel::clean_old(&exe);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("s8-rel: {e}");
            ExitCode::FAILURE
        }
    }
}
