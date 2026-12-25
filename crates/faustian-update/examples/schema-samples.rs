//! Writes sample documents for the schema check (`crates/faustian-update/tests/schema_check.py`):
//! a full feed and a `keys.json`, both signed with **test keys made here**, and one JSONL line of
//! every type. `cargo run -p faustian-update --example schema-samples -- <out dir>`

use std::collections::BTreeMap;

use faustian_update::UpdateError;
use faustian_update::download::{Event, Phase, Progress};
use faustian_update::feed::{
    Artifact, ArtifactKind, Channel, Delta, Feed, Pinned, Release, Target,
};
use faustian_update::install::Manager;
use faustian_update::progress;
use faustian_update::sign::SecretKey;
use semver::Version;
use serde_json::json;

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("out dir"));
    std::fs::create_dir_all(&out).unwrap();
    let root = SecretKey::generate_test("root-test").unwrap();
    let rel = SecretKey::generate_test("rel-test-2027").unwrap();

    let mut keys = json!({
        "v": 1, "serial": 3, "generated": "2027-01-01T00:00:00Z",
        "expires": "2028-01-01T00:00:00Z",
        "keys": [{"id": rel.id, "ed25519": rel.public().to_b64(), "notAfter": "2028-06-30", "channels": ["stable"]}],
        "revoked": ["rel-test-2026"],
    });
    root.sign_doc(&mut keys).unwrap();
    std::fs::write(
        out.join("keys.json"),
        serde_json::to_vec_pretty(&keys).unwrap(),
    )
    .unwrap();

    let sha = |c: &str| c.repeat(64);
    let mac = Artifact {
        kind: ArtifactKind::AppZip,
        url: "https://github.com/denizgolbas/faustian/releases/download/v3.0.1/Faustian-darwin-arm64.zip".into(),
        mirrors: vec!["https://mirror.example.invalid/Faustian-darwin-arm64.zip".into()],
        size: 92_000_000,
        sha256: sha("a"),
        files: Some(Pinned {
            url: "https://github.com/denizgolbas/faustian/releases/download/v3.0.1/files-darwin-arm64.json".into(),
            size: 4000,
            sha256: sha("b"),
        }),
        deltas: vec![Delta {
            from: Version::parse("3.0.0").unwrap(),
            url: "https://github.com/denizgolbas/faustian/releases/download/v3.0.1/delta-3.0.0-3.0.1-darwin-arm64.tar".into(),
            size: 9_000_000,
            sha256: sha("c"),
        }],
        mac_team: Some("ABCDE12345".into()),
    };
    let linux = Artifact {
        kind: ArtifactKind::AppTar,
        url: "https://github.com/denizgolbas/faustian/releases/download/v3.0.1/Faustian-linux-x64.tar.zst".into(),
        mirrors: vec![],
        size: 80_000_000,
        sha256: sha("d"),
        files: None,
        deltas: vec![],
        mac_team: None,
    };
    let mut targets = BTreeMap::new();
    targets.insert(Target::DarwinArm64, mac);
    targets.insert(Target::LinuxX64, linux.clone());
    let mut feed = Feed {
        v: 1,
        channel: Channel::Stable,
        seq: 42,
        generated: "2027-02-01T12:00:00Z".into(),
        expires: "2027-03-03T12:00:00Z".into(),
        releases: vec![
            Release {
                version: Version::parse("3.0.1").unwrap(),
                published: "2027-02-01T12:00:00Z".into(),
                notes_url: "https://github.com/denizgolbas/faustian/releases/tag/v3.0.1".into(),
                rollout: 0.1,
                pulled: false,
                critical: true,
                min_from: Some(Version::parse("3.0.0").unwrap()),
                major_gate: false,
                targets,
            },
            Release {
                version: Version::parse("3.0.0").unwrap(),
                published: "2027-01-20T12:00:00Z".into(),
                notes_url: "https://github.com/denizgolbas/faustian/releases/tag/v3.0.0".into(),
                rollout: 1.0,
                pulled: true,
                critical: false,
                min_from: None,
                major_gate: true,
                targets: [(Target::LinuxX64, linux)].into_iter().collect(),
            },
        ],
        sig: None,
    };
    feed.sign(&rel).unwrap();
    std::fs::write(
        out.join("feed.json"),
        serde_json::to_vec_pretty(&feed).unwrap(),
    )
    .unwrap();

    let p = |phase, eta| Progress {
        phase,
        done: 34_000_000,
        total: 92_000_000,
        rate_bps: 1_200_000,
        eta_s: eta,
        retries: 1,
        source: "full".into(),
        received: 35_000_000,
    };
    let mut lines = vec![
        json!({"v": 1, "type": "update.check", "ok": true, "channel": "stable", "installed": "3.0.0",
               "offer": "3.0.1", "state": "offer", "why": "newer", "consent": [], "critical": true,
               "intermediate": false, "source": "delta"}),
        json!({"v": 1, "type": "update.check", "ok": true, "channel": "stable", "installed": "3.1.0-beta.1",
               "offer": null, "state": "waiting", "until": "3.1.0-beta.1", "newest": "3.0.1"}),
        progress::progress_line(&p(Phase::Downloading, Some(48))),
        progress::progress_line(&p(Phase::Paused, None)),
        progress::event_line(&Event::AskMetered { left: 58_000_000 }).unwrap(),
        progress::event_line(&Event::Retry {
            chunk: 1,
            reason: "stall: no byte for 30 s".into(),
            attempt: 2,
            backoff_ms: 2000,
        })
        .unwrap(),
        progress::staged_line("3.0.1", "/tmp/run/update/3.0.1-darwin-arm64.zip", &sha("a")),
    ];
    for e in [
        UpdateError::Managed {
            manager: Manager::Snap,
        },
        UpdateError::NeedsConfirmation("x".into()),
        UpdateError::Cancelled,
        UpdateError::NoSpace { need: 2, free: 1 },
        UpdateError::BadSignature("x".into()),
        UpdateError::Stale("x".into()),
    ] {
        lines.push(progress::error_line(&e));
    }
    let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
    std::fs::write(out.join("progress.jsonl"), text).unwrap();
    println!("samples in {}", out.display());
}
