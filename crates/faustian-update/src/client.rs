//! `check` and the download plan, as the app, the CLI and `faustiand` will call them.
//!
//! Layout on the feed host: `<base>/keys.json` and `<base>/feed/v1/<channel>.json`.
//!
//! Order of a check:
//! 1. the install kind: a managed install stops here with `managed` (exit 5);
//! 2. `keys.json` against the embedded root keys, its serial not below the one seen before;
//! 3. the channel's feed against those keys, its `generated` not older than the one seen
//!    before (the feed GET sends `If-None-Match`; a `304` reuses the cached copy, re-verified);
//! 4. the decision ([`crate::policy::decide`]);
//! 5. only then are the new floors saved.

use std::fs;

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

#[derive(Debug, Clone)]
pub struct Client {
    /// The root public keys built into the app.
    pub roots: Vec<PublicKey>,
    /// The feed host, e.g. `https://<pages>/v3`.
    pub base: String,
    pub run: RunDir,
    pub urls: UrlPolicy,
    pub kind: InstallKind,
    pub installed: Version,
    pub target: Target,
    /// The channel this build came from (`update.channel = auto`).
    pub build_channel: Channel,
}

/// The result of a check.
#[derive(Debug, Clone)]
pub struct Checked {
    pub channel: Channel,
    pub feed: Feed,
    pub decision: Decision,
}

impl Client {
    pub fn channel(&self, st: &State) -> Channel {
        st.channel.effective(self.build_channel)
    }

    /// Verify already-fetched bytes and decide. Saves the new replay floors on success.
    pub fn check_bytes(
        &self,
        keys_bytes: &[u8],
        feed_bytes: &[u8],
        pinned: Option<Version>,
        now: time::Unix,
    ) -> Result<Checked, UpdateError> {
        self.kind.ensure_self_updating()?;
        let mut st = self.run.load();
        let channel = self.channel(&st);
        let trusted = keys::verify_keys(keys_bytes, &self.roots, st.keys_serial)?;
        let feed = feed::verify_feed(
            feed_bytes,
            feed::Expect {
                channel,
                min_generated: st.min_generated(channel),
                now,
                urls: self.urls,
                keys: &trusted,
            },
        )?;
        let ctx = Context {
            installed: self.installed.clone(),
            target: self.target,
            install_id: self.run.install_id()?,
            bad: st.bad.clone(),
            pinned,
        };
        let decision = policy::decide(&feed, &ctx)?;
        st.keys_serial = st.keys_serial.max(trusted.serial);
        let etag = st.feeds.get(&channel).and_then(|f| f.etag.clone());
        st.feeds.insert(
            channel,
            FeedSeen {
                generated: feed.generated.clone(),
                etag,
            },
        );
        self.run.save(&st)?;
        Ok(Checked {
            channel,
            feed,
            decision,
        })
    }

    /// GET `keys.json` and the channel's feed, then [`Client::check_bytes`].
    pub async fn check(
        &self,
        pinned: Option<Version>,
        opts: &Options,
    ) -> Result<Checked, UpdateError> {
        self.kind.ensure_self_updating()?;
        let http = download::http_client(opts)?;
        let st = self.run.load();
        let channel = self.channel(&st);
        let base = self.base.trim_end_matches('/');
        let keys_url = format!("{base}/keys.json");
        let feed_url = format!("{base}/feed/v1/{}.json", channel.as_str());
        self.urls.check(&keys_url)?;
        let get = |r: reqwest::RequestBuilder| async move {
            r.send()
                .await
                .map_err(|e| UpdateError::Http(format!("feed: {e}")))
        };
        let keys_resp = get(http.get(&keys_url)).await?;
        if !keys_resp.status().is_success() {
            return Err(UpdateError::Http(format!(
                "keys.json: status {}",
                keys_resp.status()
            )));
        }
        let keys_bytes = keys_resp
            .bytes()
            .await
            .map_err(|e| UpdateError::Http(e.to_string()))?;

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
        let resp = get(req).await?;
        let (feed_bytes, new_etag) = if resp.status() == reqwest::StatusCode::NOT_MODIFIED {
            (fs::read(&cache)?, etag)
        } else if resp.status().is_success() {
            let et = resp
                .headers()
                .get(reqwest::header::ETAG)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned);
            let b = resp
                .bytes()
                .await
                .map_err(|e| UpdateError::Http(e.to_string()))?;
            (b.to_vec(), et)
        } else {
            return Err(UpdateError::Http(format!("feed: status {}", resp.status())));
        };
        let checked = self.check_bytes(&keys_bytes, &feed_bytes, pinned, time::now())?;
        // Cache the verified copy and its ETag for the next If-None-Match.
        fs::create_dir_all(self.run.update_dir())?;
        write_atomic(&cache, &feed_bytes)?;
        let mut st = self.run.load();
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
