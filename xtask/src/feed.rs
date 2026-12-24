//! `cargo xtask feed …`: edit and re-sign the update feed and `keys.json` (REL-1.4;
//! plan/08-platforms-release-deep.md §3.5, §3.8).
//!
//! ```text
//! cargo xtask feed new     --feed F --channel stable|preview|nightly --key K
//! cargo xtask feed add     --feed F --key K --version V --target T --kind KIND --url U --size N --sha256 H
//!                          [--notes URL] [--rollout X] [--critical] [--major-gate] [--min-from V]
//!                          [--files-url U --files-size N --files-sha256 H] [--mac-team ID]
//!                          [--delta FROM,URL,SIZE,SHA256]…
//! cargo xtask feed pull    --feed F --key K --version V
//! cargo xtask feed rollout --feed F --key K --version V --to X
//! cargo xtask feed keys    --out keys.json --root K --serial N [--add ID=PUBKEY_B64@YYYY-MM-DD]… [--revoke ID]…
//! cargo xtask feed keygen  --test --id ID --out K        (tests and test feeds)
//! cargo xtask feed keygen  --ceremony --id ID --out K    (the owner's key ceremony only, offline)
//! cargo xtask feed verify  --feed F --keys keys.json --root ID:PUBKEY_B64
//! ```
//!
//! Every edit re-signs the whole feed and moves `generated` forward (never backwards, so a
//! client's replay floor always accepts the new file). `K` is a secret key file
//! (`faustian-update-secret-key`). **Tests and CI only ever make test keys** (`--test`, ids that
//! contain `test`). The real root and release keys come from the key ceremony
//! (`crates/faustian-update/ANAHTAR-TORENI.md`, `--ceremony`, ids without `test`), which the
//! owner runs offline; they never enter the repository.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use faustian_update::feed::{
    Artifact, ArtifactKind, Channel, Delta, Expect, Feed, MAX_RELEASES, Pinned, Release, Target,
    UrlPolicy, verify_feed,
};
use faustian_update::keys::verify_keys;
use faustian_update::sign::{PublicKey, SecretKey, SecretKeyFile};
use faustian_update::time;
use semver::Version;
use serde_json::json;

type R<T> = Result<T, String>;

/// Parsed `--name value` pairs (repeatable) and bare `--flag`s.
#[derive(Default, Debug)]
pub struct Args {
    vals: BTreeMap<String, Vec<String>>,
    flags: Vec<String>,
}

const FLAGS: &[&str] = &[
    "critical",
    "major-gate",
    "test",
    "ceremony",
    "allow-loopback-http",
];

impl Args {
    pub fn parse(list: &[&str]) -> R<Self> {
        let mut a = Args::default();
        let mut it = list.iter();
        while let Some(k) = it.next() {
            let k = k.strip_prefix("--").ok_or(format!("unexpected {k:?}"))?;
            if FLAGS.contains(&k) {
                a.flags.push(k.into());
            } else {
                let v = it.next().ok_or(format!("--{k} needs a value"))?;
                a.vals.entry(k.into()).or_default().push((*v).to_string());
            }
        }
        Ok(a)
    }
    fn get(&self, k: &str) -> Option<&str> {
        self.vals.get(k).and_then(|v| v.last()).map(String::as_str)
    }
    fn need(&self, k: &str) -> R<&str> {
        self.get(k).ok_or(format!("--{k} is required"))
    }
    fn all(&self, k: &str) -> &[String] {
        self.vals.get(k).map(Vec::as_slice).unwrap_or(&[])
    }
    fn flag(&self, k: &str) -> bool {
        self.flags.iter().any(|f| f == k)
    }
}

pub fn main(list: &[&str]) -> ExitCode {
    let (cmd, rest) = match list.split_first() {
        Some((c, r)) => (*c, r),
        None => return usage(),
    };
    let r = Args::parse(rest).and_then(|a| run(cmd, &a, time::now()));
    match r {
        Ok(msg) => {
            println!("{msg}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("feed {cmd}: {e}");
            ExitCode::from(1)
        }
    }
}

fn usage() -> ExitCode {
    eprintln!(
        "usage: cargo xtask feed new|add|pull|rollout|keys|keygen|verify … (see xtask/src/feed.rs)"
    );
    ExitCode::from(2)
}

/// Run one command. `now` is the clock (tests pass a fixed one).
pub fn run(cmd: &str, a: &Args, now: time::Unix) -> R<String> {
    match cmd {
        "new" => {
            let channel = Channel::parse(a.need("channel")?).ok_or("bad --channel")?;
            let path = Path::new(a.need("feed")?);
            if path.exists() {
                return Err(format!("{} exists", path.display()));
            }
            let mut f = Feed {
                v: 1,
                channel,
                generated: time::format_rfc3339(now),
                releases: vec![],
                sig: None,
            };
            save(path, &mut f, &key(a)?)?;
            Ok(format!("new {channel} feed {}", path.display()))
        }
        "add" => edit(a, now, |f| add(f, a)),
        "pull" => edit(a, now, |f| {
            let v = version(a.need("version")?)?;
            let r = release_mut(f, &v)?;
            if r.pulled {
                return Err(format!("{v} is already pulled"));
            }
            r.pulled = true;
            Ok(format!("pulled {v}"))
        }),
        "rollout" => edit(a, now, |f| {
            let v = version(a.need("version")?)?;
            let to: f64 = a.need("to")?.parse().map_err(|_| "bad --to")?;
            if !(0.0..=1.0).contains(&to) {
                return Err("--to must be within 0–1".into());
            }
            let r = release_mut(f, &v)?;
            let from = r.rollout;
            r.rollout = to;
            Ok(format!("rollout of {v}: {from} -> {to}"))
        }),
        "keys" => keys(a, now),
        "keygen" => {
            let k = match (a.flag("test"), a.flag("ceremony")) {
                (true, false) => SecretKey::generate_test(a.need("id")?),
                // Only the owner runs this, offline (crates/faustian-update/ANAHTAR-TORENI.md).
                (false, true) => SecretKey::generate_for_ceremony(a.need("id")?),
                _ => {
                    return Err("say --test (test keys) or --ceremony (the owner's key ceremony only, offline; crates/faustian-update/ANAHTAR-TORENI.md)".into());
                }
            }
            .map_err(|e| e.to_string())?;
            let out = Path::new(a.need("out")?);
            write_new(out, &serde_json::to_vec_pretty(&k.to_file()).unwrap())?;
            Ok(format!(
                "test key {} -> {} (public {})",
                k.id,
                out.display(),
                k.public().to_b64()
            ))
        }
        "verify" => {
            let (id, b64) = a
                .need("root")?
                .split_once(':')
                .ok_or("--root is ID:BASE64")?;
            let root = PublicKey::from_b64(id, b64).map_err(|e| e.to_string())?;
            let kb = read(a.need("keys")?)?;
            let t = verify_keys(&kb, &[root], 0).map_err(|e| e.to_string())?;
            let fb = read(a.need("feed")?)?;
            let channel: Feed = serde_json::from_slice(&fb).map_err(|e| e.to_string())?;
            let f = verify_feed(
                &fb,
                Expect {
                    channel: channel.channel,
                    min_generated: None,
                    now,
                    urls: UrlPolicy {
                        allow_loopback_http: a.flag("allow-loopback-http"),
                    },
                    keys: &t,
                },
            )
            .map_err(|e| e.to_string())?;
            Ok(format!(
                "ok: {} feed, {} releases, signed by {}",
                f.channel,
                f.releases.len(),
                f.sig.map(|s| s.key_id).unwrap_or_default()
            ))
        }
        _ => Err(format!("unknown command {cmd}")),
    }
}

fn read(p: &str) -> R<Vec<u8>> {
    std::fs::read(p).map_err(|e| format!("{p}: {e}"))
}

/// Write a secret key file: never over an existing file, readable by the owner only.
fn write_new(p: &Path, b: &[u8]) -> R<()> {
    use std::io::Write as _;
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    let mut f = o
        .open(p)
        .map_err(|e| format!("{}: {e} (a key is never overwritten)", p.display()))?;
    f.write_all(b).map_err(|e| format!("{}: {e}", p.display()))
}

fn key(a: &Args) -> R<SecretKey> {
    let p = a.need("key")?;
    let f: SecretKeyFile = serde_json::from_slice(&read(p)?).map_err(|e| format!("{p}: {e}"))?;
    SecretKey::from_file(&f).map_err(|e| e.to_string())
}

fn version(s: &str) -> R<Version> {
    Version::parse(s).map_err(|e| format!("bad version {s:?}: {e}"))
}

fn release_mut<'a>(f: &'a mut Feed, v: &Version) -> R<&'a mut Release> {
    f.releases
        .iter_mut()
        .find(|r| &r.version == v)
        .ok_or(format!("{v} is not in the feed"))
}

/// Load, change, re-sign, save.
fn edit(a: &Args, now: time::Unix, change: impl FnOnce(&mut Feed) -> R<String>) -> R<String> {
    let path = Path::new(a.need("feed")?);
    let mut f: Feed = serde_json::from_slice(&read(a.need("feed")?)?).map_err(|e| e.to_string())?;
    let k = key(a)?;
    // `generated` only moves forward, by at least one second per edit, so a client's replay
    // floor always accepts the new file.
    let t = match time::parse_rfc3339(&f.generated) {
        Some(b) if now <= b => b + 1,
        _ => now,
    };
    f.generated = time::format_rfc3339(t);
    let msg = change(&mut f)?;
    save(path, &mut f, &k)?;
    Ok(format!(
        "{msg}; re-signed by {}",
        f.sig.as_ref().unwrap().key_id
    ))
}

fn save(path: &Path, f: &mut Feed, k: &SecretKey) -> R<()> {
    f.validate(UrlPolicy {
        allow_loopback_http: true,
    })
    .map_err(|e| e.to_string())?;
    f.sign(k).map_err(|e| e.to_string())?;
    let mut text = serde_json::to_string_pretty(f).map_err(|e| e.to_string())?;
    text.push('\n');
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

fn kind(s: &str) -> R<ArtifactKind> {
    serde_json::from_value(json!(s)).map_err(|_| format!("bad --kind {s:?}"))
}

fn num(a: &Args, k: &str) -> R<u64> {
    a.need(k)?.parse().map_err(|_| format!("bad --{k}"))
}

fn add(f: &mut Feed, a: &Args) -> R<String> {
    let v = version(a.need("version")?)?;
    let target = Target::parse(a.need("target")?).ok_or("bad --target")?;
    let files = match a.get("files-url") {
        Some(u) => Some(Pinned {
            url: u.into(),
            size: num(a, "files-size")?,
            sha256: a.need("files-sha256")?.into(),
        }),
        None => None,
    };
    let mut deltas = Vec::new();
    for d in a.all("delta") {
        let p: Vec<&str> = d.split(',').collect();
        let [from, url, size, sha] = p.as_slice() else {
            return Err(format!("--delta is FROM,URL,SIZE,SHA256: {d:?}"));
        };
        deltas.push(Delta {
            from: version(from)?,
            url: (*url).into(),
            size: size.parse().map_err(|_| "bad delta size")?,
            sha256: (*sha).into(),
        });
    }
    let art = Artifact {
        kind: kind(a.need("kind")?)?,
        url: a.need("url")?.into(),
        mirrors: a.all("mirror").to_vec(),
        size: num(a, "size")?,
        sha256: a.need("sha256")?.into(),
        files,
        deltas,
        mac_team: a.get("mac-team").map(String::from),
    };
    let idx = f.releases.iter().position(|r| r.version == v);
    let msg = match idx {
        Some(i) => {
            let r = &mut f.releases[i];
            if r.targets.contains_key(&target) {
                return Err(format!(
                    "{v} already has {target}; pull it and publish a new version"
                ));
            }
            r.targets.insert(target, art);
            format!("added {target} to {v}")
        }
        None => {
            let rollout: f64 = a
                .get("rollout")
                .unwrap_or("1")
                .parse()
                .map_err(|_| "bad --rollout")?;
            let r = Release {
                version: v.clone(),
                published: f.generated.clone(),
                notes_url: a.get("notes").map(String::from).unwrap_or_else(|| {
                    format!("https://github.com/denizgolbas/faustian/releases/tag/v{v}")
                }),
                rollout,
                pulled: false,
                critical: a.flag("critical"),
                min_from: a.get("min-from").map(version).transpose()?,
                major_gate: a.flag("major-gate"),
                targets: [(target, art)].into_iter().collect(),
            };
            if f.releases.first().is_some_and(|n| n.version > v) {
                return Err(format!(
                    "{v} is older than the newest release; feeds only grow"
                ));
            }
            f.releases.insert(0, r);
            f.releases.truncate(MAX_RELEASES);
            format!("added {v} ({target})")
        }
    };
    Ok(msg)
}

fn keys(a: &Args, now: time::Unix) -> R<String> {
    let root = {
        let p = a.need("root")?;
        let f: SecretKeyFile =
            serde_json::from_slice(&read(p)?).map_err(|e| format!("{p}: {e}"))?;
        SecretKey::from_file(&f).map_err(|e| e.to_string())?
    };
    let serial = num(a, "serial")?;
    let mut entries = Vec::new();
    for s in a.all("add") {
        let (id, rest) = s
            .split_once('=')
            .ok_or(format!("--add is ID=PUB@DATE: {s:?}"))?;
        let (b64, na) = rest
            .split_once('@')
            .ok_or(format!("--add is ID=PUB@DATE: {s:?}"))?;
        PublicKey::from_b64(id, b64).map_err(|e| e.to_string())?;
        time::parse_date(na).ok_or(format!("bad date {na:?}"))?;
        entries.push(json!({"id": id, "ed25519": b64, "notAfter": na}));
    }
    let mut doc = json!({
        "v": 1,
        "serial": serial,
        "generated": time::format_rfc3339(now),
        "keys": entries,
        "revoked": a.all("revoke"),
    });
    root.sign_doc(&mut doc).map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec_pretty(&doc).unwrap();
    // Check what was written, as a client would.
    verify_keys(&bytes, &[root.public()], serial).map_err(|e| e.to_string())?;
    let out = a.need("out")?;
    std::fs::write(out, [bytes, b"\n".to_vec()].concat()).map_err(|e| e.to_string())?;
    Ok(format!("keys.json serial {serial} signed by {}", root.id))
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: &str = "2027-03-01T10:00:00Z";

    fn t0() -> time::Unix {
        time::parse_rfc3339(T0).unwrap()
    }

    fn args(s: &[&str]) -> Args {
        Args::parse(s).unwrap()
    }

    struct Fx {
        dir: std::path::PathBuf,
        rel: String,
        root: String,
        feed: String,
        keys: String,
        root_pub: String,
    }

    fn fx(name: &str) -> Fx {
        let dir = std::env::temp_dir().join(format!("xtask-feed-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = |n: &str| dir.join(n).to_string_lossy().into_owned();
        let (rel, root, feed, keys) = (
            p("rel-test.key"),
            p("root-test.key"),
            p("preview.json"),
            p("keys.json"),
        );
        run(
            "keygen",
            &args(&["--test", "--id", "rel-test-2027", "--out", &rel]),
            t0(),
        )
        .unwrap();
        run(
            "keygen",
            &args(&["--test", "--id", "root-test", "--out", &root]),
            t0(),
        )
        .unwrap();
        let rel_pub = |p: &str| {
            let f: SecretKeyFile = serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap();
            SecretKey::from_file(&f).unwrap().public().to_b64()
        };
        let add = format!("rel-test-2027={}@2099-12-31", rel_pub(&rel));
        run(
            "keys",
            &args(&[
                "--out", &keys, "--root", &root, "--serial", "1", "--add", &add,
            ]),
            t0(),
        )
        .unwrap();
        let root_pub = format!("root-test:{}", rel_pub(&root));
        Fx {
            dir,
            rel,
            root,
            feed,
            keys,
            root_pub,
        }
    }

    fn verify(f: &Fx) -> R<String> {
        run(
            "verify",
            &args(&["--feed", &f.feed, "--keys", &f.keys, "--root", &f.root_pub]),
            t0() + 3600,
        )
    }

    fn load(f: &Fx) -> Feed {
        serde_json::from_slice(&std::fs::read(&f.feed).unwrap()).unwrap()
    }

    fn add(f: &Fx, v: &str, target: &str, extra: &[&str], now: time::Unix) -> R<String> {
        let sha = "ab".repeat(32);
        let mut a = vec![
            "--feed",
            &f.feed,
            "--key",
            &f.rel,
            "--version",
            v,
            "--target",
            target,
            "--kind",
            "app-zip",
            "--url",
            "https://example.invalid/a.zip",
            "--size",
            "100",
            "--sha256",
            &sha,
        ];
        a.extend_from_slice(extra);
        run("add", &args(&a), now)
    }

    #[test]
    fn new_add_pull_rollout_each_re_sign() {
        let f = fx("flow");
        run(
            "new",
            &args(&["--feed", &f.feed, "--channel", "preview", "--key", &f.rel]),
            t0(),
        )
        .unwrap();
        verify(&f).unwrap();
        add(
            &f,
            "3.0.0-beta.1",
            "darwin-arm64",
            &["--rollout", "0.1"],
            t0(),
        )
        .unwrap();
        let g1 = load(&f).generated;
        verify(&f).unwrap();
        // The same version for another target (per-platform publish).
        add(&f, "3.0.0-beta.1", "linux-x64", &[], t0()).unwrap();
        assert_eq!(load(&f).releases[0].targets.len(), 2);
        // A second edit in the same second still moves `generated` forward.
        assert!(time::parse_rfc3339(&load(&f).generated) > time::parse_rfc3339(&g1));
        let sig_before = load(&f).sig;
        run(
            "rollout",
            &args(&[
                "--feed",
                &f.feed,
                "--key",
                &f.rel,
                "--version",
                "3.0.0-beta.1",
                "--to",
                "0.5",
            ]),
            t0(),
        )
        .unwrap();
        assert_eq!(load(&f).releases[0].rollout, 0.5);
        assert_ne!(load(&f).sig, sig_before);
        verify(&f).unwrap();
        run(
            "pull",
            &args(&[
                "--feed",
                &f.feed,
                "--key",
                &f.rel,
                "--version",
                "3.0.0-beta.1",
            ]),
            t0(),
        )
        .unwrap();
        assert!(load(&f).releases[0].pulled);
        verify(&f).unwrap();
        // Pulling twice, or a version that is not there, fails without touching the file.
        let before = std::fs::read(&f.feed).unwrap();
        assert!(
            run(
                "pull",
                &args(&[
                    "--feed",
                    &f.feed,
                    "--key",
                    &f.rel,
                    "--version",
                    "3.0.0-beta.1"
                ]),
                t0()
            )
            .is_err()
        );
        assert!(
            run(
                "pull",
                &args(&["--feed", &f.feed, "--key", &f.rel, "--version", "9.9.9"]),
                t0()
            )
            .is_err()
        );
        assert_eq!(std::fs::read(&f.feed).unwrap(), before);
        let _ = std::fs::remove_dir_all(&f.dir);
    }

    #[test]
    fn a_hand_edit_breaks_the_signature() {
        let f = fx("tamper");
        run(
            "new",
            &args(&["--feed", &f.feed, "--channel", "preview", "--key", &f.rel]),
            t0(),
        )
        .unwrap();
        add(
            &f,
            "3.0.0-beta.1",
            "darwin-arm64",
            &["--rollout", "0.1"],
            t0(),
        )
        .unwrap();
        let text = std::fs::read_to_string(&f.feed)
            .unwrap()
            .replace("\"rollout\": 0.1", "\"rollout\": 1.0");
        std::fs::write(&f.feed, text).unwrap();
        assert!(verify(&f).unwrap_err().contains("bad-signature"));
        let _ = std::fs::remove_dir_all(&f.dir);
    }

    #[test]
    fn feeds_only_grow_and_keep_twenty() {
        let f = fx("grow");
        run(
            "new",
            &args(&["--feed", &f.feed, "--channel", "nightly", "--key", &f.rel]),
            t0(),
        )
        .unwrap();
        for i in 1..=22 {
            add(&f, &format!("3.0.{i}"), "windows-x64", &[], t0() + i).unwrap();
        }
        let feed = load(&f);
        assert_eq!(feed.releases.len(), 20);
        assert_eq!(feed.releases[0].version.to_string(), "3.0.22");
        assert!(add(&f, "3.0.5", "windows-x64", &[], t0() + 100).is_err());
        assert!(
            add(&f, "3.0.22", "windows-x64", &[], t0() + 100).is_err(),
            "a target is never replaced"
        );
        verify(&f).unwrap();
        let _ = std::fs::remove_dir_all(&f.dir);
    }

    #[test]
    fn deltas_and_manifests_are_pinned() {
        let f = fx("delta");
        run(
            "new",
            &args(&["--feed", &f.feed, "--channel", "preview", "--key", &f.rel]),
            t0(),
        )
        .unwrap();
        let d = format!("3.0.0,https://example.invalid/d.tar,10,{}", "cd".repeat(32));
        let files_sha = "ef".repeat(32);
        add(
            &f,
            "3.0.1",
            "linux-x64",
            &[
                "--delta",
                &d,
                "--files-url",
                "https://example.invalid/files.json",
                "--files-size",
                "9",
                "--files-sha256",
                &files_sha,
            ],
            t0(),
        )
        .unwrap();
        let a = &load(&f).releases[0].targets[&Target::LinuxX64];
        assert_eq!(a.deltas[0].sha256, "cd".repeat(32));
        assert_eq!(a.files.as_ref().unwrap().sha256, files_sha);
        verify(&f).unwrap();
        // A delta without a valid hash is refused before signing.
        let bad = "3.0.0,https://example.invalid/d.tar,10,nothex";
        assert!(add(&f, "3.0.2", "linux-x64", &["--delta", bad], t0()).is_err());
        let _ = std::fs::remove_dir_all(&f.dir);
    }

    #[test]
    fn revoking_a_key_in_keys_json_refuses_its_feeds() {
        let f = fx("revoke");
        run(
            "new",
            &args(&["--feed", &f.feed, "--channel", "preview", "--key", &f.rel]),
            t0(),
        )
        .unwrap();
        verify(&f).unwrap();
        run(
            "keys",
            &args(&[
                "--out",
                &f.keys,
                "--root",
                &f.root,
                "--serial",
                "2",
                "--revoke",
                "rel-test-2027",
            ]),
            t0(),
        )
        .unwrap();
        assert!(verify(&f).unwrap_err().contains("revoked"));
        let _ = std::fs::remove_dir_all(&f.dir);
    }

    #[test]
    fn keygen_makes_test_keys_only_and_never_overwrites() {
        let f = fx("keygen");
        let out = f.dir.join("k.key").to_string_lossy().into_owned();
        assert!(run("keygen", &args(&["--id", "rel-2027", "--out", &out]), t0()).is_err());
        assert!(
            run(
                "keygen",
                &args(&["--test", "--ceremony", "--id", "rel-test", "--out", &out]),
                t0()
            )
            .is_err()
        );
        assert!(
            run(
                "keygen",
                &args(&["--ceremony", "--id", "rel-test", "--out", &out]),
                t0()
            )
            .is_err()
        );
        assert!(!std::path::Path::new(&out).exists());
        assert!(
            run(
                "keygen",
                &args(&["--test", "--id", "rel-2027", "--out", &out]),
                t0()
            )
            .is_err(),
            "id must say test"
        );
        run(
            "keygen",
            &args(&["--test", "--id", "rel-test-a", "--out", &out]),
            t0(),
        )
        .unwrap();
        assert!(
            run(
                "keygen",
                &args(&["--test", "--id", "rel-test-b", "--out", &out]),
                t0()
            )
            .is_err()
        );
        let k: SecretKeyFile = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
        assert!(k.test);
        let _ = std::fs::remove_dir_all(&f.dir);
    }
}
