//! Is there a Rust hub to run the oracle against? A Rust hub is any workspace package with a bin
//! target named `faustiand`, as `cargo metadata` reports it: an explicit `[[bin]]` anywhere in the
//! manifest, or a package named `faustiand` with an implicit `src/main.rs`. The CI rust lane runs
//! only when this finds one; otherwise it reports "no Rust hub binary yet: skipped".

use std::path::Path;
use std::process::Command;

pub const BIN: &str = "faustiand";

/// The package that builds the `faustiand` bin, from `cargo metadata --format-version 1` JSON.
pub fn from_metadata(json: &str) -> Result<Option<String>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let packages = v["packages"]
        .as_array()
        .ok_or("cargo metadata: no packages array")?;
    Ok(packages.iter().find_map(|p| {
        let is_hub = p["targets"].as_array()?.iter().any(|t| {
            t["name"] == BIN
                && t["kind"]
                    .as_array()
                    .is_some_and(|k| k.iter().any(|k| k == "bin"))
        });
        is_hub.then(|| p["name"].as_str().unwrap_or_default().to_string())
    }))
}

/// Runs `cargo metadata --no-deps` on `manifest` (the current workspace when None).
pub fn find(manifest: Option<&Path>) -> Result<Option<String>, String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut cmd = Command::new(cargo);
    cmd.args(["metadata", "--no-deps", "--format-version", "1"]);
    if let Some(m) = manifest {
        cmd.arg("--manifest-path").arg(m);
    }
    let out = cmd.output().map_err(|e| format!("cargo metadata: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    from_metadata(&String::from_utf8_lossy(&out.stdout))
}
