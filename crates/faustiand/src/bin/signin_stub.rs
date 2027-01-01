//! `faustian-signin-stub`: a test stand-in for an agent's sign-in program. The tests copy it into
//! a temporary folder of programs under a tool's program name (`codex`, `gemini`, `grok`,
//! `opencode`, `agy`, `claude`), where the hub's program search finds it; no real tool, account
//! or home is used.
//!
//! What it does, as the name it was started as:
//! - its folder is the one the tool's variable names (`CODEX_HOME`, `GEMINI_CLI_HOME`,
//!   `GROK_HOME`, `XDG_DATA_HOME`, `CLAUDE_CONFIG_DIR`; none for `agy`). A folder outside the test's temporary root
//!   (the folder above its own) fails it (code 3): it never writes in a real home;
//! - it writes `stub-seen.txt` there (for `agy`, in the temporary root): its arguments, one per
//!   line, after `args:`, and `var:` with the variable's value;
//! - it writes the tool's sign-in file there, empty (`auth.json`, `.gemini/oauth_creds.json`,
//!   `opencode/auth.json`), as a sign-in would;
//! - it says "signed in" and waits for its input to end, as a sign-in left open does.
//!
//! As `claude` it signs in in a way the folder's `.claude.json` does not show (as a key the
//! system keeps is not shown there): it writes `settings.json` with an `apiKeyHelper`, which the
//! stand-in agent (`faustian-acp-stub`) takes as an API key, and ends at once with code 0, as
//! Claude Code left after its sign-in does.
//!
//! As `docker` or `podman` it stands in for the container engine's program (`docker.shell`): it
//! writes `engine-seen.txt` in the temporary root (its name, then its arguments, one per line),
//! says "in the container" and ends with code 0. Asked `ps`, it says its containers instead, one
//! JSON object per line in that engine's own words (docker's: two, one of them stopped, left
//! out without `--all`; podman's: one), or, with `engine-fails` in the temporary root, fails as
//! an engine that is not running does.

use std::io::Read;
use std::path::{Path, PathBuf};

fn main() {
    let exe = std::env::current_exe().expect("its own path");
    let name = exe
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_string();
    // The temporary root: the folder above the folder of programs it is in.
    let root = exe
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .expect("a folder above its own");
    if name == "docker" || name == "podman" {
        let seen: Vec<String> = std::iter::once(name.clone())
            .chain(std::env::args().skip(1))
            .collect();
        std::fs::write(root.join("engine-seen.txt"), seen.join("\n") + "\n")
            .expect("engine-seen.txt");
        if seen.get(1).map(String::as_str) == Some("ps") {
            if root.join("engine-fails").exists() {
                eprintln!(
                    "Cannot connect to the Docker daemon at unix:///var/run/docker.sock. Is the docker daemon running?"
                );
                std::process::exit(1);
            }
            let all = seen.iter().any(|a| a == "--all");
            for (running, line) in containers(&name) {
                if running || all {
                    println!("{line}");
                }
            }
            return;
        }
        println!("in the container");
        return;
    }
    let (var, file) = match name.as_str() {
        "codex" => (Some("CODEX_HOME"), Some("auth.json")),
        "grok" => (Some("GROK_HOME"), Some("auth.json")),
        "gemini" => (Some("GEMINI_CLI_HOME"), Some(".gemini/oauth_creds.json")),
        "opencode" => (Some("XDG_DATA_HOME"), Some("opencode/auth.json")),
        "agy" => (None, None),
        "claude" => (Some("CLAUDE_CONFIG_DIR"), None),
        other => {
            eprintln!("faustian-signin-stub: no tool {other:?}");
            std::process::exit(2);
        }
    };
    let value = var.map(|v| std::env::var_os(v).map(PathBuf::from));
    // Each as the system resolves it (macOS's /tmp is /private/tmp).
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let folder = match value {
        None => root.clone(),
        Some(Some(dir)) if real(&dir).starts_with(real(&root)) => dir,
        Some(found) => {
            eprintln!(
                "faustian-signin-stub: {} is {found:?}, not under the test's root {}",
                var.unwrap_or_default(),
                root.display()
            );
            std::process::exit(3);
        }
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seen = format!(
        "args:\n{}\nvar: {}\n",
        args.join("\n"),
        var.map(|_| folder.display().to_string())
            .unwrap_or_default()
    );
    std::fs::create_dir_all(&folder).expect("its folder");
    std::fs::write(folder.join("stub-seen.txt"), seen).expect("stub-seen.txt");
    if let Some(f) = file {
        let path = folder.join(f);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("its sign-in's folder");
        std::fs::write(path, "").expect("its sign-in file");
    }
    println!("signed in");
    if name == "claude" {
        let key = r#"{"apiKeyHelper": "echo stub-key"}"#;
        std::fs::write(folder.join("settings.json"), key).expect("settings.json");
        return;
    }
    let _ = std::io::stdin().read_to_end(&mut Vec::new());
}

/// The stand-in engine's containers, as `ps --format '{{json .}}'` says them: whether each runs,
/// and its line.
fn containers(engine: &str) -> Vec<(bool, &'static str)> {
    if engine == "podman" {
        return vec![(
            true,
            r#"{"Id":"5c4d3e2f1a0b9c8d7e6f5a4b3c2d1e0f9a8b7c6d5e4f3a2b1c0d9e8f7a6b5c4d","Image":"docker.io/library/nginx:latest","Names":["site-web-1"],"Labels":{"com.docker.compose.project":"site","com.docker.compose.service":"web"},"Ports":[{"host_ip":"","container_port":80,"host_port":8080,"range":1,"protocol":"tcp"}],"State":"running","Status":"Up 5 minutes","ExitCode":0,"Exited":false}"#,
        )];
    }
    vec![
        (
            true,
            r#"{"Command":"\"docker-entrypoint.s…\"","CreatedAt":"2027-01-01 10:00:00 +0300 +03","ID":"3f2a9c1b4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6b7c8d9e0f1a","Image":"postgres:16","Labels":"com.docker.compose.project=shop,com.docker.compose.service=db,com.docker.compose.oneoff=False","Names":"shop-db-1","Ports":"0.0.0.0:5432->5432/tcp, :::5432->5432/tcp, 9187/tcp","State":"running","Status":"Up 2 hours (healthy)"}"#,
        ),
        (
            false,
            r#"{"Command":"\"sh\"","CreatedAt":"2027-01-01 09:00:00 +0300 +03","ID":"9b8a7c6d5e4f3a2b1c0d9e8f7a6b5c4d3e2f1a0b9c8d7e6f5a4b3c2d1e0f9a8b","Image":"busybox","Labels":"","Names":"old-job","Ports":"","State":"exited","Status":"Exited (137) 3 hours ago"}"#,
        ),
    ]
}
