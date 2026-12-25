//! `keys.json`: the offline root key's list of release keys (plan/08-deep §3.5, D6).
//!
//! ```text
//! root key (offline, owner only) ── signs keys.json {v:1, serial, generated, expires,
//!                                     keys:[{id, ed25519, notAfter, channels}], revoked:[id], sig}
//!     └─ release key (online, CI environment "feed") ── signs feed/v1/<channel>.json
//! ```
//!
//! The app embeds only the root public key(s). A release key is accepted for a feed when
//! `keys.json` is signed by an embedded root, lists the key **for that feed's channel**, does
//! not revoke it, and the key's `notAfter` day has not ended. "Now" is the later of the system
//! clock and the signed documents' `generated` times, so a clock set back cannot revive an
//! expired key.
//!
//! Channel binding (plan/13 decision 44: "Preview ve Stable anahtarları ayrı"): every key
//! lists the channels it may sign, signed by the root. A key bound to `stable` may sign
//! nothing else, so the preview key, which signs on every owner-tagged preview build, can never
//! sign a stable feed, and the stable key never a preview one.
//!
//! `serial` only grows. A client remembers the highest serial it accepted and refuses a lower
//! one: an attacker cannot replay an old `keys.json` from before a revocation.
//!
//! A client that never saw the newer serial (a fresh install, or one that was offline) is
//! covered twice: every `keys.json` expires at most [`time::KEYS_VALIDITY`] (400 days) after it
//! was made, so a pre-revocation list stops working on its own; and the app carries
//! [`MIN_KEYS_SERIAL`], which the first release after a revocation raises, so no install of it
//! ever accepts a list from before. One public key may appear under one id only, so a channel
//! binding or a revocation cannot be listed around.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::UpdateError;
use crate::canon;
use crate::feed::Channel;
use crate::sign::{self, PublicKey, Sig};
use crate::time;

/// The lowest `keys.json` serial this build accepts, even on a fresh install with no saved
/// state. The release tooling sets it at build time through the environment variable
/// `FAUSTIAN_MIN_KEYS_SERIAL` (the serial of the newest `keys.json` that revoked a key; see
/// `ANAHTAR-TORENI.md`, "Sürüm anahtarı çalınırsa"); without it the floor is 1. A value that is
/// not a plain decimal number stops the build.
pub const MIN_KEYS_SERIAL: u64 = parse_serial(option_env!("FAUSTIAN_MIN_KEYS_SERIAL"));

const fn parse_serial(v: Option<&str>) -> u64 {
    let b = match v {
        None => return 1,
        Some(s) => s.as_bytes(),
    };
    assert!(
        !b.is_empty(),
        "FAUSTIAN_MIN_KEYS_SERIAL is empty; unset it or give a number"
    );
    let mut n: u64 = 0;
    let mut i = 0;
    while i < b.len() {
        assert!(
            b[i].is_ascii_digit(),
            "FAUSTIAN_MIN_KEYS_SERIAL must be a decimal number"
        );
        n = match n.checked_mul(10) {
            Some(m) => match m.checked_add((b[i] - b'0') as u64) {
                Some(x) => x,
                None => panic!("FAUSTIAN_MIN_KEYS_SERIAL is too large"),
            },
            None => panic!("FAUSTIAN_MIN_KEYS_SERIAL is too large"),
        };
        i += 1;
    }
    assert!(n >= 1, "FAUSTIAN_MIN_KEYS_SERIAL starts at 1");
    n
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeysFile {
    /// 1.
    pub v: u32,
    /// Grows by at least one with every published `keys.json`.
    pub serial: u64,
    /// RFC 3339 UTC.
    pub generated: String,
    /// RFC 3339 UTC, after `generated` and at most [`time::KEYS_VALIDITY`] after it.
    pub expires: String,
    pub keys: Vec<KeyEntry>,
    #[serde(default)]
    pub revoked: Vec<String>,
    pub sig: Option<Sig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyEntry {
    pub id: String,
    /// The public key, base64 of 32 bytes.
    pub ed25519: String,
    /// `YYYY-MM-DD`: the key signs feeds up to the end of this UTC day.
    pub not_after: String,
    /// The channels whose feeds this key may sign. Required, never empty; `stable` alone or
    /// no `stable` at all.
    pub channels: Vec<Channel>,
}

#[derive(Debug, Clone)]
struct Trusted {
    key: PublicKey,
    not_after: time::Unix,
    channels: Vec<Channel>,
}

/// The release keys a verified `keys.json` vouches for.
#[derive(Debug, Clone)]
pub struct TrustedKeys {
    pub serial: u64,
    /// When `keys.json` was made (a lower bound for "now").
    pub generated: time::Unix,
    keys: Vec<Trusted>,
    revoked: BTreeSet<String>,
}

impl TrustedKeys {
    /// The key a feed names, if it may sign `channel`'s feed at `now`.
    pub fn key_for(
        &self,
        id: &str,
        channel: Channel,
        now: time::Unix,
    ) -> Result<&PublicKey, UpdateError> {
        if self.revoked.contains(id) {
            return Err(UpdateError::BadSignature(format!("key {id} is revoked")));
        }
        let t =
            self.keys.iter().find(|t| t.key.id == id).ok_or_else(|| {
                UpdateError::BadSignature(format!("key {id} is not in keys.json"))
            })?;
        if now > t.not_after {
            return Err(UpdateError::BadSignature(format!(
                "key {id} expired at {}",
                time::format_rfc3339(t.not_after)
            )));
        }
        if !t.channels.contains(&channel) {
            return Err(UpdateError::BadSignature(format!(
                "key {id} may not sign the {channel} feed (keys.json binds it to {})",
                t.channels
                    .iter()
                    .map(|c| c.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )));
        }
        Ok(&t.key)
    }

    /// Whether `id` may still sign `channel`'s feed at `now` under this list.
    pub fn may_sign(&self, id: &str, channel: Channel, now: time::Unix) -> bool {
        self.key_for(id, channel, now).is_ok()
    }
}

/// Verify `keys.json` against the embedded root keys. Refuses a `serial` below `min_serial`
/// (a client passes the higher of its saved serial and [`MIN_KEYS_SERIAL`]), a `generated`
/// later than `clock` plus [`time::CLOCK_SKEW`], a validity longer than
/// [`time::KEYS_VALIDITY`], and a list that expired (`clock > expires + CLOCK_SKEW`).
pub fn verify_keys(
    bytes: &[u8],
    roots: &[PublicKey],
    min_serial: u64,
    clock: time::Unix,
) -> Result<TrustedKeys, UpdateError> {
    let doc =
        canon::parse_strict(bytes).map_err(|e| UpdateError::BadFeed(format!("keys.json: {e}")))?;
    // Signature first: nothing in an unverified document is acted on.
    let sig = sign::sig_of(&doc)?;
    let root = roots.iter().find(|r| r.id == sig.key_id).ok_or_else(|| {
        UpdateError::BadSignature(format!(
            "keys.json is signed by {:?}, not a root key",
            sig.key_id
        ))
    })?;
    sign::verify_doc(&doc, root)?;
    let f: KeysFile =
        serde_json::from_value(doc).map_err(|e| UpdateError::BadFeed(format!("keys.json: {e}")))?;
    if f.v != 1 {
        return Err(UpdateError::BadFeed(format!(
            "keys.json: unknown version {}",
            f.v
        )));
    }
    if f.serial < min_serial {
        return Err(UpdateError::Stale(format!(
            "keys.json serial {} is older than {min_serial}, already seen",
            f.serial
        )));
    }
    let generated = time::parse_rfc3339(&f.generated).ok_or_else(|| {
        UpdateError::BadFeed(format!("keys.json: bad generated {:?}", f.generated))
    })?;
    if generated > clock.saturating_add(time::CLOCK_SKEW) {
        return Err(UpdateError::BadFeed(format!(
            "keys.json is dated {}, more than a day after this computer's clock ({}); check the system clock",
            f.generated,
            time::format_rfc3339(clock)
        )));
    }
    let expires = time::parse_rfc3339(&f.expires)
        .ok_or_else(|| UpdateError::BadFeed(format!("keys.json: bad expires {:?}", f.expires)))?;
    if expires <= generated || expires - generated > time::KEYS_VALIDITY {
        return Err(UpdateError::BadFeed(format!(
            "keys.json: expires {} must be after generated {} and at most {} days later",
            f.expires,
            f.generated,
            time::KEYS_VALIDITY / 86_400
        )));
    }
    if clock > expires.saturating_add(time::CLOCK_SKEW) {
        return Err(UpdateError::Expired(format!(
            "keys.json serial {} expired at {}; no update is offered until a fresh key list is published",
            f.serial, f.expires
        )));
    }
    let mut keys = Vec::new();
    let mut seen = BTreeSet::new();
    let mut seen_pub = BTreeSet::new();
    for e in &f.keys {
        if !seen.insert(e.id.clone()) {
            return Err(UpdateError::BadFeed(format!(
                "keys.json: key {} listed twice",
                e.id
            )));
        }
        if roots.iter().any(|r| r.id == e.id) {
            return Err(UpdateError::BadFeed(format!(
                "keys.json: {} is a root key id; root keys never sign feeds",
                e.id
            )));
        }
        let end = time::end_of_date(&e.not_after).ok_or_else(|| {
            UpdateError::BadFeed(format!("keys.json: bad notAfter {:?}", e.not_after))
        })?;
        let distinct: BTreeSet<Channel> = e.channels.iter().copied().collect();
        if e.channels.is_empty() || distinct.len() != e.channels.len() {
            return Err(UpdateError::BadFeed(format!(
                "keys.json: {} needs a list of distinct channels",
                e.id
            )));
        }
        if distinct.contains(&Channel::Stable) && distinct.len() > 1 {
            return Err(UpdateError::BadFeed(format!(
                "keys.json: {} is bound to stable and another channel; the stable key signs stable only",
                e.id
            )));
        }
        let key = PublicKey::from_b64(&e.id, &e.ed25519)?;
        if roots.iter().any(|r| r.to_b64() == key.to_b64()) {
            return Err(UpdateError::BadFeed(format!(
                "keys.json: {} is a root public key; root keys never sign feeds",
                e.id
            )));
        }
        // The same key under two ids would carry two channel bindings, and revoking one id
        // would leave it signing under the other.
        if !seen_pub.insert(key.to_b64()) {
            return Err(UpdateError::BadFeed(format!(
                "keys.json: the public key of {} is already listed under another id",
                e.id
            )));
        }
        keys.push(Trusted {
            key,
            not_after: end,
            channels: e.channels.clone(),
        });
    }
    Ok(TrustedKeys {
        serial: f.serial,
        generated,
        keys,
        revoked: f.revoked.into_iter().collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sign::SecretKey;
    use serde_json::json;

    /// The clock in these tests: the day the `keys.json` below was made.
    const CLOCK: time::Unix = 1_798_761_600; // 2027-01-01T00:00:00Z

    fn keys_doc_ch(
        root: &SecretKey,
        serial: u64,
        entries: &[(&SecretKey, &str, &[&str])],
        revoked: &[&str],
    ) -> Vec<u8> {
        let mut d = json!({
            "v": 1,
            "serial": serial,
            "generated": "2027-01-01T00:00:00Z",
            "expires": "2028-01-01T00:00:00Z",
            "keys": entries.iter().map(|(k, na, ch)| json!({"id": k.id, "ed25519": k.public().to_b64(), "notAfter": na, "channels": ch})).collect::<Vec<_>>(),
            "revoked": revoked,
        });
        root.sign_doc(&mut d).unwrap();
        serde_json::to_vec(&d).unwrap()
    }

    fn keys_doc(
        root: &SecretKey,
        serial: u64,
        entries: &[(&SecretKey, &str)],
        revoked: &[&str],
    ) -> Vec<u8> {
        let e: Vec<(&SecretKey, &str, &[&str])> = entries
            .iter()
            .map(|(k, na)| (*k, *na, &["preview"][..]))
            .collect();
        keys_doc_ch(root, serial, &e, revoked)
    }

    const P: Channel = Channel::Preview;

    #[test]
    fn listed_key_is_trusted_until_the_end_of_its_day() {
        let root = SecretKey::generate_test("root-test").unwrap();
        let rel = SecretKey::generate_test("rel-test-2027").unwrap();
        let b = keys_doc(&root, 1, &[(&rel, "2028-06-30")], &[]);
        let t = verify_keys(&b, &[root.public()], 0, CLOCK).unwrap();
        let last = time::parse_rfc3339("2028-06-30T23:59:59Z").unwrap();
        assert_eq!(
            t.key_for("rel-test-2027", P, last).unwrap().id,
            "rel-test-2027"
        );
        assert!(
            matches!(t.key_for("rel-test-2027", P, last + 1), Err(UpdateError::BadSignature(m)) if m.contains("expired"))
        );
        assert!(matches!(
            t.key_for("rel-test-other", P, last),
            Err(UpdateError::BadSignature(_))
        ));
    }

    #[test]
    fn revoked_key_is_refused_even_if_listed() {
        let root = SecretKey::generate_test("root-test").unwrap();
        let rel = SecretKey::generate_test("rel-test").unwrap();
        let b = keys_doc(&root, 2, &[(&rel, "2099-12-31")], &["rel-test"]);
        let t = verify_keys(&b, &[root.public()], 0, CLOCK).unwrap();
        assert!(
            matches!(t.key_for("rel-test", P, 0), Err(UpdateError::BadSignature(m)) if m.contains("revoked"))
        );
    }

    #[test]
    fn keys_json_needs_a_root_signature() {
        let root = SecretKey::generate_test("root-test").unwrap();
        let rel = SecretKey::generate_test("rel-test").unwrap();
        // Signed by the release key itself: refused.
        let b = keys_doc(&rel, 1, &[(&rel, "2099-12-31")], &[]);
        assert!(matches!(
            verify_keys(&b, &[root.public()], 0, CLOCK),
            Err(UpdateError::BadSignature(_))
        ));
        // Signed by a key that claims the root's id: refused.
        let fake_root = SecretKey::test_from_seed("root-test", [7; 32]);
        let b = keys_doc(&fake_root, 1, &[(&rel, "2099-12-31")], &[]);
        assert!(matches!(
            verify_keys(&b, &[root.public()], 0, CLOCK),
            Err(UpdateError::BadSignature(_))
        ));
        // Tampered after signing (a revoked key dropped from the list): refused.
        let b = keys_doc(&root, 1, &[(&rel, "2099-12-31")], &["rel-test"]);
        let t = String::from_utf8(b)
            .unwrap()
            .replace(r#""revoked":["rel-test"]"#, r#""revoked":[]"#);
        assert!(matches!(
            verify_keys(t.as_bytes(), &[root.public()], 0, CLOCK),
            Err(UpdateError::BadSignature(_))
        ));
    }

    #[test]
    fn older_serial_is_a_replay() {
        let root = SecretKey::generate_test("root-test").unwrap();
        let rel = SecretKey::generate_test("rel-test").unwrap();
        let b = keys_doc(&root, 3, &[(&rel, "2099-12-31")], &[]);
        assert!(matches!(
            verify_keys(&b, &[root.public()], 4, CLOCK),
            Err(UpdateError::Stale(_))
        ));
        assert!(verify_keys(&b, &[root.public()], 3, CLOCK).is_ok());
    }

    #[test]
    fn root_ids_cannot_be_release_keys() {
        let root = SecretKey::generate_test("root-test").unwrap();
        let b = keys_doc(&root, 1, &[(&root, "2099-12-31")], &[]);
        assert!(matches!(
            verify_keys(&b, &[root.public()], 0, CLOCK),
            Err(UpdateError::BadFeed(_))
        ));
    }

    #[test]
    fn a_second_root_works_for_root_rotation() {
        let old = SecretKey::generate_test("root-test-a").unwrap();
        let new = SecretKey::generate_test("root-test-b").unwrap();
        let rel = SecretKey::generate_test("rel-test").unwrap();
        let b = keys_doc(&new, 1, &[(&rel, "2099-12-31")], &[]);
        assert!(verify_keys(&b, &[old.public(), new.public()], 0, CLOCK).is_ok());
    }

    #[test]
    fn clock_constant_is_the_documents_date() {
        assert_eq!(time::parse_rfc3339("2027-01-01T00:00:00Z"), Some(CLOCK));
    }

    /// plan/13 decision 44: a key signs only the channels the root bound it to.
    #[test]
    fn keys_are_bound_to_their_channels() {
        let root = SecretKey::generate_test("root-test").unwrap();
        let stable = SecretKey::generate_test("rel-test-stable").unwrap();
        let preview = SecretKey::generate_test("rel-test-preview").unwrap();
        let b = keys_doc_ch(
            &root,
            1,
            &[
                (&stable, "2099-12-31", &["stable"]),
                (&preview, "2099-12-31", &["preview", "nightly"]),
            ],
            &[],
        );
        let t = verify_keys(&b, &[root.public()], 0, CLOCK).unwrap();
        assert!(t.key_for("rel-test-stable", Channel::Stable, CLOCK).is_ok());
        assert!(
            t.key_for("rel-test-preview", Channel::Preview, CLOCK)
                .is_ok()
        );
        assert!(
            t.key_for("rel-test-preview", Channel::Nightly, CLOCK)
                .is_ok()
        );
        for (id, ch) in [
            ("rel-test-preview", Channel::Stable),
            ("rel-test-stable", Channel::Preview),
            ("rel-test-stable", Channel::Nightly),
        ] {
            assert!(
                matches!(t.key_for(id, ch, CLOCK), Err(UpdateError::BadSignature(m)) if m.contains("may not sign")),
                "{id} {ch}"
            );
        }
    }

    #[test]
    fn a_key_list_without_a_clean_channel_binding_is_refused() {
        let root = SecretKey::generate_test("root-test").unwrap();
        let k = SecretKey::generate_test("rel-test").unwrap();
        for ch in [
            &[][..],
            &["stable", "preview"][..],
            &["stable", "nightly"][..],
            &["preview", "preview"][..],
        ] {
            let b = keys_doc_ch(&root, 1, &[(&k, "2099-12-31", ch)], &[]);
            assert!(
                matches!(
                    verify_keys(&b, &[root.public()], 0, CLOCK),
                    Err(UpdateError::BadFeed(_))
                ),
                "{ch:?}"
            );
        }
        // No `channels` member at all: refused, never "every channel".
        let mut d = json!({
            "v": 1, "serial": 1, "generated": "2027-01-01T00:00:00Z",
            "expires": "2028-01-01T00:00:00Z",
            "keys": [{"id": k.id, "ed25519": k.public().to_b64(), "notAfter": "2099-12-31"}],
            "revoked": [],
        });
        root.sign_doc(&mut d).unwrap();
        let b = serde_json::to_vec(&d).unwrap();
        assert!(matches!(
            verify_keys(&b, &[root.public()], 0, CLOCK),
            Err(UpdateError::BadFeed(_))
        ));
    }

    #[test]
    fn duplicate_key_ids_are_refused() {
        let root = SecretKey::generate_test("root-test").unwrap();
        let a = SecretKey::generate_test("rel-test").unwrap();
        let b = SecretKey::test_from_seed("rel-test", [9; 32]);
        let doc = keys_doc(&root, 1, &[(&a, "2099-12-31"), (&b, "2099-12-31")], &[]);
        assert!(
            matches!(verify_keys(&doc, &[root.public()], 0, CLOCK), Err(UpdateError::BadFeed(m)) if m.contains("twice"))
        );
    }

    #[test]
    fn keys_json_dated_past_the_clock_skew_is_refused() {
        let root = SecretKey::generate_test("root-test").unwrap();
        let k = SecretKey::generate_test("rel-test").unwrap();
        let b = keys_doc(&root, 1, &[(&k, "2099-12-31")], &[]);
        // Made 2027-01-01T00:00:00Z: fine with the clock up to a day slow, refused beyond.
        assert!(verify_keys(&b, &[root.public()], 0, CLOCK - time::CLOCK_SKEW).is_ok());
        assert!(matches!(
            verify_keys(&b, &[root.public()], 0, CLOCK - time::CLOCK_SKEW - 1),
            Err(UpdateError::BadFeed(m)) if m.contains("clock")
        ));
    }

    fn with(f: impl FnOnce(&mut serde_json::Value), root: &SecretKey, k: &SecretKey) -> Vec<u8> {
        let mut d = json!({
            "v": 1, "serial": 1, "generated": "2027-01-01T00:00:00Z",
            "expires": "2028-01-01T00:00:00Z",
            "keys": [{"id": k.id, "ed25519": k.public().to_b64(), "notAfter": "2099-12-31", "channels": ["preview"]}],
            "revoked": [],
        });
        f(&mut d);
        root.sign_doc(&mut d).unwrap();
        serde_json::to_vec(&d).unwrap()
    }

    /// Review round 2, B7 (a): `keys.json` has its own validity, at most 400 days, and an
    /// expired list is refused with the same skew rule as a feed.
    #[test]
    fn keys_json_expires_and_its_validity_is_bounded() {
        let root = SecretKey::generate_test("root-test").unwrap();
        let k = SecretKey::generate_test("rel-test").unwrap();
        let r = [root.public()];
        let b = with(|_| {}, &root, &k);
        let exp = time::parse_rfc3339("2028-01-01T00:00:00Z").unwrap();
        assert!(verify_keys(&b, &r, 0, exp + time::CLOCK_SKEW).is_ok());
        assert!(matches!(
            verify_keys(&b, &r, 0, exp + time::CLOCK_SKEW + 1),
            Err(UpdateError::Expired(m)) if m.contains("keys.json serial 1 expired")
        ));
        let g = CLOCK;
        for (expires, ok) in [
            (g + time::KEYS_VALIDITY, true),
            (g + time::KEYS_VALIDITY + 1, false),
            (g, false),
            (g - 1, false),
        ] {
            let b = with(
                |d| d["expires"] = time::format_rfc3339(expires).into(),
                &root,
                &k,
            );
            assert_eq!(
                verify_keys(&b, &r, 0, CLOCK).is_ok(),
                ok,
                "{}",
                time::format_rfc3339(expires)
            );
        }
        for bad in [json!(null), json!("2028-01-01"), json!(1)] {
            let b = with(|d| d["expires"] = bad.clone(), &root, &k);
            assert!(
                matches!(verify_keys(&b, &r, 0, CLOCK), Err(UpdateError::BadFeed(_))),
                "{bad}"
            );
        }
        let b = with(
            |d| {
                d.as_object_mut().unwrap().remove("expires");
            },
            &root,
            &k,
        );
        assert!(matches!(
            verify_keys(&b, &r, 0, CLOCK),
            Err(UpdateError::BadFeed(_))
        ));
    }

    /// Review round 2: one public key under two ids (or a root key under a release id) is
    /// refused, so a channel binding or a revocation cannot be listed around.
    #[test]
    fn a_public_key_is_listed_once() {
        let root = SecretKey::generate_test("root-test").unwrap();
        let a = SecretKey::test_from_seed("rel-test-stable", [3; 32]);
        let b = SecretKey::test_from_seed("rel-test-preview", [3; 32]);
        let doc = keys_doc_ch(
            &root,
            1,
            &[
                (&a, "2099-12-31", &["stable"]),
                (&b, "2099-12-31", &["preview", "nightly"]),
            ],
            &[],
        );
        assert!(
            matches!(verify_keys(&doc, &[root.public()], 0, CLOCK), Err(UpdateError::BadFeed(m)) if m.contains("another id"))
        );
        let root = SecretKey::test_from_seed("root-test", [5; 32]);
        let as_rel = SecretKey::test_from_seed("rel-test", [5; 32]);
        let doc = keys_doc(&root, 1, &[(&as_rel, "2099-12-31")], &[]);
        assert!(
            matches!(verify_keys(&doc, &[root.public()], 0, CLOCK), Err(UpdateError::BadFeed(m)) if m.contains("root public key"))
        );
    }

    /// Review round 2, B7 (b): the build-time floor. Unset it is 1; the release tooling sets
    /// `FAUSTIAN_MIN_KEYS_SERIAL`, and a bad value stops the build (a const panic).
    #[test]
    fn the_built_in_serial_floor() {
        const { assert!(MIN_KEYS_SERIAL >= 1) };
        if option_env!("FAUSTIAN_MIN_KEYS_SERIAL").is_none() {
            assert_eq!(MIN_KEYS_SERIAL, 1);
        }
        assert_eq!(parse_serial(None), 1);
        assert_eq!(parse_serial(Some("7")), 7);
        assert_eq!(parse_serial(Some("18446744073709551615")), u64::MAX);
        for bad in ["", "0", "-1", " 7", "7a", "18446744073709551616"] {
            assert!(
                std::panic::catch_unwind(|| parse_serial(Some(bad))).is_err(),
                "{bad:?}"
            );
        }
    }
}
