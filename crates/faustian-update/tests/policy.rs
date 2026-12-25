#![cfg(feature = "net")]
//! REL-1.5: channel moves, the rollout bucket, pulled versions, the major gate, `minFrom`,
//! pinned versions and downgrades. (Managed install kinds: `src/install.rs` tests and
//! `tests/cli.rs`.)

mod common;

use std::collections::BTreeSet;

use common::*;
use faustian_update::UpdateError;
use faustian_update::feed::{Channel, Feed, Release, Target};
use faustian_update::policy::{
    ChannelSetting, Consent, Context, Decision, Fetch, InstallId, Why, bucket, decide, in_rollout,
};
use semver::Version;
use sha2::{Digest, Sha256};

const T: Target = Target::DarwinArm64;

fn v(s: &str) -> Version {
    Version::parse(s).unwrap()
}

fn rel(ver: &str) -> Release {
    release(
        ver,
        &[(
            T,
            artifact(
                &format!("https://example.invalid/{ver}.zip"),
                ver.as_bytes(),
            ),
        )],
    )
}

fn ctx(installed: &str) -> Context {
    Context {
        installed: v(installed),
        target: T,
        install_id: InstallId([7; 16]),
        bad: BTreeSet::new(),
        pinned: None,
    }
}

fn f(channel: Channel, rels: Vec<Release>) -> Feed {
    feed(channel, "2027-01-01T00:00:00Z", rels)
}

fn offered(d: &Decision) -> Option<String> {
    match d {
        Decision::Offer(o) => Some(o.version().to_string()),
        _ => None,
    }
}

/// 100 000 ids, made from a counter (deterministic, spread like random ones).
fn ids(n: u32) -> impl Iterator<Item = InstallId> {
    (0..n).map(|i| {
        let d = Sha256::digest(i.to_be_bytes());
        InstallId(d[..16].try_into().unwrap())
    })
}

#[test]
fn rollout_bucket_is_ten_percent_plus_minus_one_over_100k_ids() {
    let ver = v("3.0.2");
    let n = ids(100_000).filter(|id| in_rollout(id, &ver, 0.1)).count();
    assert!(
        (9_000..=11_000).contains(&n),
        "{n} of 100000 in a 0.1 rollout"
    );
    // And at each published step.
    for (r, lo, hi) in [(0.5, 49_000, 51_000), (1.0, 100_000, 100_000), (0.0, 0, 0)] {
        let n = ids(100_000).filter(|id| in_rollout(id, &ver, r)).count();
        assert!((lo..=hi).contains(&n), "{n} at {r}");
    }
}

#[test]
fn rollout_bucket_is_stable_per_install_and_grows_monotonically() {
    let ver = v("3.0.2");
    for id in ids(1000) {
        let b = bucket(&id, &ver);
        assert_eq!(b, bucket(&id, &ver));
        assert!((0.0..1.0).contains(&b));
        // An install in at 10% stays in at 50% and 100%.
        if in_rollout(&id, &ver, 0.1) {
            assert!(in_rollout(&id, &ver, 0.5) && in_rollout(&id, &ver, 1.0));
        }
    }
    // A new version draws a new bucket: of 10 000 installs, about 1 000 are in the first 10 %
    // of 3.0.2 and 1 000 of 3.0.3. Independent draws put about 100 in both (sd ~9.5); a bucket
    // that ignored the version would put all 1 000 there. The bound is ~10 sd from each.
    let first: usize = ids(10_000)
        .filter(|id| in_rollout(id, &ver, 0.1) && in_rollout(id, &v("3.0.3"), 0.1))
        .count();
    assert!((40..200).contains(&first), "{first}");
}

#[test]
fn rollout_holds_back_an_install_outside_the_bucket() {
    let mut r = rel("3.0.2");
    r.rollout = 0.1;
    let feed = f(Channel::Stable, vec![r, rel("3.0.1")]);
    let (mut inside, mut outside) = (None, None);
    for id in ids(200) {
        if in_rollout(&id, &v("3.0.2"), 0.1) {
            inside.get_or_insert(id);
        } else {
            outside.get_or_insert(id);
        }
    }
    let mut c = ctx("3.0.0");
    c.install_id = inside.unwrap();
    assert_eq!(
        offered(&decide(&feed, &c).unwrap()).as_deref(),
        Some("3.0.2")
    );
    c.install_id = outside.unwrap();
    // Outside: the previous release (fully rolled out) is still offered.
    assert_eq!(
        offered(&decide(&feed, &c).unwrap()).as_deref(),
        Some("3.0.1")
    );
    c.installed = v("3.0.1");
    assert!(
        matches!(decide(&feed, &c).unwrap(), Decision::UpToDate { held_back: Some(h), .. } if h == v("3.0.2"))
    );
}

#[test]
fn channel_setting_auto_follows_the_build() {
    assert_eq!(
        ChannelSetting::Auto.effective(Channel::Preview),
        Channel::Preview
    );
    assert_eq!(
        ChannelSetting::Auto.effective(Channel::Stable),
        Channel::Stable
    );
    assert_eq!(
        ChannelSetting::Stable.effective(Channel::Preview),
        Channel::Stable
    );
    assert_eq!(
        ChannelSetting::parse("nightly"),
        Some(ChannelSetting::Nightly)
    );
    assert_eq!(ChannelSetting::parse("beta"), None);
}

#[test]
fn stable_to_preview_takes_the_newest_preview() {
    let preview = f(
        Channel::Preview,
        vec![rel("3.1.0-beta.4"), rel("3.1.0-beta.3"), rel("3.0.2")],
    );
    let d = decide(&preview, &ctx("3.0.2")).unwrap();
    assert_eq!(offered(&d).as_deref(), Some("3.1.0-beta.4"));
    // A preview feed whose newest is older than the installed stable: no downgrade.
    let old_preview = f(Channel::Preview, vec![rel("3.0.0-beta.9")]);
    assert!(matches!(
        decide(&old_preview, &ctx("3.0.2")).unwrap(),
        Decision::Waiting { .. }
    ));
}

#[test]
fn preview_to_stable_waits_until_stable_catches_up() {
    let stable = f(Channel::Stable, vec![rel("3.0.3"), rel("3.0.2")]);
    match decide(&stable, &ctx("3.1.0-beta.4")).unwrap() {
        Decision::Waiting { until, newest } => {
            assert_eq!(until, v("3.1.0-beta.4"));
            assert_eq!(newest, Some(v("3.0.3")));
        }
        d => panic!("{d:?}"),
    }
    // Stable reaches the installed version: up to date (no reinstall).
    let stable = f(Channel::Stable, vec![rel("3.1.0-beta.4"), rel("3.0.3")]);
    assert!(matches!(
        decide(&stable, &ctx("3.1.0-beta.4")).unwrap(),
        Decision::UpToDate { .. }
    ));
    // Stable passes it: offered.
    let stable = f(Channel::Stable, vec![rel("3.1.0"), rel("3.0.3")]);
    assert_eq!(
        offered(&decide(&stable, &ctx("3.1.0-beta.4")).unwrap()).as_deref(),
        Some("3.1.0")
    );
}

#[test]
fn pulled_versions_are_never_offered_and_their_users_move_off() {
    let mut bad = rel("3.0.2");
    bad.pulled = true;
    let feed = f(Channel::Stable, vec![bad, rel("3.0.1")]);
    // On 3.0.0: 3.0.2 is pulled, 3.0.1 is offered.
    assert_eq!(
        offered(&decide(&feed, &ctx("3.0.0")).unwrap()).as_deref(),
        Some("3.0.1")
    );
    // On 3.0.1: nothing newer that is good.
    assert!(matches!(
        decide(&feed, &ctx("3.0.1")).unwrap(),
        Decision::UpToDate {
            held_back: None,
            ..
        }
    ));
    // On the pulled 3.0.2: offered 3.0.1, as a downgrade to confirm.
    match decide(&feed, &ctx("3.0.2")).unwrap() {
        Decision::Offer(o) => {
            assert_eq!(o.version(), &v("3.0.1"));
            assert_eq!(o.why, Why::InstalledPulled);
            assert_eq!(o.consent, vec![Consent::Downgrade]);
            assert!(matches!(
                o.check_consent(false, false),
                Err(UpdateError::NeedsConfirmation(_))
            ));
            assert!(o.check_consent(false, true).is_ok());
        }
        d => panic!("{d:?}"),
    }
    // Rollout does not hold a pulled install on its version.
    let mut bad = rel("3.0.2");
    bad.pulled = true;
    let mut fix = rel("3.0.3");
    fix.rollout = 0.0;
    let feed = f(Channel::Stable, vec![fix, bad, rel("3.0.1")]);
    assert_eq!(
        offered(&decide(&feed, &ctx("3.0.2")).unwrap()).as_deref(),
        Some("3.0.3")
    );
    // Pinning a pulled version is refused.
    let mut c = ctx("3.0.1");
    c.pinned = Some(v("3.0.2"));
    assert!(matches!(decide(&feed, &c), Err(UpdateError::NotFound(_))));
}

#[test]
fn locally_bad_versions_are_skipped() {
    let feed = f(Channel::Stable, vec![rel("3.0.2"), rel("3.0.1")]);
    let mut c = ctx("3.0.0");
    c.bad.insert(v("3.0.2"));
    assert_eq!(
        offered(&decide(&feed, &c).unwrap()).as_deref(),
        Some("3.0.1")
    );
}

#[test]
fn major_gate_needs_consent_and_this_major_comes_first() {
    let feed = f(
        Channel::Stable,
        vec![rel("4.0.0"), rel("3.5.0"), rel("3.4.0")],
    );
    // Something newer in 3.x: offered without consent; 4.0.0 is reported separately.
    match decide(&feed, &ctx("3.4.0")).unwrap() {
        Decision::Offer(o) => {
            assert_eq!(o.version(), &v("3.5.0"));
            assert!(o.consent.is_empty());
            assert_eq!(o.major_available, Some(v("4.0.0")));
        }
        d => panic!("{d:?}"),
    }
    // Nothing newer in 3.x: 4.0.0 is offered, with the major consent.
    match decide(&feed, &ctx("3.5.0")).unwrap() {
        Decision::Offer(o) => {
            assert_eq!(o.version(), &v("4.0.0"));
            assert_eq!(o.consent, vec![Consent::Major]);
            assert!(
                matches!(o.check_consent(false, false), Err(e) if e.exit() == 5 && e.code() == "needs-confirmation")
            );
            assert!(o.check_consent(true, false).is_ok());
        }
        d => panic!("{d:?}"),
    }
    // A 2.x client and the cutover release flagged majorGate.
    let mut cut = rel("3.0.0");
    cut.major_gate = true;
    let feed = f(Channel::Stable, vec![cut]);
    match decide(&feed, &ctx("2.9.0")).unwrap() {
        Decision::Offer(o) => assert_eq!(o.consent, vec![Consent::Major]),
        d => panic!("{d:?}"),
    }
}

#[test]
fn min_from_offers_a_stepping_stone() {
    let mut newest = rel("3.2.0");
    newest.min_from = Some(v("3.1.0"));
    let feed = f(Channel::Stable, vec![newest, rel("3.1.0"), rel("3.0.0")]);
    match decide(&feed, &ctx("3.0.0")).unwrap() {
        Decision::Offer(o) => {
            assert_eq!(o.version(), &v("3.1.0"));
            assert!(o.intermediate);
        }
        d => panic!("{d:?}"),
    }
    assert_eq!(
        offered(&decide(&feed, &ctx("3.1.0")).unwrap()).as_deref(),
        Some("3.2.0")
    );
}

#[test]
fn never_downgrades_unless_pinned_and_allowed() {
    let feed = f(Channel::Stable, vec![rel("3.0.2"), rel("3.0.1")]);
    assert!(matches!(
        decide(&feed, &ctx("3.0.3")).unwrap(),
        Decision::Waiting { .. } | Decision::UpToDate { .. }
    ));
    let mut c = ctx("3.0.3");
    c.pinned = Some(v("3.0.1"));
    match decide(&feed, &c).unwrap() {
        Decision::Offer(o) => {
            assert_eq!(o.why, Why::Pinned);
            assert_eq!(o.consent, vec![Consent::Downgrade]);
            assert!(o.check_consent(false, false).is_err());
            assert!(o.check_consent(false, true).is_ok());
        }
        d => panic!("{d:?}"),
    }
    c.pinned = Some(v("9.9.9"));
    assert!(matches!(decide(&feed, &c), Err(e) if e.code() == "not-available"));
}

#[test]
fn a_missing_target_is_not_yet_out_for_that_platform() {
    let r = release(
        "3.0.2",
        &[(
            Target::LinuxX64,
            artifact("https://example.invalid/x", b"x"),
        )],
    );
    let feed = f(Channel::Preview, vec![r, rel("3.0.1")]);
    assert_eq!(
        offered(&decide(&feed, &ctx("3.0.0")).unwrap()).as_deref(),
        Some("3.0.1")
    );
}

#[test]
fn a_delta_from_the_installed_version_is_preferred() {
    let mut r = rel("3.0.2");
    let a = r.targets.get_mut(&T).unwrap();
    a.deltas = vec![
        delta("3.0.1", "https://example.invalid/d1.tar", b"d1"),
        delta("3.0.0", "https://example.invalid/d0.tar", b"d0"),
    ];
    let feed = f(Channel::Stable, vec![r]);
    let Decision::Offer(o) = decide(&feed, &ctx("3.0.0")).unwrap() else {
        panic!()
    };
    match o.fetch(&v("3.0.0")) {
        Fetch::Delta { from, file } => {
            assert_eq!(from, v("3.0.0"));
            assert_eq!(file.sha256, sha(b"d0"));
        }
        x => panic!("{x:?}"),
    }
    assert!(matches!(o.fetch(&v("2.9.0")), Fetch::Full { .. }));
}

/// A pinned version obeys `minFrom` and this install's bad list like any other.
#[test]
fn a_pinned_version_still_obeys_min_from_and_the_bad_list() {
    let mut r = rel("3.2.0");
    r.min_from = Some(v("3.1.0"));
    let feed = f(Channel::Stable, vec![r, rel("3.1.0"), rel("3.0.5")]);
    let mut c = ctx("3.0.0");
    c.pinned = Some(v("3.2.0"));
    let e = decide(&feed, &c).unwrap_err();
    assert!(
        matches!(&e, UpdateError::NotFound(m) if m.contains("minFrom")),
        "{e}"
    );
    c.installed = v("3.1.0");
    assert_eq!(
        offered(&decide(&feed, &c).unwrap()).as_deref(),
        Some("3.2.0")
    );
    // Marked bad on this install: not offered when pinned either.
    c.bad.insert(v("3.2.0"));
    assert!(matches!(decide(&feed, &c), Err(UpdateError::NotFound(m)) if m.contains("bad")));
    // A pinned downgrade is not limited by minFrom (it only says who can step up).
    let mut c = ctx("3.2.0");
    c.pinned = Some(v("3.0.5"));
    assert_eq!(
        offered(&decide(&feed, &c).unwrap()).as_deref(),
        Some("3.0.5")
    );
}
