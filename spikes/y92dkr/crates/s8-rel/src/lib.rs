//! S8 spike: the update trust chain of 08-deep §3.5 (D6) and the binary swap.
//!
//! ```text
//! root key (offline) ── signs ──► keys.json  (+ keys.json.sig, base64 Ed25519 over the file bytes)
//!                                   └─ release key "rel-…" ── signs ──► feed.json (+ feed.json.sig)
//! ```
//! The client embeds only the root public key. Signatures are detached and cover the exact
//! file bytes, so no JSON canonicalisation is needed.

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
use ed25519_dalek::{Signature, Signer as _, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct KeyEntry {
    pub id: String,
    /// base64 of the 32-byte Ed25519 public key
    #[serde(rename = "pub")]
    pub public: String,
    /// last valid day, `YYYY-MM-DD` (UTC)
    #[serde(rename = "notAfter")]
    pub not_after: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct Keys {
    pub v: u32,
    pub keys: Vec<KeyEntry>,
    #[serde(default)]
    pub revoked: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct FeedSig {
    pub key: String,
    pub sig: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct TargetEntry {
    pub version: String,
    pub file: String,
    pub sha256: String,
    pub size: u64,
    #[serde(default)]
    pub tag: String,
    /// seconds since the Unix epoch when this target went live
    #[serde(default)]
    pub published: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct Feed {
    pub v: u32,
    pub channel: String,
    pub targets: BTreeMap<String, TargetEntry>,
}

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Json(serde_json::Error),
    BadKey(String),
    BadSignature(&'static str),
    UnknownKey(String),
    Revoked(String),
    Expired { key: String, not_after: String },
    NoTarget(String),
    Hash { want: String, got: String },
    Size { want: u64, got: u64 },
    Swap(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "io: {e}"),
            Error::Json(e) => write!(f, "json: {e}"),
            Error::BadKey(m) => write!(f, "bad key: {m}"),
            Error::BadSignature(what) => write!(f, "bad signature on {what}"),
            Error::UnknownKey(id) => write!(f, "feed is signed by a key keys.json does not list: {id}"),
            Error::Revoked(id) => write!(f, "feed is signed by a revoked key: {id}"),
            Error::Expired { key, not_after } => write!(f, "release key {key} expired on {not_after}"),
            Error::NoTarget(t) => write!(f, "the feed has no entry for target {t}"),
            Error::Hash { want, got } => write!(f, "sha256 mismatch: feed says {want}, file is {got}"),
            Error::Size { want, got } => write!(f, "size mismatch: feed says {want}, file is {got}"),
            Error::Swap(m) => write!(f, "swap: {m}"),
        }
    }
}
impl std::error::Error for Error {}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}
impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Json(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// A fresh Ed25519 key from the OS random source. Returns (secret seed, public key), both base64.
pub fn keygen() -> Result<(String, String)> {
    let mut seed = [0u8; 32];
    getrandom::getrandom(&mut seed).map_err(|e| Error::BadKey(e.to_string()))?;
    let key = SigningKey::from_bytes(&seed);
    Ok((B64.encode(seed), B64.encode(key.verifying_key().as_bytes())))
}

fn signing_key(secret_b64: &str) -> Result<SigningKey> {
    let bytes = B64
        .decode(secret_b64.trim())
        .map_err(|e| Error::BadKey(e.to_string()))?;
    let seed: [u8; 32] = bytes
        .try_into()
        .map_err(|_| Error::BadKey("a secret key is 32 bytes".into()))?;
    Ok(SigningKey::from_bytes(&seed))
}

fn verifying_key(public_b64: &str) -> Result<VerifyingKey> {
    let bytes = B64
        .decode(public_b64.trim())
        .map_err(|e| Error::BadKey(e.to_string()))?;
    let raw: [u8; 32] = bytes
        .try_into()
        .map_err(|_| Error::BadKey("a public key is 32 bytes".into()))?;
    VerifyingKey::from_bytes(&raw).map_err(|e| Error::BadKey(e.to_string()))
}

/// Detached base64 signature over `bytes`.
pub fn sign(secret_b64: &str, bytes: &[u8]) -> Result<String> {
    Ok(B64.encode(signing_key(secret_b64)?.sign(bytes).to_bytes()))
}

fn check(public_b64: &str, bytes: &[u8], sig_b64: &str, what: &'static str) -> Result<()> {
    let sig = B64
        .decode(sig_b64.trim())
        .ok()
        .and_then(|b| Signature::from_slice(&b).ok())
        .ok_or(Error::BadSignature(what))?;
    // verify_strict rejects the malleable and small-order cases plain verify lets through.
    verifying_key(public_b64)?
        .verify_strict(bytes, &sig)
        .map_err(|_| Error::BadSignature(what))
}

/// Today's UTC date as `YYYY-MM-DD` (civil-from-days, no date crate needed).
pub fn today() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    date_of(secs)
}

pub fn date_of(unix_secs: u64) -> String {
    let z = (unix_secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

/// Walk the whole chain. `today` is `YYYY-MM-DD`; pass [`today()`] outside tests.
pub fn verify_chain(
    root_pub_b64: &str,
    keys_bytes: &[u8],
    keys_sig_b64: &str,
    feed_bytes: &[u8],
    feed_sig_json: &[u8],
    today: &str,
) -> Result<Feed> {
    check(root_pub_b64, keys_bytes, keys_sig_b64, "keys.json")?;
    let keys: Keys = serde_json::from_slice(keys_bytes)?;
    let sig: FeedSig = serde_json::from_slice(feed_sig_json)?;
    if keys.revoked.iter().any(|r| r == &sig.key) {
        return Err(Error::Revoked(sig.key));
    }
    let entry = keys
        .keys
        .iter()
        .find(|k| k.id == sig.key)
        .ok_or_else(|| Error::UnknownKey(sig.key.clone()))?;
    if today > entry.not_after.as_str() {
        return Err(Error::Expired {
            key: entry.id.clone(),
            not_after: entry.not_after.clone(),
        });
    }
    check(&entry.public, feed_bytes, &sig.sig, "feed.json")?;
    Ok(serde_json::from_slice(feed_bytes)?)
}

pub fn sha256_hex(path: &Path) -> Result<(String, u64)> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let size = io::copy(&mut file, &mut hasher)?;
    let hex = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    Ok((hex, size))
}

/// Check a downloaded file against its feed entry.
pub fn check_artifact(entry: &TargetEntry, path: &Path) -> Result<()> {
    let (got, size) = sha256_hex(path)?;
    if size != entry.size {
        return Err(Error::Size {
            want: entry.size,
            got: size,
        });
    }
    if got != entry.sha256 {
        return Err(Error::Hash {
            want: entry.sha256.clone(),
            got,
        });
    }
    Ok(())
}

fn sibling(exe: &Path, suffix: &str) -> PathBuf {
    let mut name = exe.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    exe.with_file_name(name)
}

/// Replace `exe` with `new`, keeping the old file until the new one is in place.
///
/// 1. copy `new` next to `exe` as `<exe>.new` (same volume, so the renames are atomic)
/// 2. rename `exe` → `<exe>.old`  (allowed on Windows even while `exe` is running)
/// 3. rename `<exe>.new` → `exe`; if that fails, rename `<exe>.old` back (rollback)
/// 4. try to delete `<exe>.old`; on Windows a running image cannot be deleted, so it is
///    left for [`clean_old`] on the next start.
pub fn swap(exe: &Path, new: &Path) -> Result<()> {
    let staged = sibling(exe, ".new");
    let old = sibling(exe, ".old");
    fs::copy(new, &staged)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&staged, fs::Permissions::from_mode(0o755))?;
    }
    if old.exists() {
        // A leftover from an earlier update whose image has since exited.
        let _ = fs::remove_file(&old);
    }
    if old.exists() {
        let _ = fs::remove_file(&staged);
        return Err(Error::Swap(format!("{} is still in use", old.display())));
    }
    if let Err(e) = fs::rename(exe, &old) {
        let _ = fs::remove_file(&staged);
        return Err(Error::Swap(format!("could not move the old file aside: {e}")));
    }
    if let Err(e) = fs::rename(&staged, exe) {
        let back = fs::rename(&old, exe);
        let _ = fs::remove_file(&staged);
        return Err(Error::Swap(format!(
            "could not move the new file in: {e}; rollback {}",
            if back.is_ok() { "ok" } else { "FAILED" }
        )));
    }
    let _ = fs::remove_file(&old);
    Ok(())
}

/// Delete a `<exe>.old` left by a swap that ran while the old image was still mapped.
pub fn clean_old(exe: &Path) {
    let _ = fs::remove_file(sibling(exe, ".old"));
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Chain {
        root_pub: String,
        keys: Vec<u8>,
        keys_sig: String,
        feed: Vec<u8>,
        feed_sig: Vec<u8>,
        rel_secret: String,
    }

    fn chain(not_after: &str, revoked: &[&str]) -> Chain {
        let (root_secret, root_pub) = keygen().unwrap();
        let (rel_secret, rel_pub) = keygen().unwrap();
        let keys = serde_json::to_vec_pretty(&Keys {
            v: 1,
            keys: vec![KeyEntry {
                id: "rel-test".into(),
                public: rel_pub,
                not_after: not_after.into(),
            }],
            revoked: revoked.iter().map(|s| s.to_string()).collect(),
        })
        .unwrap();
        let keys_sig = sign(&root_secret, &keys).unwrap();
        let mut targets = BTreeMap::new();
        targets.insert(
            "linux-x64".to_string(),
            TargetEntry {
                version: "0.0.2".into(),
                file: "new.bin".into(),
                sha256: String::new(),
                size: 0,
                tag: "s8-v0.0.2".into(),
                published: 0,
            },
        );
        let feed = serde_json::to_vec_pretty(&Feed {
            v: 1,
            channel: "test".into(),
            targets,
        })
        .unwrap();
        let feed_sig = serde_json::to_vec(&FeedSig {
            key: "rel-test".into(),
            sig: sign(&rel_secret, &feed).unwrap(),
        })
        .unwrap();
        Chain {
            root_pub,
            keys,
            keys_sig,
            feed,
            feed_sig,
            rel_secret,
        }
    }

    fn verify(c: &Chain, today: &str) -> Result<Feed> {
        verify_chain(&c.root_pub, &c.keys, &c.keys_sig, &c.feed, &c.feed_sig, today)
    }

    #[test]
    fn good_chain_verifies() {
        let c = chain("2028-06-30", &[]);
        let feed = verify(&c, "2027-01-01").unwrap();
        assert_eq!(feed.targets["linux-x64"].version, "0.0.2");
        // The last valid day still counts.
        verify(&c, "2028-06-30").unwrap();
    }

    #[test]
    fn tampered_feed_is_refused() {
        let mut c = chain("2028-06-30", &[]);
        let text = String::from_utf8(c.feed.clone())
            .unwrap()
            .replace("0.0.2", "9.9.9");
        c.feed = text.into_bytes();
        assert!(matches!(
            verify(&c, "2027-01-01"),
            Err(Error::BadSignature("feed.json"))
        ));
    }

    #[test]
    fn tampered_keys_are_refused() {
        let mut c = chain("2028-06-30", &[]);
        let text = String::from_utf8(c.keys.clone()).unwrap().replace("2028", "2099");
        c.keys = text.into_bytes();
        assert!(matches!(
            verify(&c, "2027-01-01"),
            Err(Error::BadSignature("keys.json"))
        ));
    }

    #[test]
    fn wrong_root_is_refused() {
        let mut c = chain("2028-06-30", &[]);
        c.root_pub = keygen().unwrap().1;
        assert!(matches!(
            verify(&c, "2027-01-01"),
            Err(Error::BadSignature("keys.json"))
        ));
    }

    #[test]
    fn expired_release_key_is_refused() {
        let c = chain("2028-06-30", &[]);
        assert!(matches!(verify(&c, "2028-07-01"), Err(Error::Expired { .. })));
    }

    #[test]
    fn revoked_release_key_is_refused() {
        let c = chain("2028-06-30", &["rel-test"]);
        assert!(matches!(verify(&c, "2027-01-01"), Err(Error::Revoked(_))));
    }

    #[test]
    fn feed_signed_by_an_unlisted_key_is_refused() {
        let mut c = chain("2028-06-30", &[]);
        c.feed_sig = serde_json::to_vec(&FeedSig {
            key: "rel-other".into(),
            sig: sign(&c.rel_secret, &c.feed).unwrap(),
        })
        .unwrap();
        assert!(matches!(verify(&c, "2027-01-01"), Err(Error::UnknownKey(_))));
    }

    #[test]
    fn dates() {
        assert_eq!(date_of(0), "1970-01-01");
        assert_eq!(date_of(951_782_400), "2000-02-29");
        assert_eq!(date_of(1_798_070_400), "2026-12-24");
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("s8-rel-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn artifact_hash_and_size_are_checked() {
        let dir = scratch("hash");
        let file = dir.join("new.bin");
        fs::write(&file, b"version two").unwrap();
        let (sha256, size) = sha256_hex(&file).unwrap();
        let mut entry = TargetEntry {
            version: "2".into(),
            file: "new.bin".into(),
            sha256,
            size,
            tag: String::new(),
            published: 0,
        };
        check_artifact(&entry, &file).unwrap();
        fs::write(&file, b"version 2wo").unwrap();
        assert!(matches!(check_artifact(&entry, &file), Err(Error::Hash { .. })));
        entry.size += 1;
        assert!(matches!(check_artifact(&entry, &file), Err(Error::Size { .. })));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn swap_replaces_and_cleans_up() {
        let dir = scratch("swap");
        let exe = dir.join("app");
        let new = dir.join("download");
        fs::write(&exe, b"one").unwrap();
        fs::write(&new, b"two").unwrap();
        swap(&exe, &new).unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"two");
        assert!(!sibling(&exe, ".old").exists());
        assert!(!sibling(&exe, ".new").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failed_swap_leaves_the_old_file() {
        let dir = scratch("swap-fail");
        let exe = dir.join("app");
        fs::write(&exe, b"one").unwrap();
        assert!(swap(&exe, &dir.join("missing")).is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"one");
        assert!(!sibling(&exe, ".new").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
