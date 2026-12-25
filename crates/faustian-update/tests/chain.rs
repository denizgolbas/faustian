#![cfg(feature = "net")]
//! REL-1.4 (client side): the feed is trusted only through the `keys.json` chain.
//! Expired, revoked, unknown and root-signed feeds are refused; old feeds are replays.

mod common;

use common::*;
use faustian_update::UpdateError;
use faustian_update::feed::{Channel, Expect, Floor, Target, UrlPolicy, verify_feed};
use faustian_update::keys::verify_keys;
use faustian_update::sign::SecretKey;
use faustian_update::time::{CLOCK_SKEW, FEED_VALIDITY, format_rfc3339, parse_rfc3339};
use serde_json::json;

const NOW: &str = "2027-06-01T00:00:00Z";

fn now() -> i64 {
    parse_rfc3339(NOW).unwrap()
}

/// When this file's `keys.json` are made: before every clock these tests use.
const MADE: &str = "2027-05-01T00:00:00Z";

fn made() -> i64 {
    parse_rfc3339(MADE).unwrap()
}

// This file runs on a fixed clock, so its key lists are made on a fixed day (these shadow the
// real-clock helpers of `common`).
fn keys() -> Keys {
    keys_at(made())
}

fn keys_json_ch(
    root: &SecretKey,
    serial: u64,
    entries: &[(&SecretKey, &str, &[&str])],
    revoked: &[&str],
) -> Vec<u8> {
    keys_json_at(made(), root, serial, entries, revoked)
}

fn keys_json(
    root: &SecretKey,
    serial: u64,
    entries: &[(&SecretKey, &str)],
    revoked: &[&str],
) -> Vec<u8> {
    keys_json_ch(root, serial, &preview_keys(entries), revoked)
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
        floor: None,
        now: now(),
        urls: UrlPolicy::default(),
        keys,
        allow_expired: false,
    }
}

#[test]
fn good_chain_is_accepted() {
    let k = keys();
    let t = verify_keys(&k.keys_json, &[k.root.public()], 0, now()).unwrap();
    let f = verify_feed(&signed(a_feed(NOW), &k.rel), expect(&t)).unwrap();
    assert_eq!(f.releases[0].version.to_string(), "3.0.0-beta.8");
}

#[test]
fn bad_signature_is_refused() {
    let k = keys();
    let t = verify_keys(&k.keys_json, &[k.root.public()], 0, now()).unwrap();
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
    let t = verify_keys(&kj, &[root.public()], 0, now()).unwrap();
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
    let t = verify_keys(&kj, &[root.public()], 1, now()).unwrap();
    let e = verify_feed(&signed(a_feed(NOW), &old), expect(&t)).unwrap_err();
    assert!(
        matches!(&e, UpdateError::BadSignature(m) if m.contains("revoked")),
        "{e}"
    );
    assert!(verify_feed(&signed(a_feed(NOW), &new), expect(&t)).is_ok());
    // A replay of the old keys.json (serial 1) after seeing serial 2 is refused.
    let old_kj = keys_json(&root, 1, &[(&old, "2099-12-31")], &[]);
    assert!(matches!(
        verify_keys(&old_kj, &[root.public()], t.serial, now()),
        Err(UpdateError::Stale(_))
    ));
}

#[test]
fn feeds_signed_by_the_root_or_an_unlisted_key_are_refused() {
    let k = keys();
    let t = verify_keys(&k.keys_json, &[k.root.public()], 0, now()).unwrap();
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
    let t = verify_keys(&k.keys_json, &[k.root.public()], 0, now()).unwrap();
    let mut ex = expect(&t);
    ex.floor = Some(Floor {
        seq: 1,
        generated: parse_rfc3339("2027-05-20T00:00:00Z").unwrap(),
    });
    let e = verify_feed(&signed(a_feed("2027-05-19T00:00:00Z"), &k.rel), ex).unwrap_err();
    assert!(matches!(e, UpdateError::Stale(_)));
    // The boundary, to the second: the floor itself is accepted (the same feed again), one
    // second before it is a replay.
    let e = verify_feed(&signed(a_feed("2027-05-19T23:59:59Z"), &k.rel), ex).unwrap_err();
    assert!(matches!(e, UpdateError::Stale(_)));
    assert!(verify_feed(&signed(a_feed("2027-05-20T00:00:00Z"), &k.rel), ex).is_ok());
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
    let t = verify_keys(&k.keys_json, &[k.root.public()], 0, now()).unwrap();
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
    let t = verify_keys(&k.keys_json, &[k.root.public()], 0, now()).unwrap();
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
    let t = verify_keys(&k.keys_json, &[k.root.public()], 0, now()).unwrap();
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

/// plan/13 decision 44, both directions: the stable key cannot sign a preview feed and the
/// preview key cannot sign a stable one, even though both are listed and valid.
#[test]
fn a_key_signs_only_the_channels_keys_json_binds_it_to() {
    let root = SecretKey::generate_test("root-test").unwrap();
    let stable = SecretKey::generate_test("rel-test-stable").unwrap();
    let preview = SecretKey::generate_test("rel-test-preview").unwrap();
    let kj = keys_json_ch(
        &root,
        1,
        &[
            (&stable, "2099-12-31", &["stable"]),
            (&preview, "2099-12-31", &["preview", "nightly"]),
        ],
        &[],
    );
    let t = verify_keys(&kj, &[root.public()], 0, now()).unwrap();
    let for_channel = |c: Channel| {
        let mut f = a_feed(NOW);
        f.channel = c;
        let mut ex = expect(&t);
        ex.channel = c;
        (f, ex)
    };
    let (f, ex) = for_channel(Channel::Stable);
    assert!(verify_feed(&signed(f.clone(), &stable), ex).is_ok());
    let e = verify_feed(&signed(f, &preview), ex).unwrap_err();
    assert!(
        matches!(&e, UpdateError::BadSignature(m) if m.contains("may not sign the stable feed")),
        "{e}"
    );
    let (f, ex) = for_channel(Channel::Preview);
    assert!(verify_feed(&signed(f.clone(), &preview), ex).is_ok());
    let e = verify_feed(&signed(f, &stable), ex).unwrap_err();
    assert!(
        matches!(&e, UpdateError::BadSignature(m) if m.contains("may not sign the preview feed")),
        "{e}"
    );
    let (f, ex) = for_channel(Channel::Nightly);
    assert!(verify_feed(&signed(f.clone(), &preview), ex).is_ok());
    assert!(verify_feed(&signed(f, &stable), ex).is_err());
}

/// plan/13 decision 39: `seq` only grows.
#[test]
fn a_lower_seq_is_a_replay() {
    let k = keys();
    let t = verify_keys(&k.keys_json, &[k.root.public()], 0, now()).unwrap();
    let mut ex = expect(&t);
    ex.floor = Some(Floor {
        seq: 5,
        generated: parse_rfc3339("2027-05-20T00:00:00Z").unwrap(),
    });
    let mut f = a_feed(NOW);
    f.seq = 4;
    let e = verify_feed(&signed(f.clone(), &k.rel), ex).unwrap_err();
    assert!(
        matches!(&e, UpdateError::Stale(m) if m.contains("seq")),
        "{e}"
    );
    f.seq = 5;
    assert!(verify_feed(&signed(f.clone(), &k.rel), ex).is_ok());
    f.seq = 0;
    assert!(matches!(
        verify_feed(&signed(f, &k.rel), expect(&t)),
        Err(UpdateError::BadFeed(_))
    ));
}

/// plan/13 decision 39: 30 days of validity, enforced with no saved floor, with the clock-skew
/// rule at the edge.
#[test]
fn an_expired_feed_is_refused_even_on_a_first_check() {
    let k = keys();
    let t = verify_keys(&k.keys_json, &[k.root.public()], 0, now()).unwrap();
    let made = "2027-04-01T00:00:00Z";
    let expires = parse_rfc3339(made).unwrap() + FEED_VALIDITY;
    let b = signed(a_feed(made), &k.rel);
    let at = |clock: i64| {
        let mut ex = expect(&t);
        ex.now = clock;
        verify_feed(&b, ex)
    };
    assert!(at(expires).is_ok());
    assert!(at(expires + CLOCK_SKEW).is_ok());
    let e = at(expires + CLOCK_SKEW + 1).unwrap_err();
    assert!(
        matches!(&e, UpdateError::Expired(m) if m.contains("no update")),
        "{e}"
    );
    assert_eq!((e.code(), e.exit()), ("expired", 1));
    // The publisher may re-sign an authentic expired feed; clients never set this.
    let mut ex = expect(&t);
    ex.now = expires + CLOCK_SKEW + 1;
    ex.allow_expired = true;
    assert!(verify_feed(&b, ex).is_ok());
}

#[test]
fn validity_must_be_after_generated_and_at_most_30_days() {
    let k = keys();
    let t = verify_keys(&k.keys_json, &[k.root.public()], 0, now()).unwrap();
    let mut f = a_feed(NOW);
    f.expires = format_rfc3339(now() + FEED_VALIDITY + 1);
    assert!(matches!(
        verify_feed(&signed(f.clone(), &k.rel), expect(&t)),
        Err(UpdateError::BadFeed(_))
    ));
    f.expires = NOW.into();
    assert!(matches!(
        verify_feed(&signed(f.clone(), &k.rel), expect(&t)),
        Err(UpdateError::BadFeed(_))
    ));
    f.expires = format_rfc3339(now() + 7 * 86_400);
    assert!(verify_feed(&signed(f, &k.rel), expect(&t)).is_ok());
}

/// A `generated` past the clock-skew rule is refused, so it can never become the floor.
#[test]
fn a_feed_dated_in_the_future_is_refused() {
    let k = keys();
    let t = verify_keys(&k.keys_json, &[k.root.public()], 0, now()).unwrap();
    let ok = format_rfc3339(now() + CLOCK_SKEW);
    assert!(verify_feed(&signed(a_feed(&ok), &k.rel), expect(&t)).is_ok());
    let late = format_rfc3339(now() + CLOCK_SKEW + 1);
    let e = verify_feed(&signed(a_feed(&late), &k.rel), expect(&t)).unwrap_err();
    assert!(
        matches!(&e, UpdateError::BadFeed(m) if m.contains("clock")),
        "{e}"
    );
    let e = verify_feed(&signed(a_feed("2090-01-01T00:00:00Z"), &k.rel), expect(&t)).unwrap_err();
    assert!(matches!(e, UpdateError::BadFeed(_)));
}

/// "Now" for a key's expiry is the latest of the clock, `keys.json`'s `generated` and the
/// feed's `generated`: a slow clock does not keep an expired key alive.
#[test]
fn keys_json_generated_moves_now_forward_for_key_expiry() {
    let root = SecretKey::generate_test("root-test").unwrap();
    let rel = SecretKey::generate_test("rel-test-old").unwrap();
    let mut d = json!({
        "v": 1, "serial": 1, "generated": "2027-06-01T06:00:00Z",
        "expires": "2028-06-01T06:00:00Z",
        "keys": [{"id": rel.id, "ed25519": rel.public().to_b64(), "notAfter": "2027-05-31", "channels": ["preview"]}],
        "revoked": [],
    });
    root.sign_doc(&mut d).unwrap();
    let kj = serde_json::to_vec(&d).unwrap();
    let clock = parse_rfc3339("2027-05-31T12:00:00Z").unwrap();
    let t = verify_keys(&kj, &[root.public()], 0, clock).unwrap();
    let mut ex = expect(&t);
    ex.now = clock;
    let e = verify_feed(&signed(a_feed("2027-05-31T00:00:00Z"), &rel), ex).unwrap_err();
    assert!(
        matches!(&e, UpdateError::BadSignature(m) if m.contains("expired")),
        "{e}"
    );
}

/// The per-file manifest is pinned by size and sha256 like every other payload.
#[test]
fn the_files_manifest_must_be_pinned() {
    let k = keys();
    let t = verify_keys(&k.keys_json, &[k.root.public()], 0, now()).unwrap();
    let mut f = a_feed(NOW);
    let a = f.releases[0].targets.get_mut(&Target::LinuxX64).unwrap();
    a.files = Some(faustian_update::feed::Pinned {
        url: "https://example.invalid/files.json".into(),
        size: 10,
        sha256: sha(b"manifest"),
    });
    assert!(verify_feed(&signed(f.clone(), &k.rel), expect(&t)).is_ok());
    for (size, hash) in [
        (0, sha(b"manifest")),
        (10, "zz".repeat(32)),
        (10, String::new()),
    ] {
        let a = f.releases[0].targets.get_mut(&Target::LinuxX64).unwrap();
        a.files = Some(faustian_update::feed::Pinned {
            url: "https://example.invalid/files.json".into(),
            size,
            sha256: hash,
        });
        assert!(matches!(
            verify_feed(&signed(f.clone(), &k.rel), expect(&t)),
            Err(UpdateError::BadFeed(_))
        ));
    }
}

#[test]
fn loopback_http_means_loopback_only() {
    let p = UrlPolicy {
        allow_loopback_http: true,
    };
    for ok in [
        "http://127.0.0.1:8080/a",
        "http://localhost/a",
        "http://[::1]:9/a",
        "https://example.invalid/a",
    ] {
        assert!(p.check(ok).is_ok(), "{ok}");
    }
    for bad in [
        "http://127.0.0.1:80@example.invalid/x",
        "http://localhost@example.invalid/x",
        "http://user:pw@127.0.0.1/x",
        "http://127.0.0.1.example.invalid/x",
        "http://example.invalid/x",
        "ftp://127.0.0.1/x",
        "https:///x",
    ] {
        assert!(p.check(bad).is_err(), "{bad}");
    }
    assert!(UrlPolicy::default().check("http://127.0.0.1/x").is_err());
}

/// Review round 2: the feed's expiry also takes "now" from `keys.json`. A clock set back
/// before the feed's end does not revive it once a newer `keys.json` was made after that end.
#[test]
fn keys_json_generated_moves_now_forward_for_feed_expiry() {
    let root = SecretKey::generate_test("root-test").unwrap();
    let rel = SecretKey::generate_test("rel-test").unwrap();
    // The feed: made 2027-04-01, valid to 2027-05-01 (+ a day of skew).
    let f = signed(a_feed("2027-04-01T00:00:00Z"), &rel);
    let clock = parse_rfc3339("2027-04-15T00:00:00Z").unwrap();
    // keys.json made a day after the clock (inside the skew rule): the feed is still valid.
    let at = |made: &str| {
        let kj = keys_json_at(
            parse_rfc3339(made).unwrap(),
            &root,
            1,
            &preview_keys(&[(&rel, "2099-12-31")]),
            &[],
        );
        verify_keys(&kj, &[root.public()], 0, clock).unwrap()
    };
    let t = at("2027-04-16T00:00:00Z");
    let mut ex = expect(&t);
    ex.now = clock;
    assert!(verify_feed(&f, ex).is_ok());
    // A keys.json made after the feed's end plus the skew: the slow clock is not believed.
    // (verify_keys allows such a list only within the skew of the clock, so this needs the
    // list from a later check; the TrustedKeys carry its `generated` forward.)
    let late_clock = parse_rfc3339("2027-05-02T00:00:01Z").unwrap();
    let kj = keys_json_at(
        late_clock,
        &root,
        2,
        &preview_keys(&[(&rel, "2099-12-31")]),
        &[],
    );
    let t = verify_keys(&kj, &[root.public()], 0, late_clock).unwrap();
    let mut ex = expect(&t);
    ex.now = clock;
    assert!(
        matches!(verify_feed(&f, ex), Err(UpdateError::Expired(_))),
        "a clock set back must not revive the feed"
    );
    // With the clock alone (the same list dated before the end) the feed would pass: the
    // refusal above comes from keys.json's `generated`.
    let t = at("2027-04-14T00:00:00Z");
    let mut ex = expect(&t);
    ex.now = clock;
    assert!(verify_feed(&f, ex).is_ok());
}
