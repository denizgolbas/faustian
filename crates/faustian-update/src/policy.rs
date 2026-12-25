//! What to offer from a verified feed (plan/08-deep §3.8 "Client rules", REL-1.5).
//!
//! - **Channel:** the user's `update.channel`, or the channel the build came from (`auto`).
//!   stable → preview takes the newest preview; preview → stable waits until stable is at least
//!   the installed version. Never a downgrade unless the user pins a version and allows it.
//! - **Rollout bucket:** `u = first 4 bytes of sha256(install_id ‖ version) / 2^32`; offered when
//!   `u < rollout`. The install id never leaves the machine.
//! - **Pulled:** never offered. A client on a pulled version is offered the newest good one,
//!   even if older (a downgrade the user confirms), and the rollout does not hold it back.
//! - **Major gate:** a release of another major is offered only with the user's consent; the
//!   newest release of the installed major is preferred.
//! - **`minFrom`:** when the newest release cannot be reached in one step, the newest one that
//!   can is offered (a stepping stone).

use std::collections::BTreeSet;

use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::UpdateError;
use crate::feed::{Artifact, Channel, Delta, Feed, Pinned, Release, Target};

/// `update.channel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChannelSetting {
    /// The channel the build came from.
    #[default]
    Auto,
    Stable,
    Preview,
    Nightly,
}

impl ChannelSetting {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "auto" => Some(Self::Auto),
            _ => Channel::parse(s).map(Self::from),
        }
    }

    /// The channel in use: the setting, or the build's own for `auto`.
    pub fn effective(self, build: Channel) -> Channel {
        match self {
            Self::Auto => build,
            Self::Stable => Channel::Stable,
            Self::Preview => Channel::Preview,
            Self::Nightly => Channel::Nightly,
        }
    }
}

impl From<Channel> for ChannelSetting {
    fn from(c: Channel) -> Self {
        match c {
            Channel::Stable => Self::Stable,
            Channel::Preview => Self::Preview,
            Channel::Nightly => Self::Nightly,
        }
    }
}

/// A random 128-bit value made once per install (`R/run/install-id`). Never sent anywhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstallId(pub [u8; 16]);

impl InstallId {
    pub fn random() -> Result<Self, UpdateError> {
        let mut b = [0u8; 16];
        getrandom::fill(&mut b).map_err(|e| UpdateError::Other(format!("random: {e}")))?;
        Ok(Self(b))
    }

    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }

    pub fn from_hex(s: &str) -> Option<Self> {
        hex::decode(s.trim()).ok()?.try_into().ok().map(Self)
    }
}

/// The install's position in the rollout for `version`, in [0, 1).
pub fn bucket(id: &InstallId, version: &Version) -> f64 {
    let mut h = Sha256::new();
    h.update(id.0);
    h.update(version.to_string().as_bytes());
    let d = h.finalize();
    u32::from_be_bytes([d[0], d[1], d[2], d[3]]) as f64 / 4_294_967_296.0
}

pub fn in_rollout(id: &InstallId, version: &Version, rollout: f64) -> bool {
    bucket(id, version) < rollout
}

/// What the client knows about itself.
#[derive(Debug, Clone)]
pub struct Context {
    pub installed: Version,
    pub target: Target,
    pub install_id: InstallId,
    /// Versions this install marked bad after failed health checks; never offered again.
    pub bad: BTreeSet<Version>,
    /// `faustian update apply --version X`: exactly this version.
    pub pinned: Option<Version>,
}

/// A consent the user must give before the offer is installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Consent {
    /// Another major version (CLI: `--yes --allow-major`).
    Major,
    /// Older than the installed version (CLI: `--allow-downgrade`).
    Downgrade,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    /// A newer release for this install.
    Newer,
    /// The installed version was pulled: move off it.
    InstalledPulled,
    /// The user asked for this version.
    Pinned,
}

/// How to fetch it: a delta from the installed version when the feed has one, else the full
/// artifact. Both are pinned by the signed feed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fetch {
    Delta { from: Version, file: Pinned },
    Full { file: Pinned, mirrors: Vec<String> },
}

#[derive(Debug, Clone)]
pub struct Offer {
    pub release: Release,
    pub artifact: Artifact,
    pub why: Why,
    pub consent: Vec<Consent>,
    /// `minFrom` kept the newest release out of reach; this one is a step towards it.
    pub intermediate: bool,
    /// A newer release of another major, offered separately with consent.
    pub major_available: Option<Version>,
}

impl Offer {
    pub fn version(&self) -> &Version {
        &self.release.version
    }

    /// The delta from `installed` if the feed lists one, else the full artifact.
    pub fn fetch(&self, installed: &Version) -> Fetch {
        match self
            .artifact
            .deltas
            .iter()
            .find(|d: &&Delta| &d.from == installed)
        {
            Some(d) => Fetch::Delta {
                from: d.from.clone(),
                file: Pinned {
                    url: d.url.clone(),
                    size: d.size,
                    sha256: d.sha256.clone(),
                },
            },
            None => self.full(),
        }
    }

    /// The full artifact (the fallback when a delta does not apply).
    pub fn full(&self) -> Fetch {
        Fetch::Full {
            file: Pinned {
                url: self.artifact.url.clone(),
                size: self.artifact.size,
                sha256: self.artifact.sha256.clone(),
            },
            mirrors: self.artifact.mirrors.clone(),
        }
    }

    /// Fails with `needs-confirmation` unless every consent this offer needs was given.
    pub fn check_consent(
        &self,
        allow_major: bool,
        allow_downgrade: bool,
    ) -> Result<(), UpdateError> {
        for c in &self.consent {
            match c {
                Consent::Major if !allow_major => {
                    return Err(UpdateError::NeedsConfirmation(format!(
                        "{} is a new major version (--yes --allow-major)",
                        self.version()
                    )));
                }
                Consent::Downgrade if !allow_downgrade => {
                    return Err(UpdateError::NeedsConfirmation(format!(
                        "{} is older than the installed version (--allow-downgrade)",
                        self.version()
                    )));
                }
                _ => {}
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub enum Decision {
    /// Nothing to install now.
    UpToDate {
        /// A newer release this install's rollout bucket does not reach yet.
        held_back: Option<Version>,
        /// A newer release of another major (offered only on request, with consent).
        major_available: Option<Version>,
    },
    /// The channel moved to one whose newest release is older than the installed version
    /// (preview → stable). Nothing is offered until that channel reaches `until`.
    Waiting {
        until: Version,
        newest: Option<Version>,
    },
    Offer(Box<Offer>),
}

fn usable<'a>(
    feed: &'a Feed,
    ctx: &'a Context,
) -> impl Iterator<Item = (&'a Release, &'a Artifact)> {
    feed.releases.iter().filter_map(move |r| {
        if r.pulled || ctx.bad.contains(&r.version) {
            return None;
        }
        r.targets.get(&ctx.target).map(|a| (r, a))
    })
}

fn offer(r: &Release, a: &Artifact, ctx: &Context, why: Why, intermediate: bool) -> Decision {
    let mut consent = Vec::new();
    if r.version.major != ctx.installed.major {
        consent.push(Consent::Major);
    }
    if r.version < ctx.installed {
        consent.push(Consent::Downgrade);
    }
    Decision::Offer(Box::new(Offer {
        release: r.clone(),
        artifact: a.clone(),
        why,
        consent,
        intermediate,
        major_available: None,
    }))
}

/// Decide what to offer. `feed` must already be verified for the channel in use.
pub fn decide(feed: &Feed, ctx: &Context) -> Result<Decision, UpdateError> {
    if let Some(want) = &ctx.pinned {
        let r = feed.release(want).ok_or_else(|| {
            UpdateError::NotFound(format!("{want} is not in the {} feed", feed.channel))
        })?;
        if r.pulled {
            return Err(UpdateError::NotFound(format!("{want} was pulled")));
        }
        if ctx.bad.contains(want) {
            return Err(UpdateError::NotFound(format!(
                "{want} was marked bad on this install"
            )));
        }
        // `minFrom` holds for a pinned version too: it says which installs can take this
        // release in one step (a migration, a format change).
        if let Some(m) = &r.min_from
            && *m > ctx.installed
        {
            return Err(UpdateError::NotFound(format!(
                "{want} needs {m} or later installed first (minFrom); {} is installed",
                ctx.installed
            )));
        }
        let a = r
            .targets
            .get(&ctx.target)
            .ok_or_else(|| UpdateError::NotFound(format!("{want} has no {} build", ctx.target)))?;
        return Ok(offer(r, a, ctx, Why::Pinned, false));
    }

    // On a pulled version: the newest good one, whatever the rollout says.
    let installed_pulled = feed.release(&ctx.installed).is_some_and(|r| r.pulled);
    if installed_pulled {
        return Ok(match usable(feed, ctx).next() {
            Some((r, a)) => offer(r, a, ctx, Why::InstalledPulled, false),
            None => Decision::UpToDate {
                held_back: None,
                major_available: None,
            },
        });
    }

    let newer: Vec<(&Release, &Artifact)> = usable(feed, ctx)
        .filter(|(r, _)| r.version > ctx.installed)
        .collect();
    let in_bucket = |r: &Release| in_rollout(&ctx.install_id, &r.version, r.rollout);
    let reachable = |r: &Release| r.min_from.as_ref().is_none_or(|m| *m <= ctx.installed);
    let same_major = |r: &Release| r.version.major == ctx.installed.major;

    let rolled: Vec<(&Release, &Artifact)> = newer
        .iter()
        .copied()
        .filter(|(r, _)| in_bucket(r))
        .collect();
    let held_back = newer
        .first()
        .filter(|(r, _)| !in_bucket(r))
        .map(|(r, _)| r.version.clone());

    // Prefer the installed major; another major only when nothing newer is left in this one.
    let pool: Vec<(&Release, &Artifact)> = if rolled.iter().any(|(r, _)| same_major(r)) {
        rolled
            .iter()
            .copied()
            .filter(|(r, _)| same_major(r))
            .collect()
    } else {
        rolled.clone()
    };
    let major_available = rolled
        .iter()
        .find(|(r, _)| !same_major(r))
        .map(|(r, _)| r.version.clone());

    if let Some(pos) = pool.iter().position(|(r, _)| reachable(r)) {
        let (r, a) = pool[pos];
        let mut decision = offer(r, a, ctx, Why::Newer, pos > 0);
        if let Decision::Offer(o) = &mut decision
            && same_major(r)
        {
            o.major_available = major_available;
        }
        return Ok(decision);
    }

    // Nothing newer: either up to date, or a channel behind the installed version.
    let newest = usable(feed, ctx).next().map(|(r, _)| r.version.clone());
    if newest.as_ref().is_none_or(|n| *n < ctx.installed) && held_back.is_none() {
        return Ok(Decision::Waiting {
            until: ctx.installed.clone(),
            newest,
        });
    }
    Ok(Decision::UpToDate {
        held_back,
        major_available,
    })
}
