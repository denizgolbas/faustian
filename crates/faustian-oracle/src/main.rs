//! `oracle`: v2's black-box hub tests, unchanged, against `--hub=node|rust`.
//!
//!   oracle discover --v2=<v2 repo> [--v2-commit=<sha>] [--jobs=N]   find the hub tests, write the manifest
//!   oracle verify   --v2=<v2 repo>                                    invariance check only
//!   oracle run      --hub=node|rust|v2 [--hub-bin=<path>] [--cli-bin=<faustian>] --v2=<v2 repo> [--out=<file>] [--jobs=N] [file …]
//!                   --cli-bin: the CLI lane (rfmv8x): v2's `node cli/faustian.js` runs this binary;
//!                   with no files named it runs the set's CLI tests (`*cli.test.js`); its failures
//!                   are in transit, so it exits 0 unless the set or the run is broken.
//!   oracle report   [--json] [--rust-skipped] [--baseline=<file>] <result.json> …
//!                                                                     per-hub percent and the transit table; with
//!                                                                     --baseline, red when the table grew (2mwct1)
//!   oracle baseline [--platform=linux-x86_64] [--source=<text>] <result.json> …
//!                                                                     print a new transit baseline from a run
//!   oracle rust-hub [--manifest-path=<Cargo.toml>]                    print the package building `faustiand` (cargo metadata), or nothing
//!
//! Common: --manifest=<path> (testing/oracle/manifest.json), --node=<node> (node on PATH).
//! Exit codes: 0 ok; 1 tests red (node/v2); 2 usage or setup error; 3 invariance broken.

use faustian_oracle::baseline::{self, Baseline};
use faustian_oracle::manifest::{self, Entry, Manifest, Role};
use faustian_oracle::report::{self, RunResult};
use faustian_oracle::run::{self, Evidence, FileResult, Hub, RunOpts, Status};
use faustian_oracle::{abs, parity, platform, repo_root};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

struct Args {
    opts: BTreeMap<String, String>,
    rest: Vec<String>,
}

impl Args {
    fn parse(it: impl Iterator<Item = String>) -> Self {
        let mut opts = BTreeMap::new();
        let mut rest = Vec::new();
        for a in it {
            if let Some(o) = a.strip_prefix("--") {
                match o.split_once('=') {
                    Some((k, v)) => opts.insert(k.to_string(), v.to_string()),
                    None => opts.insert(o.to_string(), "true".to_string()),
                };
            } else {
                rest.push(a);
            }
        }
        Args { opts, rest }
    }
    fn get(&self, k: &str) -> Option<&str> {
        self.opts.get(k).map(String::as_str)
    }
    fn path(&self, k: &str, default: PathBuf) -> PathBuf {
        self.get(k).map(PathBuf::from).unwrap_or(default)
    }
    fn jobs(&self) -> usize {
        self.get("jobs").and_then(|j| j.parse().ok()).unwrap_or(1)
    }
}

fn fail(code: u8, msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("oracle: {msg}");
    ExitCode::from(code)
}

fn manifest_path(a: &Args) -> PathBuf {
    a.path(
        "manifest",
        repo_root()
            .join("testing")
            .join("oracle")
            .join("manifest.json"),
    )
}

fn v2_ext(a: &Args) -> Result<PathBuf, String> {
    let root = a
        .get("v2")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("FAUSTIAN_ORACLE_V2").map(PathBuf::from))
        .ok_or("--v2=<v2 repo checkout> (or FAUSTIAN_ORACLE_V2) is required")?;
    let ext = root.join("extension");
    if !ext.join("test").join("run.js").is_file() {
        return Err(format!(
            "{}: not a v2 checkout (no extension/test/run.js)",
            root.display()
        ));
    }
    Ok(abs(&ext))
}

fn opts(a: &Args, hub: Hub, hub_bin: Option<PathBuf>, ext: PathBuf) -> RunOpts {
    let log_dir = a.path(
        "logs",
        std::env::temp_dir().join(format!(
            "faustian-oracle-{}-{}",
            hub.name(),
            std::process::id()
        )),
    );
    let expect_build = a
        .get("expect-build")
        .map(str::to_string)
        .unwrap_or_else(|| match hub {
            // What faustiand writes in its hub.json (crates/faustiand/src/daemon.rs).
            Hub::Rust => "dev".into(),
            _ => "node-sea".into(),
        });
    RunOpts {
        hub,
        hub_bin,
        cli_bin: a.get("cli-bin").map(PathBuf::from).map(|p| abs(&p)),
        expect_build,
        ext,
        preload: repo_root()
            .join("testing")
            .join("oracle")
            .join("preload.js"),
        node: a.get("node").unwrap_or("node").to_string(),
        jobs: a.jobs(),
        log_dir,
        sandbox_base: faustian_oracle::sandbox::base(),
    }
}

fn main() -> ExitCode {
    let mut it = std::env::args().skip(1);
    let cmd = it.next().unwrap_or_default();
    let a = Args::parse(it);
    match cmd.as_str() {
        "discover" => discover(&a),
        "verify" => verify(&a),
        "run" => run_cmd(&a),
        "report" => report_cmd(&a),
        "baseline" => baseline_cmd(&a),
        "rust-hub" => rust_hub_cmd(&a),
        _ => fail(
            2,
            "usage: oracle discover|verify|run|report|baseline|rust-hub (see crates/faustian-oracle/src/main.rs)",
        ),
    }
}

/// Runs every v2 test with nothing redirected and keeps the ones that started `remote/hub.js`.
fn discover(a: &Args) -> ExitCode {
    let ext = match v2_ext(a) {
        Ok(e) => e,
        Err(e) => return fail(2, e),
    };
    let commit = match a.get("v2-commit").map(str::to_string).or_else(|| {
        let out = std::process::Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(&ext)
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    }) {
        Some(c) => c,
        None => {
            return fail(
                2,
                "--v2-commit=<sha> is required when --v2 is not a git checkout",
            );
        }
    };
    let all = match run::all_v2_tests(&ext) {
        Ok(v) => v,
        Err(e) => return fail(2, e),
    };
    // The launch guard: files that touch an app-launching path are never run here (not verified
    // that they start the real app, nor fully that they don't). The scratch HOME protects data,
    // not the screen; the launch stub (sandbox.rs) also applies.
    let guard = match faustian_oracle::exclude::load(
        &a.path(
            "exclude",
            repo_root()
                .join("testing")
                .join("oracle")
                .join("discover-exclude.json"),
        ),
    ) {
        Ok(g) => g,
        Err(e) => return fail(2, e),
    };
    let to_run = match faustian_oracle::exclude::plan(&all, &guard) {
        Ok(r) => r,
        Err(e) => return fail(2, e),
    };
    for (f, e) in &guard.excluded {
        eprintln!("oracle: not run (launch guard): {f}: {}", e.why);
    }
    eprintln!(
        "oracle: discovering among {} v2 test files (nothing redirected, each in a scratch home)",
        to_run.len()
    );
    let results = run::run_files(&opts(a, Hub::V2, None, ext.clone()), &to_run);
    let mut hub_files: Vec<String> = results
        .iter()
        .filter(|r| r.hub_spawns > 0)
        .map(|r| format!("test/{}", r.file))
        .chain(
            guard
                .excluded
                .iter()
                .filter(|(_, e)| e.hub)
                .map(|(f, _)| format!("test/{f}")),
        )
        .collect();
    hub_files.sort();
    // A file that failed may have stopped before it started its hub: the set would be short.
    let broken: Vec<&FileResult> = results
        .iter()
        .filter(|r| r.status != Status::Green && r.hub_spawns == 0)
        .collect();
    for b in &broken {
        eprintln!(
            "oracle: {} failed without starting a hub ({} passed, {} failed): the set may be incomplete",
            b.file, b.passed, b.failed
        );
    }
    let mut files = Vec::new();
    let mut add = |path: String, role: Role| -> Result<(), String> {
        let sha256 = manifest::hash_file(&ext.join(&path))?;
        files.push(Entry { path, role, sha256 });
        Ok(())
    };
    let mut helpers: Vec<String> = [
        "test/run.js",
        "test/fakes.js",
        "test/machines-fakes.js",
        "test/stub-agent.js",
        // Loaded by agent-browser.test.js from outside test/.
        "../build/frame/faustian-browser.js",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    if let Ok(rd) = std::fs::read_dir(ext.join("test").join("fixtures")) {
        let mut fx: Vec<String> = rd
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_file())
            .map(|e| format!("test/fixtures/{}", e.file_name().to_string_lossy()))
            .collect();
        fx.sort();
        helpers.extend(fx);
    }
    for f in hub_files {
        if let Err(e) = add(f, Role::Hub) {
            return fail(2, e);
        }
    }
    for f in helpers {
        if ext.join(&f).is_file()
            && let Err(e) = add(f, Role::Helper)
        {
            return fail(2, e);
        }
    }
    if let Err(e) = add("test/remote-vectors.json".into(), Role::Golden) {
        return fail(2, e);
    }
    let path = manifest_path(a);
    let old = Manifest::load(&path).ok();
    let m = Manifest {
        oracle: 1,
        v2_commit: commit,
        discovered_by: format!(
            "oracle discover on {} (every v2 *.test.js but -live, nothing redirected; a file is a hub test when it starts remote/hub.js)",
            platform()
        ),
        files,
        quarantine: old
            .as_ref()
            .map(|o| o.quarantine.clone())
            .unwrap_or_default(),
        registered: old
            .as_ref()
            .map(|o| o.registered.clone())
            .unwrap_or_default(),
        not_equivalent: old.map(|o| o.not_equivalent).unwrap_or_default(),
    };
    let n = m.hub_tests().count();
    let differs = manifest::against_pinned(
        &m,
        faustian_oracle::pinned::FILES,
        faustian_oracle::pinned::HUB_TESTS,
    );
    if !differs.is_empty() {
        eprintln!(
            "oracle: the set differs from crates/faustian-oracle/src/pinned.rs; if this is right, put this there:"
        );
        for e in &m.files {
            let role = match e.role {
                Role::Hub => "hub",
                Role::Helper => "helper",
                Role::Golden => "golden",
            };
            eprintln!("    (\"{role}\", \"{}\"),", e.path);
        }
    }
    // A file that broke before it could start its hub makes the set uncertain: the committed
    // manifest is left alone and the result goes next to it for a person to look at.
    let target = if broken.is_empty() {
        path.clone()
    } else {
        path.with_extension("json.new")
    };
    if let Err(e) = m.save(&target) {
        return fail(2, e);
    }
    eprintln!("oracle: {n} hub tests → {}", target.display());
    if broken.is_empty() {
        ExitCode::SUCCESS
    } else {
        fail(1, "some files broke: manifest.json was not changed")
    }
}

fn load(a: &Args) -> Result<(Manifest, PathBuf), String> {
    Ok((Manifest::load(&manifest_path(a))?, v2_ext(a)?))
}

fn verify(a: &Args) -> ExitCode {
    let (m, ext) = match load(a) {
        Ok(x) => x,
        Err(e) => return fail(2, e),
    };
    let problems = manifest::verify(&m, &ext);
    for p in &problems {
        eprintln!("oracle: RED {}: {}", p.path, p.problem);
    }
    if problems.is_empty() {
        eprintln!(
            "oracle: {} files unchanged from v2 {}; quarantine empty",
            m.files.len(),
            m.v2_commit
        );
        ExitCode::SUCCESS
    } else {
        ExitCode::from(3)
    }
}

fn run_cmd(a: &Args) -> ExitCode {
    let hub = match Hub::parse(a.get("hub").unwrap_or("")) {
        Ok(h) => h,
        Err(e) => return fail(2, e),
    };
    let (m, ext) = match load(a) {
        Ok(x) => x,
        Err(e) => return fail(2, e),
    };
    let hub_bin = a.get("hub-bin").map(PathBuf::from).map(|p| abs(&p));
    if let Some(b) = &hub_bin
        && !b.is_file()
    {
        return fail(2, format!("--hub-bin: {} is not a file", b.display()));
    }
    let cli_bin = a.get("cli-bin").map(PathBuf::from).map(|p| abs(&p));
    if let Some(b) = &cli_bin
        && !b.is_file()
    {
        return fail(2, format!("--cli-bin: {} is not a file", b.display()));
    }
    if hub == Hub::Node && hub_bin.is_none() {
        return fail(
            2,
            "--hub=node needs --hub-bin=<faustiand> (the Node SEA; testing/oracle/build-sea.sh)",
        );
    }
    let invariance = manifest::verify(&m, &ext);
    for p in &invariance {
        eprintln!("oracle: RED (invariance) {}: {}", p.path, p.problem);
    }
    let files: Vec<String> = if a.rest.is_empty() && cli_bin.is_some() {
        // The CLI lane: the set's CLI tests.
        m.hub_tests()
            .filter(|f| f.ends_with("cli.test.js"))
            .map(str::to_string)
            .collect()
    } else if a.rest.is_empty() {
        m.hub_tests().map(str::to_string).collect()
    } else {
        a.rest
            .iter()
            .map(|f| {
                if f.contains('/') {
                    f.clone()
                } else {
                    format!("test/{f}")
                }
            })
            .collect()
    };
    // On a developer's machine the files the rules keep to CI are never run, named or not.
    let (files, held) = faustian_oracle::local::split(
        files,
        faustian_oracle::local::in_ci(|k| std::env::var(k).ok()),
        Some(&ext),
    );
    for (f, why) in &held {
        eprintln!("oracle: not run here: {f}: {why}");
    }
    let held = held.into_iter().map(|(f, why)| FileResult {
        file: f.rsplit('/').next().unwrap_or(&f).to_string(),
        status: Status::Transit,
        passed: 0,
        failed: 0,
        exit: None,
        seconds: 0,
        hub_spawns: 0,
        evidence: Evidence::default(),
        failures: Vec::new(),
        note: Some(format!("not run outside CI: {why}")),
    });
    let mut results = if hub == Hub::Rust && hub_bin.is_none() {
        // No Rust hub yet (2mwct1): every file is in transit, nothing is run.
        files
            .iter()
            .map(|f| FileResult {
                file: f.rsplit('/').next().unwrap_or(f).to_string(),
                status: Status::Transit,
                passed: 0,
                failed: 0,
                exit: None,
                seconds: 0,
                hub_spawns: 0,
                evidence: Evidence::default(),
                failures: Vec::new(),
                note: Some("no Rust hub binary yet (2mwct1)".into()),
            })
            .collect()
    } else {
        eprintln!(
            "oracle: hub={} {} ({} files, {} at a time)",
            hub.name(),
            hub_bin
                .as_deref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "v2 remote/hub.js".into()),
            files.len(),
            a.jobs()
        );
        let mut results = run::run_files(&opts(a, hub, hub_bin.clone(), ext), &files);
        run::not_equivalent(&mut results, hub, &m.not_equivalent);
        results
    };
    results.extend(held);
    let result = RunResult {
        oracle: 1,
        hub,
        hub_bin: hub_bin.map(|p| p.display().to_string()),
        cli_bin: cli_bin.as_ref().map(|p| p.display().to_string()),
        platform: platform(),
        v2_commit: m.v2_commit.clone(),
        invariance,
        files: results,
    };
    let out = a.path(
        "out",
        PathBuf::from(format!("oracle-{}-{}.json", hub.name(), platform())),
    );
    if let Err(e) = std::fs::write(
        &out,
        serde_json::to_string_pretty(&result).unwrap_or_default() + "\n",
    ) {
        return fail(2, format!("{}: {e}", out.display()));
    }
    if cli_bin.is_some() {
        eprint!("{}", report::cli_text(&result));
        eprintln!("oracle: wrote {}", out.display());
        // The CLI lane: red only for what is red in every lane (a launch, a refused home).
        return if !result.invariance.is_empty() {
            ExitCode::from(3)
        } else if result.files.iter().any(|f| f.status == Status::Red) {
            ExitCode::from(1)
        } else {
            ExitCode::SUCCESS
        };
    }
    let rep = report::build(&m, std::slice::from_ref(&result), None, false);
    eprint!("{}", report::text(&rep));
    eprintln!("oracle: wrote {}", out.display());
    if !result.invariance.is_empty() {
        return ExitCode::from(3);
    }
    let red = result.files.iter().any(|f| f.status == Status::Red);
    let short = rep.hubs.first().is_some_and(|h| !h.not_run.is_empty());
    if hub != Hub::Rust && (red || short) {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

/// Prints the package that builds the `faustiand` bin (empty when there is none).
fn rust_hub_cmd(a: &Args) -> ExitCode {
    match faustian_oracle::rusthub::find(a.get("manifest-path").map(Path::new)) {
        Ok(p) => {
            println!("{}", p.unwrap_or_default());
            ExitCode::SUCCESS
        }
        Err(e) => fail(2, e),
    }
}

/// The result files named on the command line.
fn load_results(a: &Args) -> Result<Vec<RunResult>, String> {
    a.rest
        .iter()
        .map(|f| {
            std::fs::read_to_string(f)
                .map_err(|e| e.to_string())
                .and_then(|t| serde_json::from_str::<RunResult>(&t).map_err(|e| e.to_string()))
                .map_err(|e| format!("{f}: {e}"))
        })
        .collect()
}

/// The oracle set as file names, as the report and the baseline name them.
fn set_names(m: &Manifest) -> Vec<String> {
    m.hub_tests()
        .map(|p| p.rsplit('/').next().unwrap_or(p).to_string())
        .collect()
}

fn report_cmd(a: &Args) -> ExitCode {
    let m = match Manifest::load(&manifest_path(a)) {
        Ok(m) => m,
        Err(e) => return fail(2, e),
    };
    let results = match load_results(a) {
        Ok(r) => r,
        Err(e) => return fail(2, e),
    };
    let set = set_names(&m);
    let base = match a.get("baseline") {
        None => None,
        Some(path) => match std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str::<Baseline>(&t).map_err(|e| e.to_string()))
        {
            Ok(b) => Some(b),
            Err(e) => return fail(2, format!("{path}: {e}")),
        },
    };
    let parity_path = a.path(
        "parity",
        repo_root().join("acceptance").join("v2-parity.yaml"),
    );
    let parity = std::fs::read_to_string(Path::new(&parity_path))
        .ok()
        .map(|y| parity::parse(&y, &set));
    let mut rep = report::build(&m, &results, parity, a.get("rust-skipped").is_some());
    rep.baseline = base.map(|b| baseline::compare(&b, &results, &set));
    if a.get("json").is_some() {
        println!("{}", serde_json::to_string_pretty(&rep).unwrap_or_default());
    } else {
        print!("{}", report::text(&rep));
    }
    // No node result is not a pass: the node lane is the measure.
    let bad = !rep.hubs.iter().any(|h| h.hub == Hub::Node)
        || rep
            .hubs
            .iter()
            .any(|h| !h.invariance_ok || (h.hub != Hub::Rust && !h.ok))
        // The transit table grew (2mwct1).
        || rep.baseline.as_ref().is_some_and(|c| !c.worse.is_empty());
    if bad {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

/// Prints a new transit baseline (2mwct1) from a node and a rust result of one platform.
fn baseline_cmd(a: &Args) -> ExitCode {
    let m = match Manifest::load(&manifest_path(a)) {
        Ok(m) => m,
        Err(e) => return fail(2, e),
    };
    let results = match load_results(a) {
        Ok(r) => r,
        Err(e) => return fail(2, e),
    };
    let platform = a.get("platform").unwrap_or("linux-x86_64");
    let source = a.get("source").unwrap_or("");
    match baseline::take(&results, &set_names(&m), platform, source) {
        Ok(b) => {
            println!("{}", serde_json::to_string_pretty(&b).unwrap_or_default());
            ExitCode::SUCCESS
        }
        Err(e) => fail(2, e),
    }
}
