#![cfg(feature = "net")]
//! Life after a release key is revoked or expires (review round 2, B6 and B7), played against
//! a client that keeps its state between checks. Fixed clocks, test keys made at run time, no
//! network: `Client::check_bytes` is the same path `check` takes after its two GETs.

mod common;

use std::path::Path;

use common::*;
use faustian_update::UpdateError;
use faustian_update::client::{CheckLimits, Client};
use faustian_update::feed::{Channel, Target, UrlPolicy};
use faustian_update::install::InstallKind;
use faustian_update::sign::SecretKey;
use faustian_update::state::RunDir;
use faustian_update::time::{format_rfc3339, parse_rfc3339};
use semver::Version;

const DAY: i64 = 86_400;

fn t(s: &str) -> i64 {
    parse_rfc3339(s).unwrap()
}

fn client(run: &Path, root: &SecretKey, min_keys_serial: u64) -> Client {
    Client {
        roots: vec![root.public()],
        min_keys_serial,
        base: "https://example.invalid".into(),
        run: RunDir::new(run),
        urls: UrlPolicy::default(),
        kind: InstallKind::LinuxTar {
            root: "/opt/faustian".into(),
        },
        installed: Version::parse("3.0.0").unwrap(),
        target: Target::LinuxX64,
        build_channel: Channel::Preview,
        limits: CheckLimits::default(),
    }
}

/// A preview feed with one release, `seq`, made at `generated`, valid 30 days.
fn feed_at(seq: u64, generated: i64, version: &str, key: &SecretKey) -> Vec<u8> {
    let mut f = feed(
        Channel::Preview,
        &format_rfc3339(generated),
        vec![release(
            version,
            &[(
                Target::LinuxX64,
                artifact("https://example.invalid/a.tar.zst", b"payload"),
            )],
        )],
    );
    f.seq = seq;
    signed(f, key)
}

fn list(
    made: i64,
    root: &SecretKey,
    serial: u64,
    keys: &[(&SecretKey, &str)],
    revoked: &[&str],
) -> Vec<u8> {
    keys_json_at(made, root, serial, &preview_keys(keys), revoked)
}

/// B6, "key stolen": the thief publishes `seq = u64::MAX`; the root revokes the key; the new
/// key's feed at seq 1 is accepted; every feed of the stolen key is refused from then on.
#[test]
fn a_stolen_key_cannot_strand_a_channel() {
    let run = tmp("rev-stolen");
    let root = SecretKey::generate_test("root-test").unwrap();
    let stolen = SecretKey::generate_test("rel-test-stolen").unwrap();
    let fresh = SecretKey::generate_test("rel-test-fresh").unwrap();
    let now = t("2027-06-10T12:00:00Z");
    let kj1 = list(now - 30 * DAY, &root, 1, &[(&stolen, "2099-12-31")], &[]);
    let c = client(&run, &root, 1);

    // The honest history, then the thief's feed: same release, seq at the top.
    c.check_bytes(&kj1, &feed_at(57, now - DAY, "3.0.1", &stolen), None, now)
        .unwrap();
    c.check_bytes(
        &kj1,
        &feed_at(u64::MAX, now, "3.0.1", &stolen),
        None,
        now + 60,
    )
    .unwrap();
    let mut st = c.run.load().unwrap();
    assert_eq!(st.floor(Channel::Preview).unwrap().seq, u64::MAX);
    assert_eq!(
        st.feeds[&Channel::Preview].key.as_deref(),
        Some("rel-test-stolen")
    );
    // A version this install marked bad: an app-version floor, which never resets.
    st.bad.insert(Version::parse("3.0.1").unwrap());
    c.run.save(&st).unwrap();

    // The root revokes the stolen key and lists a new one (serial 2).
    let later = now + 2 * DAY;
    let kj2 = list(
        now + DAY,
        &root,
        2,
        &[(&fresh, "2099-12-31")],
        &["rel-test-stolen"],
    );
    // The release is saved with the key list, even when the feed that comes with it fails.
    let e = c
        .check_bytes(
            &kj2,
            &feed_at(u64::MAX, later, "3.0.9", &stolen),
            None,
            later,
        )
        .unwrap_err();
    assert!(
        matches!(&e, UpdateError::BadSignature(m) if m.contains("revoked")),
        "{e}"
    );
    let st = c.run.load().unwrap();
    assert_eq!(st.keys_serial, 2);
    let seen = &st.feeds[&Channel::Preview];
    assert_eq!((seen.seq, seen.key.as_deref()), (0, None));
    // The `generated` floor stays: nothing older than the newest feed seen comes back.
    assert_eq!(seen.generated, format_rfc3339(now));

    // The new key's feed, started again at seq 1 (`xtask feed new`), is accepted.
    let ok = c
        .check_bytes(&kj2, &feed_at(1, later, "3.0.2", &fresh), None, later)
        .unwrap();
    assert_eq!(ok.feed.seq, 1);
    let st = c.run.load().unwrap();
    let seen = &st.feeds[&Channel::Preview];
    assert_eq!((seen.seq, seen.key.as_deref()), (1, Some("rel-test-fresh")));
    assert!(st.bad.contains(&Version::parse("3.0.1").unwrap()));

    // From now on the floor is the new key's: a lower seq is a replay again.
    c.check_bytes(
        &kj2,
        &feed_at(2, later + 60, "3.0.2", &fresh),
        None,
        later + 60,
    )
    .unwrap();
    let e = c
        .check_bytes(
            &kj2,
            &feed_at(1, later + 120, "3.0.2", &fresh),
            None,
            later + 120,
        )
        .unwrap_err();
    assert!(matches!(e, UpdateError::Stale(_)), "{e}");
    // A new-key feed older than the newest feed seen is a replay too.
    let e = c
        .check_bytes(
            &kj2,
            &feed_at(9, now - 3600, "3.0.2", &fresh),
            None,
            later + 180,
        )
        .unwrap_err();
    assert!(matches!(e, UpdateError::Stale(_)), "{e}");

    // The stolen key's feeds are refused, the old one and a fresh one alike.
    for f in [
        feed_at(u64::MAX, now, "3.0.1", &stolen),
        feed_at(u64::MAX, later + 240, "3.0.9", &stolen),
    ] {
        let e = c.check_bytes(&kj2, &f, None, later + 240).unwrap_err();
        assert!(
            matches!(&e, UpdateError::BadSignature(m) if m.contains("revoked")),
            "{e}"
        );
    }
    // And the list from before the revocation is a replay.
    let e = c
        .check_bytes(
            &kj1,
            &feed_at(u64::MAX, later + 300, "3.0.9", &stolen),
            None,
            later + 300,
        )
        .unwrap_err();
    assert!(
        matches!(&e, UpdateError::Stale(m) if m.contains("serial")),
        "{e}"
    );
    assert_eq!(
        c.run.load().unwrap().floor(Channel::Preview).unwrap().seq,
        2
    );
    let _ = std::fs::remove_dir_all(run);
}

/// B6, "rotation missed": the old key passes its `notAfter` before a new key signs; one new
/// key list lets the channel continue under the new key, from seq 1.
#[test]
fn a_missed_rotation_recovers_with_one_new_key_list() {
    let run = tmp("rev-rotation");
    let root = SecretKey::generate_test("root-test").unwrap();
    let old = SecretKey::generate_test("rel-test-2027").unwrap();
    let new = SecretKey::generate_test("rel-test-2028").unwrap();
    let kj1 = list(
        t("2027-01-01T00:00:00Z"),
        &root,
        1,
        &[(&old, "2027-06-30")],
        &[],
    );
    let c = client(&run, &root, 1);
    let june = t("2027-06-20T00:00:00Z");
    c.check_bytes(&kj1, &feed_at(40, june, "3.0.1", &old), None, june)
        .unwrap();

    // July: the old key ended on 06-30 and nobody rotated. Its feeds are refused.
    let july = t("2027-07-05T00:00:00Z");
    let e = c
        .check_bytes(&kj1, &feed_at(41, july, "3.0.2", &old), None, july)
        .unwrap_err();
    assert!(
        matches!(&e, UpdateError::BadSignature(m) if m.contains("expired")),
        "{e}"
    );
    // The old list does not know the new key either.
    let e = c
        .check_bytes(&kj1, &feed_at(1, july, "3.0.2", &new), None, july)
        .unwrap_err();
    assert!(matches!(e, UpdateError::BadSignature(_)), "{e}");
    // Under the old list the old key is no longer valid, so its seq floor was already let go.
    assert_eq!(
        c.run.load().unwrap().floor(Channel::Preview).unwrap().seq,
        0
    );

    // One new key list (serial 2) with the new key: the channel continues at seq 1.
    let kj2 = list(
        july,
        &root,
        2,
        &[(&old, "2027-06-30"), (&new, "2028-06-30")],
        &[],
    );
    let ok = c
        .check_bytes(&kj2, &feed_at(1, july + 60, "3.0.2", &new), None, july + 60)
        .unwrap();
    assert_eq!(ok.feed.seq, 1);
    let st = c.run.load().unwrap();
    assert_eq!(
        st.feeds[&Channel::Preview].key.as_deref(),
        Some("rel-test-2028")
    );
    assert_eq!(st.keys_serial, 2);
    let _ = std::fs::remove_dir_all(run);
}

/// A key still valid for its channel keeps its floor: a new key list alone releases nothing.
#[test]
fn a_new_key_list_keeps_the_floor_of_a_key_it_still_trusts() {
    let run = tmp("rev-keep");
    let root = SecretKey::generate_test("root-test").unwrap();
    let a = SecretKey::generate_test("rel-test-a").unwrap();
    let b = SecretKey::generate_test("rel-test-b").unwrap();
    let now = t("2027-06-10T12:00:00Z");
    let c = client(&run, &root, 1);
    let kj1 = list(now - DAY, &root, 1, &[(&a, "2099-12-31")], &[]);
    c.check_bytes(&kj1, &feed_at(30, now, "3.0.1", &a), None, now)
        .unwrap();
    let kj2 = list(
        now,
        &root,
        2,
        &[(&a, "2099-12-31"), (&b, "2099-12-31")],
        &[],
    );
    let e = c
        .check_bytes(&kj2, &feed_at(1, now + 60, "3.0.1", &b), None, now + 60)
        .unwrap_err();
    assert!(matches!(e, UpdateError::Stale(_)), "{e}");
    c.check_bytes(&kj2, &feed_at(31, now + 60, "3.0.1", &b), None, now + 60)
        .unwrap();
    let _ = std::fs::remove_dir_all(run);
}

/// B7: a fresh install in 2029 is handed the `keys.json` from before a revocation and a feed
/// the revoked key signs that day. Refused by the built-in serial floor, and, separately, by
/// the key list's own validity.
#[test]
fn a_fresh_install_refuses_a_key_list_from_before_a_revocation() {
    let root = SecretKey::generate_test("root-test").unwrap();
    let stolen = SecretKey::generate_test("rel-test-stolen").unwrap();
    let now = t("2029-03-01T00:00:00Z");
    let feed = feed_at(900, now, "3.9.9", &stolen);

    // (b) The list is still inside its validity (made 2028-11-01), but this build carries
    // MIN_KEYS_SERIAL = 2 (the release after the revocation raised it).
    let kj = list(
        t("2028-11-01T00:00:00Z"),
        &root,
        1,
        &[(&stolen, "2099-12-31")],
        &[],
    );
    let run = tmp("rev-fresh-floor");
    let e = client(&run, &root, 2)
        .check_bytes(&kj, &feed, None, now)
        .unwrap_err();
    assert!(
        matches!(&e, UpdateError::Stale(m) if m.contains("serial 1 is older than 2")),
        "{e}"
    );
    assert_eq!(c_state(&run).keys_serial, 0);
    // The same with the floor not raised is accepted: the floor is what refused it.
    let run2 = tmp("rev-fresh-floor-1");
    assert!(
        client(&run2, &root, 1)
            .check_bytes(&kj, &feed, None, now)
            .is_ok()
    );

    // (a) The list made in 2027 expired (made + 365 days, plus a day of skew) long before:
    // refused on its own, with the built-in floor at 1.
    let kj = list(
        t("2027-06-01T00:00:00Z"),
        &root,
        1,
        &[(&stolen, "2099-12-31")],
        &[],
    );
    let run3 = tmp("rev-fresh-expired");
    let e = client(&run3, &root, 1)
        .check_bytes(&kj, &feed, None, now)
        .unwrap_err();
    assert!(
        matches!(&e, UpdateError::Expired(m) if m.contains("keys.json serial 1 expired")),
        "{e}"
    );
    assert_eq!(e.code(), "expired");
    assert_eq!(c_state(&run3).keys_serial, 0);
    for d in [run, run2, run3] {
        let _ = std::fs::remove_dir_all(d);
    }
}

fn c_state(run: &Path) -> faustian_update::state::State {
    RunDir::new(run).load().unwrap()
}

/// The serial floor is saved as soon as `keys.json` verifies, even when the feed then fails.
#[test]
fn the_serial_floor_is_saved_even_when_the_feed_fails() {
    let run = tmp("rev-serial-early");
    let root = SecretKey::generate_test("root-test").unwrap();
    let rel = SecretKey::generate_test("rel-test").unwrap();
    let stranger = SecretKey::generate_test("rel-test-stranger").unwrap();
    let now = t("2027-06-10T12:00:00Z");
    let c = client(&run, &root, 1);
    let kj3 = list(now - DAY, &root, 3, &[(&rel, "2099-12-31")], &[]);
    let e = c
        .check_bytes(&kj3, &feed_at(1, now, "3.0.1", &stranger), None, now)
        .unwrap_err();
    assert!(matches!(e, UpdateError::BadSignature(_)), "{e}");
    assert_eq!(c.run.load().unwrap().keys_serial, 3);
    let kj2 = list(now - DAY, &root, 2, &[(&rel, "2099-12-31")], &[]);
    let e = c
        .check_bytes(&kj2, &feed_at(1, now, "3.0.1", &rel), None, now)
        .unwrap_err();
    assert!(
        matches!(&e, UpdateError::Stale(m) if m.contains("serial")),
        "{e}"
    );
    let _ = std::fs::remove_dir_all(run);
}
