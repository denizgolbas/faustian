//! `fa-type-probe`: ED-S4-13's key → presented measurement in a GPUI window (lib.rs says what).
//! It shows a window, so it refuses to run anywhere but a GitHub-hosted runner.

#[cfg(target_os = "macos")]
mod mac;

/// What the run was asked for.
#[derive(Debug, Clone)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub struct Args {
    /// Where the result file (`faustian-bench/1`) goes.
    pub out: std::path::PathBuf,
    /// Fewer keys, for a smoke run.
    pub quick: bool,
}

fn parse(mut it: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut out = None;
    let mut quick = false;
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out" => out = Some(it.next().ok_or("--out needs a path")?.into()),
            "--quick" => quick = true,
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(Args {
        out: out.ok_or("--out is required")?,
        quick,
    })
}

fn main() {
    // Before anything else, and before any window: off a runner the probe does nothing.
    if !s4_type_probe::on_runner(|k| std::env::var(k).ok()) {
        eprintln!(
            "fa-type-probe: it shows a window, so it runs only on a GitHub-hosted runner \
             (GITHUB_ACTIONS=true, RUNNER_ENVIRONMENT=github-hosted); not running"
        );
        std::process::exit(s4_type_probe::REFUSED);
    }
    let args = match parse(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("fa-type-probe: {e}\nusage: fa-type-probe --out result.json [--quick]");
            std::process::exit(2);
        }
    };
    #[cfg(target_os = "macos")]
    mac::run(args);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = args;
        eprintln!(
            "fa-type-probe: macOS only for now (the present time comes from Metal's presented handler)"
        );
        std::process::exit(2);
    }
}
