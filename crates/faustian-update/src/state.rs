//! The client's local state under the run folder `R/run` (plan/08-deep §3.8, §3.9):
//!
//! - `install-id`: 32 hex characters, made once, never sent anywhere (the rollout bucket);
//! - `update/state.json`: the channel setting, the replay floors (highest `keys.json` serial,
//!   newest feed `generated` per channel, with its ETag for `If-None-Match`) and the versions
//!   this install marked bad;
//! - `update/<version>-<target>.<ext>.part` and `.part.json`: a download in progress.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use semver::Version;
use serde::{Deserialize, Serialize};

use crate::UpdateError;
use crate::feed::Channel;
use crate::policy::{ChannelSetting, InstallId};
use crate::time;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedSeen {
    pub generated: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etag: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    #[serde(default)]
    pub channel: ChannelSetting,
    #[serde(default)]
    pub keys_serial: u64,
    #[serde(default)]
    pub feeds: BTreeMap<Channel, FeedSeen>,
    #[serde(default)]
    pub bad: BTreeSet<Version>,
}

impl State {
    /// The replay floor for a channel's feed.
    pub fn min_generated(&self, c: Channel) -> Option<time::Unix> {
        self.feeds
            .get(&c)
            .and_then(|f| time::parse_rfc3339(&f.generated))
    }
}

/// The run folder `R/run` (in tests: a temp folder).
#[derive(Debug, Clone)]
pub struct RunDir {
    pub root: PathBuf,
}

impl RunDir {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn update_dir(&self) -> PathBuf {
        self.root.join("update")
    }

    fn state_path(&self) -> PathBuf {
        self.update_dir().join("state.json")
    }

    /// The install id, made on first use.
    pub fn install_id(&self) -> Result<InstallId, UpdateError> {
        let p = self.root.join("install-id");
        if let Ok(s) = fs::read_to_string(&p)
            && let Some(id) = InstallId::from_hex(&s)
        {
            return Ok(id);
        }
        let id = InstallId::random()?;
        fs::create_dir_all(&self.root)?;
        write_atomic(&p, id.to_hex().as_bytes())?;
        Ok(id)
    }

    pub fn load(&self) -> State {
        fs::read(self.state_path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, s: &State) -> Result<(), UpdateError> {
        fs::create_dir_all(self.update_dir())?;
        let b = serde_json::to_vec_pretty(s).map_err(|e| UpdateError::Other(e.to_string()))?;
        write_atomic(&self.state_path(), &b)
    }
}

/// Write to a temp file beside `path`, then rename over it.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), UpdateError> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_id_is_made_once_and_kept() {
        let d = std::env::temp_dir().join(format!("fu-state-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let r = RunDir::new(&d);
        let a = r.install_id().unwrap();
        let b = r.install_id().unwrap();
        assert_eq!(a, b);
        assert_eq!(fs::read_to_string(d.join("install-id")).unwrap().len(), 32);
        let mut s = r.load();
        assert_eq!(s, State::default());
        s.keys_serial = 4;
        s.channel = ChannelSetting::Preview;
        s.feeds.insert(
            Channel::Preview,
            FeedSeen {
                generated: "2027-01-02T03:04:05Z".into(),
                etag: Some("\"x\"".into()),
            },
        );
        r.save(&s).unwrap();
        assert_eq!(r.load(), s);
        assert_eq!(
            r.load().min_generated(Channel::Preview),
            time::parse_rfc3339("2027-01-02T03:04:05Z")
        );
        let _ = fs::remove_dir_all(d);
    }
}
