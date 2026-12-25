//! `keys.json`: the offline root key's list of release keys (plan/08-deep §3.5, D6).
//!
//! ```text
//! root key (offline, owner only) ── signs keys.json {v:1, serial, generated,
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

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::UpdateError;
use crate::canon;
use crate::feed::Channel;
use crate::sign::{self, PublicKey, Sig};
use crate::time;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeysFile {
    /// 1.
    pub v: u32,
    /// Grows by at least one with every published `keys.json`.
    pub serial: u64,
    /// RFC 3339 UTC.
    pub generated: String,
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
}

/// Verify `keys.json` against the embedded root keys. Refuses a `serial` below `min_serial`
/// and a `generated` later than `clock` plus [`time::CLOCK_SKEW`].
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
    let mut keys = Vec::new();
    let mut seen = BTreeSet::new();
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
        keys.push(Trusted {
            key: PublicKey::from_b64(&e.id, &e.ed25519)?,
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
}
