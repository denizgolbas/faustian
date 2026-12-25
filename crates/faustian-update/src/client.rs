//! `check` and the download plan, as the app, the CLI and `faustiand` will call them.
//!
//! Layout on the feed host: `<base>/keys.json` and `<base>/feed/v1/<channel>.json`.
//!
//! Order of a check:
//! 1. the install kind: a managed install stops here with `managed` (exit 5);
//! 2. `state.json`: unreadable or corrupt fails closed (`bad-state`);
//! 3. `keys.json` against the embedded root keys, its serial not below the one seen before nor
//!    below the build's [`Client::min_keys_serial`], not expired; the new serial floor is saved
//!    at once, and so is the release of any channel's `seq` floor whose signing key this list
//!    no longer lets sign that channel ([`State::release_seq_floors`]);
//! 4. the channel's feed against those keys (the key bound to the channel), its `seq` and
//!    `generated` not below the ones seen before, not dated past the clock-skew rule, not
//!    expired (the feed GET sends `If-None-Match`; a `304` reuses the cached copy,
//!    re-verified); the new feed floor is saved at once;
//! 5. the decision ([`crate::policy::decide`]).
//!
//! Both GETs are bounded: [`CheckLimits`] caps each body before it is parsed (by
//! `Content-Length` and again while reading), a host that sends nothing for `read` is an
//! error, and the whole check has a `total` deadline.
//!
//! Consent (a new major, a downgrade) is the caller's: [`Offer::check_consent`] says what is
//! needed, and the CLI and app that ask the user are item xgnyww (`faustian update`).

use std::fs;
use std::time::Duration;

use semver::Version;

use crate::UpdateError;
use crate::download::{self, Job, Options};
use crate::feed::{self, Channel, Feed, Target, UrlPolicy};
use crate::install::InstallKind;
use crate::keys;
use crate::policy::{self, Context, Decision, Fetch, Offer};
use crate::sign::PublicKey;
use crate::state::{FeedSeen, RunDir, State, write_atomic};
use crate::time;

/// Bounds on the two documents a check fetches.
#[derive(Debug, Clone, Copy)]
pub struct CheckLimits {
    /// `keys.json` is a few keys: 64 KiB.
    pub max_keys_bytes: u64,
    /// A feed holds at most 20 releases: 1 MiB.
    pub max_feed_bytes: u64,
    /// No response or no body byte for this long is an error: 15 s.
    pub read: Duration,
    /// The whole check, both GETs and the verification: 60 s.
    pub total: Duration,
}

impl Default for CheckLimits {
    fn default() -> Self {
        Self {
            max_keys_bytes: 64 * 1024,
            max_feed_bytes: 1024 * 1024,
            read: Duration::from_secs(15),
            total: Duration::from_secs(60),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Client {
    /// The root public keys built into the app.
    pub roots: Vec<PublicKey>,
    /// The lowest `keys.json` serial accepted even with no saved state. The app passes
    /// [`keys::MIN_KEYS_SERIAL`] (set at build time by the release tooling); tests pass others.
    pub min_keys_serial: u64,
    /// The feed host, e.g. `https://<pages>/v3`.
    pub base: String,
    pub run: RunDir,
    pub urls: UrlPolicy,
    pub kind: InstallKind,
    pub installed: Version,
    pub target: Target,
    /// The channel this build came from (`update.channel = auto`).
    pub build_channel: Channel,
    pub limits: CheckLimits,
}

/// The result of a check.
#[derive(Debug, Clone)]
pub struct Checked {
    pub channel: Channel,
    pub feed: Feed,
    pub decision: Decision,
}

async fn send(
    req: reqwest::RequestBuilder,
    what: &str,
    read: Duration,
) -> Result<reqwest::Response, UpdateError> {
    match tokio::time::timeout(read, req.send()).await {
        Err(_) => Err(UpdateError::Http(format!(
            "{what}: no answer in {} s",
            read.as_secs_f64()
        ))),
        Ok(Err(e)) => Err(UpdateError::Http(format!("{what}: {e}"))),
        Ok(Ok(r)) => Ok(r),
    }
}

/// Read a body of at most `max` bytes. Refused by `Content-Length` before a byte is read, and
/// again as soon as the bytes read pass `max` (a body without a length, or a lying one).
async fn body_capped(
    mut resp: reqwest::Response,
    what: &str,
    max: u64,
    read: Duration,
) -> Result<Vec<u8>, UpdateError> {
    let too_big = |n: u64| {
        UpdateError::BadFeed(format!(
            "{what}: {n} bytes or more, at most {max} are accepted"
        ))
    };
    if let Some(n) = resp.content_length()
        && n > max
    {
        return Err(too_big(n));
    }
    let mut out = Vec::new();
    loop {
        let chunk = match tokio::time::timeout(read, resp.chunk()).await {
            Err(_) => {
                return Err(UpdateError::Http(format!(
                    "{what}: nothing received for {} s",
                    read.as_secs_f64()
                )));
            }
            Ok(Err(e)) => return Err(UpdateError::Http(format!("{what}: {e}"))),
            Ok(Ok(None)) => return Ok(out),
            Ok(Ok(Some(c))) => c,
        };
        let n = out.len() as u64 + chunk.len() as u64;
        if n > max {
            return Err(too_big(n));
        }
        out.extend_from_slice(&chunk);
    }
}

impl Client {
    pub fn channel(&self, st: &State) -> Channel {
        st.channel.effective(self.build_channel)
    }

    /// Verify already-fetched bytes and decide. Each replay floor is saved as soon as its
    /// document is verified, before anything later can fail.
    pub fn check_bytes(
        &self,
        keys_bytes: &[u8],
        feed_bytes: &[u8],
        pinned: Option<Version>,
        now: time::Unix,
    ) -> Result<Checked, UpdateError> {
        self.kind.ensure_self_updating()?;
        let mut st = self.run.load()?;
        let channel = self.channel(&st);
        let min_serial = st.keys_serial.max(self.min_keys_serial);
        let trusted = keys::verify_keys(keys_bytes, &self.roots, min_serial, now)?;
        let mut changed = !st
            .release_seq_floors(&trusted, now.max(trusted.generated))
            .is_empty();
        if trusted.serial > st.keys_serial {
            st.keys_serial = trusted.serial;
            changed = true;
        }
        if changed {
            self.run.save(&st)?;
        }
        let feed = feed::verify_feed(
            feed_bytes,
            feed::Expect {
                channel,
                floor: st.floor(channel),
                now,
                urls: self.urls,
                keys: &trusted,
                allow_expired: false,
            },
        )?;
        // verify_feed refused anything below the floor, so this only moves it up; the `seq`
        // floor now belongs to the key that signed this feed.
        let etag = st.feeds.get(&channel).and_then(|f| f.etag.clone());
        st.feeds.insert(
            channel,
            FeedSeen {
                seq: feed.seq,
                generated: feed.generated.clone(),
                key: feed.sig.as_ref().map(|s| s.key_id.clone()),
                etag,
            },
        );
        self.run.save(&st)?;
        let ctx = Context {
            installed: self.installed.clone(),
            target: self.target,
            install_id: self.run.install_id()?,
            bad: st.bad.clone(),
            pinned,
        };
        let decision = policy::decide(&feed, &ctx)?;
        Ok(Checked {
            channel,
            feed,
            decision,
        })
    }

    /// GET `keys.json` and the channel's feed, then [`Client::check_bytes`], all within
    /// [`CheckLimits::total`].
    pub async fn check(
        &self,
        pinned: Option<Version>,
        opts: &Options,
    ) -> Result<Checked, UpdateError> {
        self.kind.ensure_self_updating()?;
        let total = self.limits.total;
        match tokio::time::timeout(total, self.check_inner(pinned, opts)).await {
            Ok(r) => r,
            Err(_) => Err(UpdateError::Http(format!(
                "update check did not finish in {} s",
                total.as_secs_f64()
            ))),
        }
    }

    async fn check_inner(
        &self,
        pinned: Option<Version>,
        opts: &Options,
    ) -> Result<Checked, UpdateError> {
        let lim = self.limits;
        let http = download::http_client(opts)?;
        let st = self.run.load()?;
        let channel = self.channel(&st);
        let base = self.base.trim_end_matches('/');
        let keys_url = format!("{base}/keys.json");
        let feed_url = format!("{base}/feed/v1/{}.json", channel.as_str());
        self.urls.check(&keys_url)?;
        let keys_resp = send(http.get(&keys_url), "keys.json", lim.read).await?;
        if !keys_resp.status().is_success() {
            return Err(UpdateError::Http(format!(
                "keys.json: status {}",
                keys_resp.status()
            )));
        }
        let keys_bytes = body_capped(keys_resp, "keys.json", lim.max_keys_bytes, lim.read).await?;

        let cache = self
            .run
            .update_dir()
            .join(format!("feed-{}.json", channel.as_str()));
        let etag = st.feeds.get(&channel).and_then(|f| f.etag.clone());
        let mut req = http.get(&feed_url);
        if let Some(e) = &etag
            && cache.exists()
        {
            req = req.header(reqwest::header::IF_NONE_MATCH, e);
        }
        let resp = send(req, "feed", lim.read).await?;
        let (feed_bytes, new_etag) = if resp.status() == reqwest::StatusCode::NOT_MODIFIED {
            (fs::read(&cache)?, etag)
        } else if resp.status().is_success() {
            let et = resp
                .headers()
                .get(reqwest::header::ETAG)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned);
            (
                body_capped(resp, "feed", lim.max_feed_bytes, lim.read).await?,
                et,
            )
        } else {
            return Err(UpdateError::Http(format!("feed: status {}", resp.status())));
        };
        let checked = self.check_bytes(&keys_bytes, &feed_bytes, pinned, time::now())?;
        // Cache the verified copy and its ETag for the next If-None-Match.
        fs::create_dir_all(self.run.update_dir())?;
        write_atomic(&cache, &feed_bytes)?;
        let mut st = self.run.load()?;
        if let Some(f) = st.feeds.get_mut(&channel) {
            f.etag = new_etag;
        }
        self.run.save(&st)?;
        Ok(checked)
    }

    /// The download job for an offer: into `R/run/update/`, under a name this client makes
    /// (never one taken from a URL).
    pub fn job(&self, offer: &Offer, fetch: &Fetch) -> Result<Job, UpdateError> {
        let dir = self.run.update_dir();
        fs::create_dir_all(&dir)?;
        let v = offer.version();
        let (file, mirrors, name, source) = match fetch {
            Fetch::Full { file, mirrors } => (
                file,
                mirrors.clone(),
                format!("{v}-{}.{}", self.target, offer.artifact.kind.extension()),
                "full",
            ),
            Fetch::Delta { from, file } => (
                file,
                Vec::new(),
                format!("delta-{from}-{v}-{}.tar", self.target),
                "delta",
            ),
        };
        Ok(Job {
            url: file.url.clone(),
            mirrors,
            size: file.size,
            sha256: file.sha256.clone(),
            dir,
            name,
            source: source.into(),
        })
    }
}
