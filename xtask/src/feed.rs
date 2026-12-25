//! `cargo xtask feed …`: edit and re-sign the update feed and `keys.json` (REL-1.4;
//! plan/08-platforms-release-deep.md §3.5, §3.8).
//!
//! ```text
//! CHAIN = --keys keys.json --root ID:PUBKEY_B64
//! cargo xtask feed new     --feed F --channel stable|preview|nightly --key K CHAIN
//! cargo xtask feed add     --feed F --key K CHAIN --version V --target T --kind KIND --url U --size N --sha256 H
//!                          [--notes URL] [--rollout X] [--critical] [--major-gate] [--min-from V]
//!                          [--files-url U --files-size N --files-sha256 H] [--mac-team ID]
//!                          [--delta FROM,URL,SIZE,SHA256]…
//! cargo xtask feed pull    --feed F --key K CHAIN --version V
//! cargo xtask feed rollout --feed F --key K CHAIN --version V --to X
//! cargo xtask feed resign  --feed F --key K CHAIN       (the CI timer: a fresh 30 days)
//! cargo xtask feed keys    --out keys.json --root K --serial N [--add ID=PUBKEY_B64@YYYY-MM-DD@CHANNEL,…]… [--revoke ID]…
//!                          (valid 400 days from now; signs with a key file: test chains only)
//! cargo xtask feed keygen  --test --id ID --out K        (tests and test feeds)
//! cargo xtask feed keygen  --ceremony --id ID --out K    (the owner's key ceremony only, offline)
//! cargo xtask feed verify  --feed F CHAIN
//! ```
//!
//! **An edit never launders its input.** Before `add`, `pull`, `rollout` and `resign` change a
//! feed, the file is read strictly (duplicate members refused) and verified as a client would:
//! `keys.json` against the root, the feed's signature by a key `keys.json` lists for the feed's
//! channel, unrevoked and unexpired, and the content rules. A hand edit, a feed signed by an
//! unknown or wrong-channel key, or any other tampering stops the command and the file is left
//! as it is. Only an expired validity is accepted on input (re-signing a feed CI did not
//! refresh in time is the point of `resign`). The new file is verified again, with the client's
//! rules, before it replaces the old one.
//!
//! Every edit re-signs the whole feed, adds one to `seq`, moves `generated` forward (never
//! backwards, so a client's replay floor always accepts the new file) and sets `expires` to 30
//! days after it (plan/13 decision 39).
//!
//! **After a revocation or a missed rotation** the old feed cannot be edited: its key is
//! revoked or past its `notAfter`, so it does not verify, and it is never re-signed. The
//! channel starts again with `new` under the new key (`seq` 1) and its releases are added back
//! from the release records; clients let go of the old key's `seq` floor as soon as the new
//! `keys.json` says that key may no longer sign the channel (`ANAHTAR-TORENI.md`). `K` is a secret key file
//! (`faustian-update-secret-key`). **Tests and CI only ever make test keys** (`--test`, ids that
//! contain `test`). The real keys come from the owner's key ceremony
//! (`crates/faustian-update/ANAHTAR-TORENI.md`): there the root seed exists only in RAM on an
//! offline live system, is loaded into two hardware keys and written on paper, and is never
//! stored as a file; `keys` here signs with a key file, so it is for test chains until the
//! hardware signing path exists. Ceremony keys (`--ceremony`, ids without `test`) are made only
//! in that ceremony. No real key enters the repository.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use faustian_update::feed::{
    Artifact, ArtifactKind, Channel, Delta, Expect, Feed, MAX_RELEASES, Pinned, Release, Target,
    UrlPolicy, verify_feed,
};
use faustian_update::keys::{TrustedKeys, verify_keys};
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
        "usage: cargo xtask feed new|add|pull|rollout|resign|keys|keygen|verify … (see xtask/src/feed.rs)"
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
            let t = chain(a, now)?;
            let mut f = Feed {
                v: 1,
                channel,
                seq: 1,
                generated: time::format_rfc3339(now),
                expires: time::format_rfc3339(now + time::FEED_VALIDITY),
                releases: vec![],
                sig: None,
            };
            save(path, &mut f, &key(a)?, &t, now)?;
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
        "resign" => edit(a, now, |_| Ok("unchanged".into())),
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
                "{} {} -> {} (public {})",
                if k.test { "test key" } else { "ceremony key" },
                k.id,
                out.display(),
                k.public().to_b64()
            ))
        }
        "verify" => {
            let t = chain(a, now)?;
            let fb = read(a.need("feed")?)?;
            let urls = UrlPolicy {
                allow_loopback_http: a.flag("allow-loopback-http"),
            };
            let f = check_feed(&fb, &t, now, urls, false)?;
            Ok(format!(
                "ok: {} feed seq {}, {} releases, signed by {}, valid until {}",
                f.channel,
                f.seq,
                f.releases.len(),
                f.sig.map(|s| s.key_id).unwrap_or_default(),
                f.expires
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

/// `keys.json` from `--keys`, verified against the root public key `--root ID:BASE64`.
fn chain(a: &Args, now: time::Unix) -> R<TrustedKeys> {
    let (id, b64) = a
        .need("root")?
        .split_once(':')
        .ok_or("--root is ID:BASE64 (the root public key)")?;
    let root = PublicKey::from_b64(id, b64).map_err(|e| e.to_string())?;
    let kb = read(a.need("keys")?)?;
    verify_keys(&kb, &[root], 0, now).map_err(|e| format!("keys.json: {e}"))
}

/// Verify feed bytes as a client would, for the channel the feed names (the signing key must
/// be bound to it). `allow_expired` only for an input about to be re-signed.
fn check_feed(
    bytes: &[u8],
    t: &TrustedKeys,
    now: time::Unix,
    urls: UrlPolicy,
    allow_expired: bool,
) -> R<Feed> {
    let doc: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let channel = doc
        .get("channel")
        .and_then(|c| c.as_str())
        .and_then(Channel::parse)
        .ok_or("the feed names no known channel")?;
    verify_feed(
        bytes,
        Expect {
            channel,
            floor: None,
            now,
            urls,
            keys: t,
            allow_expired,
        },
    )
    .map_err(|e| e.to_string())
}

/// The URL rule the publisher applies (loopback http is allowed for test feeds).
const PUBLISH_URLS: UrlPolicy = UrlPolicy {
    allow_loopback_http: true,
};

/// Verify, change, re-sign, verify again, save.
fn edit(a: &Args, now: time::Unix, change: impl FnOnce(&mut Feed) -> R<String>) -> R<String> {
    let path = Path::new(a.need("feed")?);
    let t = chain(a, now)?;
    let mut f = check_feed(&read(a.need("feed")?)?, &t, now, PUBLISH_URLS, true).map_err(|e| {
        format!(
            "{}: {e}; not edited (a feed that does not verify is never re-signed; after a revocation or a missed rotation, start the channel again with `feed new` under the new key: ANAHTAR-TORENI.md)",
            path.display()
        )
    })?;
    let k = key(a)?;
    // `seq` grows by one; `generated` only moves forward, by at least one second per edit, so
    // a client's replay floors always accept the new file.
    f.seq = f.seq.checked_add(1).ok_or("seq overflow")?;
    let g = match time::parse_rfc3339(&f.generated) {
        Some(b) if now <= b => b + 1,
        _ => now,
    };
    f.generated = time::format_rfc3339(g);
    f.expires = time::format_rfc3339(g + time::FEED_VALIDITY);
    let msg = change(&mut f)?;
    save(path, &mut f, &k, &t, now)?;
    Ok(format!(
        "{msg}; seq {}, valid until {}, re-signed by {}",
        f.seq,
        f.expires,
        f.sig.as_ref().unwrap().key_id
    ))
}

fn save(path: &Path, f: &mut Feed, k: &SecretKey, t: &TrustedKeys, now: time::Unix) -> R<()> {
    f.validate(PUBLISH_URLS).map_err(|e| e.to_string())?;
    f.sign(k).map_err(|e| e.to_string())?;
    let mut text = serde_json::to_string_pretty(f).map_err(|e| e.to_string())?;
    text.push('\n');
    // What is written must verify as a client would see it (the key bound to this channel,
    // listed, unexpired), or nothing is written.
    check_feed(text.as_bytes(), t, now, PUBLISH_URLS, false)
        .map_err(|e| format!("the new feed would not verify: {e}; nothing written"))?;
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
        let form = || format!("--add is ID=PUB@YYYY-MM-DD@CHANNEL[,CHANNEL]: {s:?}");
        let (id, rest) = s.split_once('=').ok_or_else(form)?;
        let mut it = rest.split('@');
        let (Some(b64), Some(na), Some(chs), None) = (it.next(), it.next(), it.next(), it.next())
        else {
            return Err(form());
        };
        PublicKey::from_b64(id, b64).map_err(|e| e.to_string())?;
        time::parse_date(na).ok_or(format!("bad date {na:?}"))?;
        let channels = chs
            .split(',')
            .map(|c| Channel::parse(c).ok_or(format!("bad channel {c:?}")))
            .collect::<R<Vec<_>>>()?;
        entries.push(json!({"id": id, "ed25519": b64, "notAfter": na, "channels": channels}));
    }
    let mut doc = json!({
        "v": 1,
        "serial": serial,
        "generated": time::format_rfc3339(now),
        "expires": time::format_rfc3339(now + time::KEYS_VALIDITY),
        "keys": entries,
        "revoked": a.all("revoke"),
    });
    root.sign_doc(&mut doc).map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec_pretty(&doc).unwrap();
    // Check what was written, as a client would.
    verify_keys(&bytes, &[root.public()], serial, now).map_err(|e| e.to_string())?;
    let out = a.need("out")?;
    std::fs::write(out, [bytes, b"\n".to_vec()].concat()).map_err(|e| e.to_string())?;
    Ok(format!(
        "keys.json serial {serial} signed by {}, valid until {}",
        root.id,
        time::format_rfc3339(now + time::KEYS_VALIDITY)
    ))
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
        let add = format!("rel-test-2027={}@2099-12-31@preview,nightly", rel_pub(&rel));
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
            "--keys",
            &f.keys,
            "--root",
            &f.root_pub,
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
            &args(&[
                "--feed",
                &f.feed,
                "--channel",
                "preview",
                "--key",
                &f.rel,
                "--keys",
                &f.keys,
                "--root",
                &f.root_pub,
            ]),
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
                "--keys",
                &f.keys,
                "--root",
                &f.root_pub,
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
                "--keys",
                &f.keys,
                "--root",
                &f.root_pub,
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
                    "--keys",
                    &f.keys,
                    "--root",
                    &f.root_pub,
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
                &args(&[
                    "--feed",
                    &f.feed,
                    "--key",
                    &f.rel,
                    "--keys",
                    &f.keys,
                    "--root",
                    &f.root_pub,
                    "--version",
                    "9.9.9"
                ]),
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
            &args(&[
                "--feed",
                &f.feed,
                "--channel",
                "preview",
                "--key",
                &f.rel,
                "--keys",
                &f.keys,
                "--root",
                &f.root_pub,
            ]),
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
            &args(&[
                "--feed",
                &f.feed,
                "--channel",
                "nightly",
                "--key",
                &f.rel,
                "--keys",
                &f.keys,
                "--root",
                &f.root_pub,
            ]),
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
            &args(&[
                "--feed",
                &f.feed,
                "--channel",
                "preview",
                "--key",
                &f.rel,
                "--keys",
                &f.keys,
                "--root",
                &f.root_pub,
            ]),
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
            &args(&[
                "--feed",
                &f.feed,
                "--channel",
                "preview",
                "--key",
                &f.rel,
                "--keys",
                &f.keys,
                "--root",
                &f.root_pub,
            ]),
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

    fn edit_args<'a>(f: &'a Fx, extra: &[&'a str]) -> Args {
        let mut v = vec![
            "--feed",
            &f.feed,
            "--key",
            &f.rel,
            "--keys",
            &f.keys,
            "--root",
            &f.root_pub,
        ];
        v.extend_from_slice(extra);
        args(&v)
    }

    /// The review's P8: a hand-edited feed is never laundered by a re-sign. Every editing
    /// command refuses it and leaves the file as it is.
    #[test]
    fn a_tampered_feed_is_never_re_signed() {
        let f = fx("launder");
        run("new", &edit_args(&f, &["--channel", "preview"]), t0()).unwrap();
        add(&f, "3.0.1", "linux-x64", &["--rollout", "0.1"], t0()).unwrap();
        let good = std::fs::read_to_string(&f.feed).unwrap();
        let attempts: [(&str, &[&str]); 4] = [
            ("rollout", &["--version", "3.0.1", "--to", "0.2"]),
            ("pull", &["--version", "3.0.1"]),
            ("resign", &[]),
            ("add", &[]),
        ];
        let tampered = [
            // Rollout raised by hand.
            good.replace("\"rollout\": 0.1", "\"rollout\": 1.0"),
            // A second `url` member: one reader takes the first, another the last.
            good.replacen(
                "\"url\": \"https://example.invalid/a.zip\"",
                "\"url\": \"https://example.invalid/a.zip\", \"url\": \"https://evil.invalid/a.zip\"",
                1,
            ),
        ];
        for bad in &tampered {
            assert_ne!(bad, &good);
            std::fs::write(&f.feed, bad).unwrap();
            for (cmd, extra) in attempts {
                let e = if cmd == "add" {
                    add(&f, "3.0.2", "linux-x64", &[], t0() + 10)
                } else {
                    run(cmd, &edit_args(&f, extra), t0() + 10)
                }
                .unwrap_err();
                assert!(e.contains("not edited"), "{cmd}: {e}");
                assert_eq!(&std::fs::read_to_string(&f.feed).unwrap(), bad, "{cmd}");
            }
        }
        // Signed by a key keys.json does not list: refused the same way.
        let stranger = SecretKey::generate_test("rel-test-stranger").unwrap();
        let mut feed: Feed = serde_json::from_str(&good).unwrap();
        feed.sign(&stranger).unwrap();
        let text = serde_json::to_string_pretty(&feed).unwrap();
        std::fs::write(&f.feed, &text).unwrap();
        let e = run("resign", &edit_args(&f, &[]), t0() + 10).unwrap_err();
        assert!(
            e.contains("bad-signature") && e.contains("not edited"),
            "{e}"
        );
        assert_eq!(std::fs::read_to_string(&f.feed).unwrap(), text);
        let _ = std::fs::remove_dir_all(&f.dir);
    }

    /// plan/13 decision 44 at the publisher: a key not bound to the channel cannot make or
    /// re-sign its feed.
    #[test]
    fn a_key_signs_only_its_channels_feeds() {
        let f = fx("bound");
        // The fixture's release key is bound to preview and nightly.
        let e = run("new", &edit_args(&f, &["--channel", "stable"]), t0()).unwrap_err();
        assert!(e.contains("may not sign the stable feed"), "{e}");
        assert!(!Path::new(&f.feed).exists());
        // keys.json itself refuses a key bound to stable and another channel, or to none.
        let k = SecretKey::generate_test("rel-test-b").unwrap();
        for chs in ["stable,preview", "", "beta"] {
            let add = format!("rel-test-b={}@2099-12-31@{chs}", k.public().to_b64());
            let out = f.dir.join("k2.json").to_string_lossy().into_owned();
            assert!(
                run(
                    "keys",
                    &args(&[
                        "--out", &out, "--root", &f.root, "--serial", "2", "--add", &add
                    ]),
                    t0()
                )
                .is_err(),
                "{chs:?}"
            );
        }
        let no_channels = format!("rel-test-b={}@2099-12-31", k.public().to_b64());
        let out = f.dir.join("k3.json").to_string_lossy().into_owned();
        assert!(
            run(
                "keys",
                &args(&[
                    "--out",
                    &out,
                    "--root",
                    &f.root,
                    "--serial",
                    "2",
                    "--add",
                    &no_channels
                ]),
                t0()
            )
            .is_err()
        );
        let _ = std::fs::remove_dir_all(&f.dir);
    }

    /// plan/13 decision 39: each edit adds one to `seq` and gives 30 days; `resign` (the CI
    /// timer) refreshes an expired but authentic feed.
    #[test]
    fn resign_gives_a_fresh_30_days_and_a_higher_seq() {
        let f = fx("resign");
        run("new", &edit_args(&f, &["--channel", "nightly"]), t0()).unwrap();
        let first = load(&f);
        assert_eq!(first.seq, 1);
        assert_eq!(
            time::parse_rfc3339(&first.expires).unwrap(),
            t0() + time::FEED_VALIDITY
        );
        let later = t0() + 40 * 86_400;
        let check = |now| {
            run(
                "verify",
                &args(&["--feed", &f.feed, "--keys", &f.keys, "--root", &f.root_pub]),
                now,
            )
        };
        assert!(check(later).unwrap_err().contains("expired"));
        run("resign", &edit_args(&f, &[]), later).unwrap();
        let second = load(&f);
        assert_eq!(second.seq, 2);
        assert_eq!(time::parse_rfc3339(&second.generated), Some(later));
        assert_eq!(
            time::parse_rfc3339(&second.expires),
            Some(later + time::FEED_VALIDITY)
        );
        assert!(check(later).unwrap().contains("seq 2"));
        let _ = std::fs::remove_dir_all(&f.dir);
    }

    fn pub_of(p: &str) -> String {
        let f: SecretKeyFile = serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap();
        SecretKey::from_file(&f).unwrap().public().to_b64()
    }

    /// Make a test key `id` in the fixture's folder; returns its path.
    fn test_key(f: &Fx, id: &str) -> String {
        let p = f
            .dir
            .join(format!("{id}.key"))
            .to_string_lossy()
            .into_owned();
        run("keygen", &args(&["--test", "--id", id, "--out", &p]), t0()).unwrap();
        p
    }

    fn sign_keys(f: &Fx, serial: &str, add: &[&str], revoke: &[&str], now: time::Unix) {
        let mut a = vec!["--out", &f.keys, "--root", &f.root, "--serial", serial];
        for x in add {
            a.extend(["--add", x]);
        }
        for x in revoke {
            a.extend(["--revoke", x]);
        }
        run("keys", &args(&a), now).unwrap();
    }

    /// The ceremony's "Sürüm anahtarı çalınırsa" steps, as the tool does them: the revoking
    /// keys.json; `resign` refuses the stolen key's feed; the feed is moved aside and the
    /// channel starts again with `new` under the new key (seq 1); releases are added back.
    #[test]
    fn after_a_revocation_the_channel_starts_again_under_the_new_key() {
        let f = fx("revoked");
        run("new", &edit_args(&f, &["--channel", "preview"]), t0()).unwrap();
        for i in 1..=5 {
            add(
                &f,
                &format!("3.0.0-beta.{i}"),
                "darwin-arm64",
                &[],
                t0() + i,
            )
            .unwrap();
        }
        assert_eq!(load(&f).seq, 6);
        let new_key = test_key(&f, "rel-test-2027b");
        let add_new = format!(
            "rel-test-2027b={}@2099-12-31@preview,nightly",
            pub_of(&new_key)
        );
        // Step 1: serial 2 lists the new key and revokes the stolen one.
        sign_keys(&f, "2", &[&add_new], &["rel-test-2027"], t0() + 100);
        // `resign` keeps refusing a feed signed by a revoked key, and says what to do.
        let before = std::fs::read(&f.feed).unwrap();
        let base = [
            "--feed",
            &f.feed,
            "--key",
            &new_key,
            "--keys",
            &f.keys,
            "--root",
            &f.root_pub,
        ];
        let with = |extra: &[&str]| args(&[&base[..], extra].concat());
        let e = run("resign", &with(&[]), t0() + 200).unwrap_err();
        assert!(e.contains("revoked") && e.contains("feed new"), "{e}");
        assert_eq!(std::fs::read(&f.feed).unwrap(), before);
        // Step 2: the old feed is kept aside, the channel starts again under the new key.
        let aside = format!("{}.revoked", f.feed);
        std::fs::rename(&f.feed, &aside).unwrap();
        run("new", &with(&["--channel", "preview"]), t0() + 300).unwrap();
        assert_eq!(load(&f).seq, 1);
        assert_eq!(load(&f).sig.unwrap().key_id, "rel-test-2027b");
        // Step 3: the releases come back from the release records, signed by the new key.
        let sha = "ab".repeat(32);
        let add_args = with(&[
            "--version",
            "3.0.0-beta.5",
            "--target",
            "darwin-arm64",
            "--kind",
            "app-zip",
            "--url",
            "https://example.invalid/a.zip",
            "--size",
            "10",
            "--sha256",
            &sha,
        ]);
        run("add", &add_args, t0() + 400).unwrap();
        let now = load(&f);
        assert_eq!((now.seq, now.releases.len()), (2, 1));
        assert!(verify(&f).unwrap().contains("signed by rel-test-2027b"));
        // The stolen key's feed no longer verifies under the new list.
        let e = run(
            "verify",
            &args(&["--feed", &aside, "--keys", &f.keys, "--root", &f.root_pub]),
            t0() + 3600,
        )
        .unwrap_err();
        assert!(e.contains("revoked"), "{e}");
        let _ = std::fs::remove_dir_all(&f.dir);
    }

    /// The ceremony's missed rotation, as the tool does it: the old key is past its `notAfter`,
    /// so its feed is not re-signed; one new key list and `new` under the new key continue.
    #[test]
    fn after_a_missed_rotation_the_channel_starts_again_under_the_new_key() {
        let f = fx("rotation");
        let short = format!(
            "rel-test-2027={}@2027-03-10@preview,nightly",
            pub_of(&f.rel)
        );
        sign_keys(&f, "2", &[&short], &[], t0());
        run("new", &edit_args(&f, &["--channel", "preview"]), t0()).unwrap();
        let new_key = test_key(&f, "rel-test-2028");
        let add_new = format!(
            "rel-test-2028={}@2099-12-31@preview,nightly",
            pub_of(&new_key)
        );
        let late = t0() + 20 * 86_400; // 2027-03-21: the old key ended on 03-10
        sign_keys(&f, "3", &[&short, &add_new], &[], late);
        let base = [
            "--feed",
            &f.feed,
            "--key",
            &new_key,
            "--keys",
            &f.keys,
            "--root",
            &f.root_pub,
        ];
        let e = run("resign", &args(&base), late).unwrap_err();
        assert!(e.contains("expired") && e.contains("feed new"), "{e}");
        std::fs::rename(&f.feed, format!("{}.old", f.feed)).unwrap();
        run(
            "new",
            &args(&[&base[..], &["--channel", "preview"]].concat()),
            late,
        )
        .unwrap();
        assert_eq!(load(&f).seq, 1);
        let _ = std::fs::remove_dir_all(&f.dir);
    }

    /// keys.json carries `expires` (400 days after `generated`), and an expired list stops
    /// every command that reads it.
    #[test]
    fn keys_json_is_valid_for_400_days() {
        let f = fx("keys-expiry");
        let doc: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&f.keys).unwrap()).unwrap();
        assert_eq!(
            time::parse_rfc3339(doc["expires"].as_str().unwrap()),
            Some(t0() + time::KEYS_VALIDITY)
        );
        run("new", &edit_args(&f, &["--channel", "preview"]), t0()).unwrap();
        let after = t0() + time::KEYS_VALIDITY + time::CLOCK_SKEW + 1;
        let e = run("resign", &edit_args(&f, &[]), after).unwrap_err();
        assert!(e.contains("keys.json") && e.contains("expired"), "{e}");
        let _ = std::fs::remove_dir_all(&f.dir);
    }

    /// The ceremony's yearly rotation: both keys listed, `resign` with the new key while the
    /// old one is still valid; `seq` continues, so clients notice nothing.
    #[test]
    fn a_planned_rotation_continues_the_seq_under_the_new_key() {
        let f = fx("planned");
        run("new", &edit_args(&f, &["--channel", "preview"]), t0()).unwrap();
        add(&f, "3.0.0-beta.1", "darwin-arm64", &[], t0() + 1).unwrap();
        let new_key = test_key(&f, "rel-test-2028");
        let old = format!(
            "rel-test-2027={}@2099-12-31@preview,nightly",
            pub_of(&f.rel)
        );
        let new = format!(
            "rel-test-2028={}@2099-12-31@preview,nightly",
            pub_of(&new_key)
        );
        sign_keys(&f, "2", &[&old, &new], &[], t0() + 10);
        let base = [
            "--feed",
            &f.feed,
            "--key",
            &new_key,
            "--keys",
            &f.keys,
            "--root",
            &f.root_pub,
        ];
        run("resign", &args(&base), t0() + 20).unwrap();
        let after = load(&f);
        assert_eq!((after.seq, after.releases.len()), (3, 1));
        assert_eq!(after.sig.unwrap().key_id, "rel-test-2028");
        let _ = std::fs::remove_dir_all(&f.dir);
    }
}
