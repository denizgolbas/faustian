#![cfg(feature = "net")]
//! REL-1.4 (client side): the feed is trusted only through the `keys.json` chain.
//! Expired, revoked, unknown and root-signed feeds are refused; old feeds are replays.

mod common;

use common::*;
use faustian_update::UpdateError;
use faustian_update::feed::{Channel, Expect, Target, UrlPolicy, verify_feed};
use faustian_update::keys::verify_keys;
use faustian_update::sign::SecretKey;
use faustian_update::time::parse_rfc3339;

const NOW: &str = "2027-06-01T00:00:00Z";

fn now() -> i64 {
    parse_rfc3339(NOW).unwrap()
}

fn a_feed(generated: &str) -> faustian_update::feed::Feed {
    feed(
        Channel::Preview,
        generated,
        vec![release(
            "3.0.0-beta.8",
            &[(
                Target::LinuxX64,
                artifact("https://example.invalid/a.tar.zst", b"payload"),
            )],
        )],
    )
}

fn expect<'a>(keys: &'a faustian_update::keys::TrustedKeys) -> Expect<'a> {
    Expect {
        channel: Channel::Preview,
        min_generated: None,
        now: now(),
        urls: UrlPolicy::default(),
        keys,
    }
}

#[test]
fn good_chain_is_accepted() {
    let k = keys();
    let t = verify_keys(&k.keys_json, &[k.root.public()], 0).unwrap();
    let f = verify_feed(&signed(a_feed(NOW), &k.rel), expect(&t)).unwrap();
    assert_eq!(f.releases[0].version.to_string(), "3.0.0-beta.8");
}

#[test]
fn bad_signature_is_refused() {
    let k = keys();
    let t = verify_keys(&k.keys_json, &[k.root.public()], 0).unwrap();
    let b = String::from_utf8(signed(a_feed(NOW), &k.rel)).unwrap();
    let tampered = b.replace("a.tar.zst", "b.tar.zst");
    assert!(matches!(
        verify_feed(tampered.as_bytes(), expect(&t)),
        Err(UpdateError::BadSignature(_))
    ));
    // Unsigned: refused, never "accepted without a signature".
    let mut v: serde_json::Value = serde_json::from_str(&b).unwrap();
    v.as_object_mut().unwrap().remove("sig");
    assert!(matches!(
        verify_feed(&serde_json::to_vec(&v).unwrap(), expect(&t)),
        Err(UpdateError::BadSignature(_))
    ));
}

#[test]
fn expired_key_is_refused_even_with_the_clock_set_back() {
    let root = SecretKey::generate_test("root-test").unwrap();
    let rel = SecretKey::generate_test("rel-test-2026").unwrap();
    let kj = keys_json(&root, 1, &[(&rel, "2027-05-31")], &[]);
    let t = verify_keys(&kj, &[root.public()], 0).unwrap();
    // The clock says 2027-06-01: expired.
    let e = verify_feed(&signed(a_feed("2027-05-30T00:00:00Z"), &rel), expect(&t)).unwrap_err();
    assert!(
        matches!(&e, UpdateError::BadSignature(m) if m.contains("expired")),
        "{e}"
    );
    // The clock set back to 2027-05-01, but the feed says it was made 2027-06-02: still expired.
    let mut ex = expect(&t);
    ex.now = parse_rfc3339("2027-05-01T00:00:00Z").unwrap();
    let e = verify_feed(&signed(a_feed("2027-06-02T00:00:00Z"), &rel), ex).unwrap_err();
    assert!(
        matches!(&e, UpdateError::BadSignature(m) if m.contains("expired")),
        "{e}"
    );
    // Within its days the key is fine.
    let mut ex = expect(&t);
    ex.now = parse_rfc3339("2027-05-31T23:00:00Z").unwrap();
    assert!(verify_feed(&signed(a_feed("2027-05-30T00:00:00Z"), &rel), ex).is_ok());
}

#[test]
fn revoked_key_is_refused() {
    let root = SecretKey::generate_test("root-test").unwrap();
    let old = SecretKey::generate_test("rel-test-2027").unwrap();
    let new = SecretKey::generate_test("rel-test-2027b").unwrap();
    // The compromise answer: keys.json without the old key, and the old key in `revoked`.
    let kj = keys_json(&root, 2, &[(&new, "2099-12-31")], &["rel-test-2027"]);
    let t = verify_keys(&kj, &[root.public()], 1).unwrap();
    let e = verify_feed(&signed(a_feed(NOW), &old), expect(&t)).unwrap_err();
    assert!(
        matches!(&e, UpdateError::BadSignature(m) if m.contains("revoked")),
        "{e}"
    );
    assert!(verify_feed(&signed(a_feed(NOW), &new), expect(&t)).is_ok());
    // A replay of the old keys.json (serial 1) after seeing serial 2 is refused.
    let old_kj = keys_json(&root, 1, &[(&old, "2099-12-31")], &[]);
    assert!(matches!(
        verify_keys(&old_kj, &[root.public()], t.serial),
        Err(UpdateError::Stale(_))
    ));
}

#[test]
fn feeds_signed_by_the_root_or_an_unlisted_key_are_refused() {
    let k = keys();
    let t = verify_keys(&k.keys_json, &[k.root.public()], 0).unwrap();
    assert!(matches!(
        verify_feed(&signed(a_feed(NOW), &k.root), expect(&t)),
        Err(UpdateError::BadSignature(_))
    ));
    let stranger = SecretKey::generate_test("rel-test-x").unwrap();
    assert!(matches!(
        verify_feed(&signed(a_feed(NOW), &stranger), expect(&t)),
        Err(UpdateError::BadSignature(_))
    ));
}

#[test]
fn an_older_feed_is_a_replay_and_the_channel_must_match() {
    let k = keys();
    let t = verify_keys(&k.keys_json, &[k.root.public()], 0).unwrap();
    let mut ex = expect(&t);
    ex.min_generated = parse_rfc3339("2027-05-02T00:00:00Z");
    let e = verify_feed(&signed(a_feed("2027-05-01T00:00:00Z"), &k.rel), ex).unwrap_err();
    assert!(matches!(e, UpdateError::Stale(_)));
    assert!(verify_feed(&signed(a_feed("2027-05-02T00:00:00Z"), &k.rel), ex).is_ok());
    let mut other = a_feed(NOW);
    other.channel = Channel::Stable;
    assert!(matches!(
        verify_feed(&signed(other, &k.rel), expect(&t)),
        Err(UpdateError::BadFeed(_))
    ));
}

#[test]
fn duplicate_keys_cannot_hide_behind_a_signature() {
    let k = keys();
    let t = verify_keys(&k.keys_json, &[k.root.public()], 0).unwrap();
    let b = String::from_utf8(signed(a_feed(NOW), &k.rel)).unwrap();
    // Add a second "channel" member: one reader would take the first, another the last.
    let dup = b.replacen(
        "\"channel\": \"preview\"",
        "\"channel\": \"preview\", \"channel\": \"stable\"",
        1,
    );
    assert_ne!(dup, b);
    assert!(matches!(
        verify_feed(dup.as_bytes(), expect(&t)),
        Err(UpdateError::BadFeed(_))
    ));
}

#[test]
fn urls_must_be_https_and_every_payload_is_pinned() {
    let k = keys();
    let t = verify_keys(&k.keys_json, &[k.root.public()], 0).unwrap();
    let mut f = a_feed(NOW);
    let a = f.releases[0].targets.get_mut(&Target::LinuxX64).unwrap();
    a.url = "http://example.invalid/a.tar.zst".into();
    assert!(matches!(
        verify_feed(&signed(f.clone(), &k.rel), expect(&t)),
        Err(UpdateError::BadFeed(_))
    ));
    // Loopback http only with the test policy.
    let a = f.releases[0].targets.get_mut(&Target::LinuxX64).unwrap();
    a.url = "http://127.0.0.1:9/a.tar.zst".into();
    assert!(verify_feed(&signed(f.clone(), &k.rel), expect(&t)).is_err());
    let mut ex = expect(&t);
    ex.urls.allow_loopback_http = true;
    assert!(verify_feed(&signed(f.clone(), &k.rel), ex).is_ok());
    // A delta must carry its own sha256 and size, and come from an older version.
    let a = f.releases[0].targets.get_mut(&Target::LinuxX64).unwrap();
    a.url = "https://example.invalid/a.tar.zst".into();
    let mut d = delta("3.0.0-beta.7", "https://example.invalid/d.tar", b"delta");
    d.sha256 = "zz".into();
    a.deltas = vec![d];
    assert!(matches!(
        verify_feed(&signed(f.clone(), &k.rel), expect(&t)),
        Err(UpdateError::BadFeed(_))
    ));
    let a = f.releases[0].targets.get_mut(&Target::LinuxX64).unwrap();
    a.deltas = vec![delta(
        "3.0.0-beta.9",
        "https://example.invalid/d.tar",
        b"delta",
    )];
    assert!(matches!(
        verify_feed(&signed(f, &k.rel), expect(&t)),
        Err(UpdateError::BadFeed(_))
    ));
}

#[test]
fn releases_must_be_newest_first_and_unique() {
    let k = keys();
    let t = verify_keys(&k.keys_json, &[k.root.public()], 0).unwrap();
    let a = artifact("https://example.invalid/a", b"x");
    let f = feed(
        Channel::Preview,
        NOW,
        vec![
            release("3.0.0-beta.7", &[(Target::LinuxX64, a.clone())]),
            release("3.0.0-beta.8", &[(Target::LinuxX64, a)]),
        ],
    );
    assert!(matches!(
        verify_feed(&signed(f, &k.rel), expect(&t)),
        Err(UpdateError::BadFeed(_))
    ));
}
