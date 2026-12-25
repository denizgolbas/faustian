//! The feed `feed/v1/<channel>.json` (plan/08-deep §3.8; schema `schema/update-feed.v1.json`).
//!
//! Every byte the client downloads is pinned by this signed file: the full artifact, each delta
//! archive and the per-file manifest all carry `size` and `sha256`. A delta whose hash is not in
//! the feed is never applied (wbs1te review, PR #122).
//!
//! Readers ignore unknown members, so a later feed can add fields without stranding old
//! clients; the signature still covers them. The schema is strict: it is for the publisher.

use std::collections::BTreeMap;
use std::fmt;

use semver::Version;
use serde::{Deserialize, Serialize};

use crate::UpdateError;
use crate::canon;
use crate::keys::TrustedKeys;
use crate::sign::{self, Sig};
use crate::time;

/// At most this many releases per feed, newest first.
pub const MAX_RELEASES: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Stable,
    Preview,
    Nightly,
}

impl Channel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Preview => "preview",
            Self::Nightly => "nightly",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "stable" => Some(Self::Stable),
            "preview" => Some(Self::Preview),
            "nightly" => Some(Self::Nightly),
            _ => None,
        }
    }
}

impl fmt::Display for Channel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Target {
    DarwinArm64,
    DarwinX64,
    LinuxX64,
    LinuxArm64,
    WindowsX64,
    WindowsArm64,
}

impl Target {
    pub const ALL: [Target; 6] = [
        Self::DarwinArm64,
        Self::DarwinX64,
        Self::LinuxX64,
        Self::LinuxArm64,
        Self::WindowsX64,
        Self::WindowsArm64,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::DarwinArm64 => "darwin-arm64",
            Self::DarwinX64 => "darwin-x64",
            Self::LinuxX64 => "linux-x64",
            Self::LinuxArm64 => "linux-arm64",
            Self::WindowsX64 => "windows-x64",
            Self::WindowsArm64 => "windows-arm64",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.as_str() == s)
    }

    /// The target this binary was built for, if it is one of the six.
    pub fn current() -> Option<Self> {
        match (std::env::consts::OS, std::env::consts::ARCH) {
            ("macos", "aarch64") => Some(Self::DarwinArm64),
            ("macos", "x86_64") => Some(Self::DarwinX64),
            ("linux", "x86_64") => Some(Self::LinuxX64),
            ("linux", "aarch64") => Some(Self::LinuxArm64),
            ("windows", "x86_64") => Some(Self::WindowsX64),
            ("windows", "aarch64") => Some(Self::WindowsArm64),
            _ => None,
        }
    }

    pub fn is_darwin(self) -> bool {
        matches!(self, Self::DarwinArm64 | Self::DarwinX64)
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ArtifactKind {
    AppZip,
    AppTar,
    WinZip,
    WinSetup,
    ServerTar,
    ServerZip,
}

impl ArtifactKind {
    pub fn extension(self) -> &'static str {
        match self {
            Self::AppZip | Self::WinZip | Self::ServerZip => "zip",
            Self::AppTar | Self::ServerTar => "tar.zst",
            Self::WinSetup => "exe",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Feed {
    /// 1.
    pub v: u32,
    pub channel: Channel,
    /// Grows by at least one with every signed feed of the channel (plan/13 decision 39).
    /// Clients refuse a feed below the highest `seq` they accepted.
    pub seq: u64,
    /// RFC 3339 UTC. Clients refuse a feed older than the newest one they accepted.
    pub generated: String,
    /// RFC 3339 UTC, after `generated` and at most [`time::FEED_VALIDITY`] (30 days) after it.
    /// Past it (with [`time::CLOCK_SKEW`]) the feed only means "no update".
    pub expires: String,
    /// Newest first, at most [`MAX_RELEASES`].
    pub releases: Vec<Release>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sig: Option<Sig>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub version: Version,
    pub published: String,
    pub notes_url: String,
    /// Staged rollout fraction, 0–1.
    pub rollout: f64,
    /// Kill switch: never offered. Clients on it are offered the newest good version.
    #[serde(default)]
    pub pulled: bool,
    /// A security fix: shown as urgent, still asks.
    #[serde(default)]
    pub critical: bool,
    /// The oldest version that may update straight to this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_from: Option<Version>,
    /// The first release of a new major for older clients: a consent dialog first.
    #[serde(default)]
    pub major_gate: bool,
    /// Per-platform publish: a missing target is not yet out for that platform.
    pub targets: BTreeMap<Target, Artifact>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Artifact {
    pub kind: ArtifactKind,
    pub url: String,
    /// Tried in order after `url` fails.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mirrors: Vec<String>,
    pub size: u64,
    pub sha256: String,
    /// The per-file manifest (path, size, sha256, mode) for deltas and repair, hash-pinned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Pinned>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deltas: Vec<Delta>,
    /// The expected codesign TeamIdentifier (macOS only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mac_team: Option<String>,
}

/// A file the feed pins by size and hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pinned {
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

/// A delta archive from `from` to the release's version. The whole archive (its index included)
/// is pinned by `sha256`: the client hashes it before reading a byte of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Delta {
    pub from: Version,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

/// Which URLs a client follows.
#[derive(Debug, Clone, Copy, Default)]
pub struct UrlPolicy {
    /// `http://127.0.0.1…`, `http://localhost…` and `http://[::1]…` are accepted too. Tests and
    /// release smoke tests with a local feed only; every real client keeps this off.
    pub allow_loopback_http: bool,
}

impl UrlPolicy {
    pub fn check(&self, url: &str) -> Result<(), UpdateError> {
        if let Some(rest) = url.strip_prefix("https://")
            && !rest.is_empty()
            && !rest.starts_with('/')
        {
            return Ok(());
        }
        if self.allow_loopback_http
            && let Some(rest) = url.strip_prefix("http://")
        {
            let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
            // `http://127.0.0.1:80@example.invalid/` is a request to example.invalid.
            let host = if authority.contains(['@', '\\']) {
                ""
            } else {
                authority
            };
            let host = if host.starts_with('[') {
                host.split_inclusive(']').next().unwrap_or("")
            } else {
                host.split(':').next().unwrap_or("")
            };
            if matches!(host, "127.0.0.1" | "localhost" | "[::1]") {
                return Ok(());
            }
        }
        Err(UpdateError::BadFeed(format!("url must be https: {url}")))
    }
}

pub fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

impl Feed {
    /// Structural rules the schema states and the signature cannot: order, uniqueness, ranges,
    /// hashes and URLs.
    pub fn validate(&self, urls: UrlPolicy) -> Result<(), UpdateError> {
        let bad = |m: String| Err(UpdateError::BadFeed(m));
        if self.v != 1 {
            return bad(format!("unknown feed version {}", self.v));
        }
        let Some(generated) = time::parse_rfc3339(&self.generated) else {
            return bad(format!("bad generated {:?}", self.generated));
        };
        let Some(expires) = time::parse_rfc3339(&self.expires) else {
            return bad(format!("bad expires {:?}", self.expires));
        };
        if expires <= generated || expires - generated > time::FEED_VALIDITY {
            return bad(format!(
                "expires {} must be after generated {} and at most 30 days after it",
                self.expires, self.generated
            ));
        }
        if self.seq == 0 {
            return bad("seq starts at 1".into());
        }
        if self.releases.len() > MAX_RELEASES {
            return bad(format!(
                "{} releases, at most {MAX_RELEASES}",
                self.releases.len()
            ));
        }
        for w in self.releases.windows(2) {
            if w[0].version <= w[1].version {
                return bad(format!(
                    "releases must be newest first without repeats: {} then {}",
                    w[0].version, w[1].version
                ));
            }
        }
        for r in &self.releases {
            let v = &r.version;
            if !(0.0..=1.0).contains(&r.rollout) {
                return bad(format!("{v}: rollout {} is outside 0–1", r.rollout));
            }
            if time::parse_rfc3339(&r.published).is_none() {
                return bad(format!("{v}: bad published {:?}", r.published));
            }
            urls.check(&r.notes_url)?;
            if let Some(m) = &r.min_from
                && m >= v
            {
                return bad(format!("{v}: minFrom {m} is not older"));
            }
            for (t, a) in &r.targets {
                if a.size == 0 || !is_sha256_hex(&a.sha256) {
                    return bad(format!(
                        "{v} {t}: size must be > 0 and sha256 64 lowercase hex"
                    ));
                }
                urls.check(&a.url)?;
                for m in &a.mirrors {
                    urls.check(m)?;
                }
                if let Some(f) = &a.files {
                    if f.size == 0 || !is_sha256_hex(&f.sha256) {
                        return bad(format!("{v} {t}: files must be pinned by size and sha256"));
                    }
                    urls.check(&f.url)?;
                }
                for d in &a.deltas {
                    if d.from >= *v || d.size == 0 || !is_sha256_hex(&d.sha256) {
                        return bad(format!(
                            "{v} {t}: delta from {} must be older and pinned by size and sha256",
                            d.from
                        ));
                    }
                    urls.check(&d.url)?;
                }
                if a.mac_team.is_some() && !t.is_darwin() {
                    return bad(format!("{v} {t}: macTeam is for macOS targets only"));
                }
            }
        }
        Ok(())
    }

    pub fn release(&self, v: &Version) -> Option<&Release> {
        self.releases.iter().find(|r| &r.version == v)
    }

    /// Sign with a release key (sets `sig`).
    pub fn sign(&mut self, key: &sign::SecretKey) -> Result<(), UpdateError> {
        self.sig = None;
        let mut doc =
            serde_json::to_value(&*self).map_err(|e| UpdateError::Other(e.to_string()))?;
        key.sign_doc(&mut doc)?;
        self.sig = Some(sign::sig_of(&doc)?);
        Ok(())
    }
}

/// The newest feed a client accepted for a channel (its replay floor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Floor {
    pub seq: u64,
    pub generated: time::Unix,
}

/// What a client needs to accept a feed.
#[derive(Debug, Clone, Copy)]
pub struct Expect<'a> {
    pub channel: Channel,
    /// The newest feed this client accepted for the channel. `None` on a first check: the
    /// signature, the channel binding, the clock-skew rule and the 30-day validity still hold.
    pub floor: Option<Floor>,
    /// The system clock.
    pub now: time::Unix,
    pub urls: UrlPolicy,
    pub keys: &'a TrustedKeys,
    /// Accept a feed whose validity ended. Only the publisher tool sets this, to re-sign an
    /// authentic feed that CI did not refresh in time; clients never do.
    pub allow_expired: bool,
}

/// Verify a feed's bytes: the signature by a release key bound to the channel first, then the
/// content, the clock-skew rule, the replay floor and the validity (in that order).
pub fn verify_feed(bytes: &[u8], ex: Expect<'_>) -> Result<Feed, UpdateError> {
    let doc = canon::parse_strict(bytes).map_err(|e| UpdateError::BadFeed(format!("feed: {e}")))?;
    let sig = sign::sig_of(&doc)?;
    // "Now" for key expiry: the latest of the clock and the signed times. A later "now" can only
    // refuse more, so reading `generated` before the signature check cannot loosen anything.
    let claimed = doc
        .get("generated")
        .and_then(|g| g.as_str())
        .and_then(time::parse_rfc3339)
        .unwrap_or(i64::MIN);
    let now = ex.now.max(ex.keys.generated).max(claimed);
    let key = ex.keys.key_for(&sig.key_id, ex.channel, now)?;
    sign::verify_doc(&doc, key)?;
    let feed: Feed =
        serde_json::from_value(doc).map_err(|e| UpdateError::BadFeed(format!("feed: {e}")))?;
    feed.validate(ex.urls)?;
    if feed.channel != ex.channel {
        return Err(UpdateError::BadFeed(format!(
            "feed is for {}, expected {}",
            feed.channel, ex.channel
        )));
    }
    let generated = time::parse_rfc3339(&feed.generated).expect("validated");
    let expires = time::parse_rfc3339(&feed.expires).expect("validated");
    if generated > ex.now.saturating_add(time::CLOCK_SKEW) {
        return Err(UpdateError::BadFeed(format!(
            "feed is dated {}, more than a day after this computer's clock ({}); check the system clock",
            feed.generated,
            time::format_rfc3339(ex.now)
        )));
    }
    if let Some(floor) = ex.floor {
        if feed.seq < floor.seq {
            return Err(UpdateError::Stale(format!(
                "feed seq {} is below {}, already seen",
                feed.seq, floor.seq
            )));
        }
        if generated < floor.generated {
            return Err(UpdateError::Stale(format!(
                "feed generated {} is older than {}, already seen",
                feed.generated,
                time::format_rfc3339(floor.generated)
            )));
        }
    }
    let now = ex.now.max(ex.keys.generated);
    if !ex.allow_expired && now > expires.saturating_add(time::CLOCK_SKEW) {
        return Err(UpdateError::Expired(format!(
            "the {} feed expired at {} (seq {}); no update is offered until a fresh feed is published",
            feed.channel, feed.expires, feed.seq
        )));
    }
    Ok(feed)
}
