//! The client's local state under the run folder `R/run` (plan/08-deep §3.8, §3.9):
//!
//! - `install-id`: 32 hex characters, made once, never sent anywhere (the rollout bucket);
//! - `update/state.json`: the channel setting, the replay floors (highest `keys.json` serial,
//!   newest feed `seq` and `generated` per channel, with its ETag for `If-None-Match`) and the
//!   versions this install marked bad. A missing file is a first run; a file that cannot be read
//!   or parsed is an error (`bad-state`) and nothing is checked until it is repaired, so the
//!   floors are never silently reset;
//! - `update/<version>-<target>.<ext>.part` and `.part.json`: a download in progress.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use semver::Version;
use serde::{Deserialize, Serialize};

use crate::UpdateError;
use crate::feed::{Channel, Floor};
use crate::policy::{ChannelSetting, InstallId};
use crate::time;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedSeen {
    #[serde(default)]
    pub seq: u64,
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
    pub fn floor(&self, c: Channel) -> Option<Floor> {
        let f = self.feeds.get(&c)?;
        Some(Floor {
            seq: f.seq,
            generated: time::parse_rfc3339(&f.generated)?,
        })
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

    /// The saved state. A missing file is a first run (the default state); anything else that
    /// cannot be read or parsed fails closed with `bad-state`.
    pub fn load(&self) -> Result<State, UpdateError> {
        let p = self.state_path();
        let bad = |d: String| {
            UpdateError::BadState(format!(
                "{}: {d}; no update check until it is repaired (removing it also forgets the replay floors)",
                p.display()
            ))
        };
        let b = match fs::read(&p) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(State::default()),
            Err(e) => return Err(bad(e.to_string())),
        };
        let s: State = serde_json::from_slice(&b).map_err(|e| bad(e.to_string()))?;
        for (c, f) in &s.feeds {
            if time::parse_rfc3339(&f.generated).is_none() {
                return Err(bad(format!("bad generated for {c}: {:?}", f.generated)));
            }
        }
        Ok(s)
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
        let mut s = r.load().unwrap();
        assert_eq!(s, State::default());
        s.keys_serial = 4;
        s.channel = ChannelSetting::Preview;
        s.feeds.insert(
            Channel::Preview,
            FeedSeen {
                seq: 7,
                generated: "2027-01-02T03:04:05Z".into(),
                etag: Some("\"x\"".into()),
            },
        );
        r.save(&s).unwrap();
        assert_eq!(r.load().unwrap(), s);
        assert_eq!(
            r.load().unwrap().floor(Channel::Preview),
            Some(Floor {
                seq: 7,
                generated: time::parse_rfc3339("2027-01-02T03:04:05Z").unwrap()
            })
        );
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn a_corrupt_state_file_fails_closed() {
        let d = std::env::temp_dir().join(format!("fu-state-bad-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let r = RunDir::new(&d);
        let mut s = State {
            keys_serial: 9,
            ..State::default()
        };
        s.feeds.insert(
            Channel::Stable,
            FeedSeen {
                seq: 3,
                generated: "2027-01-02T03:04:05Z".into(),
                etag: None,
            },
        );
        r.save(&s).unwrap();
        let p = d.join("update/state.json");
        for junk in [
            &b"{\"keysSerial\": 9,"[..],
            b"",
            b"\xff\xfe",
            b"{\"keysSerial\": \"nine\"}",
            b"{\"feeds\": {\"stable\": {\"seq\": 3, \"generated\": \"yesterday\"}}}",
        ] {
            fs::write(&p, junk).unwrap();
            assert!(
                matches!(r.load(), Err(UpdateError::BadState(_))),
                "{:?}",
                String::from_utf8_lossy(junk)
            );
        }
        // A folder where the file should be: unreadable, also an error.
        fs::remove_file(&p).unwrap();
        fs::create_dir(&p).unwrap();
        assert!(matches!(r.load(), Err(UpdateError::BadState(_))));
        let _ = fs::remove_dir_all(d);
    }
}
