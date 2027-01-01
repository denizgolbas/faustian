//! Containers, read with the container engine's own program (HUB-34, xxn13c): docker, or
//! podman where there is no docker, found as terminals' programs are ([`engine`]). The hub talks
//! to no engine socket itself: `docker.containers` runs `ps` and reads its lines, and
//! `docker.shell` opens `exec -it` in a terminal ([`crate::term::Terms::open_docker`]). What they
//! reach is the engine the hub's environment names (`DOCKER_HOST`, the current docker context).
//!
//! `docker ps --format '{{json .}}'` says a container in docker's words (`ID`, `Names` as one
//! string, `Labels` and `Ports` as text); podman's in its own (`Id`, `Names` as a list, `Labels`
//! as a map, `Ports` as a list, `ExitCode`). [`row`] reads either into v2's row
//! (`docker/service.js` `short`): `{id, name, image, state, status, health?, exitCode?, ports,
//! project?, service?}`.

use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::time::Duration;

/// How long `ps` may take: an engine that does not answer (a stopped Docker Desktop) is said so.
const PS_LIMIT: Duration = Duration::from_secs(15);

/// The engine's program: docker, else podman; none when neither is installed.
pub fn engine() -> Option<PathBuf> {
    faustian_agent::which("docker").or_else(|| faustian_agent::which("podman"))
}

/// Why the containers could not be read.
#[derive(Debug)]
pub enum PsError {
    /// Neither docker nor podman is installed.
    NoEngine,
    /// The program ran and failed (the engine is not running, say): its first line of error.
    Failed(String),
}

/// `docker.containers {project?, all?}`: the containers, stopped ones too unless `all` is false,
/// only `project`'s (its compose project) when given.
pub async fn containers(all: bool, project: Option<&str>) -> Result<Vec<Value>, PsError> {
    let program = engine().ok_or(PsError::NoEngine)?;
    let mut cmd = tokio::process::Command::new(&program);
    cmd.arg("ps");
    if all {
        cmd.arg("--all");
    }
    cmd.args(["--no-trunc", "--format", "{{json .}}"])
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true);
    if let Some(path) = faustian_agent::program_path() {
        cmd.env("PATH", path);
    }
    let out = match tokio::time::timeout(PS_LIMIT, cmd.output()).await {
        Ok(Ok(out)) => out,
        Ok(Err(e)) => return Err(PsError::Failed(e.to_string())),
        Err(_) => {
            return Err(PsError::Failed(format!(
                "{} ps gave no answer in {} s",
                name_of(&program),
                PS_LIMIT.as_secs()
            )));
        }
    };
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let first = err.lines().map(str::trim).find(|l| !l.is_empty());
        return Err(PsError::Failed(first.map_or_else(
            || format!("{} ps ended with {}", name_of(&program), out.status),
            |l| l.chars().take(300).collect(),
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
        .flat_map(|v| match v {
            // Podman's `--format json` is one list; its template form one object per line.
            Value::Array(list) => list,
            one => vec![one],
        })
        .filter_map(|c| row(&c))
        .filter(|r| project.is_none_or(|p| r["project"] == p))
        .collect())
}

fn name_of(program: &std::path::Path) -> String {
    program
        .file_stem()
        .map_or_else(|| "docker".into(), |n| n.to_string_lossy().into_owned())
}

/// One container's row from docker's or podman's words; none without an id or a name.
pub fn row(c: &Value) -> Option<Value> {
    let id = c["ID"].as_str().or_else(|| c["Id"].as_str())?;
    let name = match &c["Names"] {
        Value::String(s) => s.split(',').next().unwrap_or_default().to_string(),
        Value::Array(list) => list.first()?.as_str()?.to_string(),
        _ => return None,
    };
    if name.is_empty() {
        return None;
    }
    let status = c["Status"].as_str().unwrap_or_default().to_string();
    let state = c["State"].as_str().unwrap_or_default().to_ascii_lowercase();
    let mut row = json!({
        "id": id.chars().take(12).collect::<String>(),
        "name": name,
        "image": c["Image"].as_str().unwrap_or_default(),
        "state": state,
        "status": status,
        "ports": ports(&c["Ports"]),
    });
    if let Some(h) = health(&status) {
        row["health"] = json!(h);
    }
    if state == "exited" {
        let code = c["ExitCode"].as_i64().or_else(|| exit_code(&status));
        if let Some(code) = code {
            row["exitCode"] = json!(code);
        }
    }
    let labels = labels(&c["Labels"]);
    for (key, field) in [
        ("com.docker.compose.project", "project"),
        ("com.docker.compose.service", "service"),
    ] {
        if let Some(v) = labels
            .get(key)
            .and_then(Value::as_str)
            .filter(|v| !v.is_empty())
        {
            row[field] = json!(v);
        }
    }
    Some(row)
}

/// The health a status line ends with: "Up 2 hours (healthy)", "(health: starting)".
fn health(status: &str) -> Option<&'static str> {
    if status.contains("(unhealthy)") {
        Some("unhealthy")
    } else if status.contains("(healthy)") {
        Some("healthy")
    } else if status.contains("(health: starting)") || status.contains("(starting)") {
        Some("starting")
    } else {
        None
    }
}

/// The code in "Exited (137) 3 hours ago".
fn exit_code(status: &str) -> Option<i64> {
    let rest = status.strip_prefix("Exited (")?;
    rest.split(')').next()?.trim().parse().ok()
}

/// Labels as docker gives them ("k=v,k2=v2") or podman (a map).
fn labels(v: &Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m.clone(),
        Value::String(s) => s
            .split(',')
            .filter_map(|kv| kv.split_once('='))
            .map(|(k, v)| (k.trim().to_string(), json!(v.trim())))
            .collect(),
        _ => Map::new(),
    }
}

/// Published ports as v2 lists them, "8080→80/tcp", each once: docker's text
/// ("0.0.0.0:8080->80/tcp, :::8080->80/tcp") or podman's list. Unpublished ones are left out.
fn ports(v: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |p: String| {
        if !out.contains(&p) {
            out.push(p);
        }
    };
    match v {
        Value::String(s) => {
            for part in s.split(',').map(str::trim) {
                let Some((host, inside)) = part.split_once("->") else {
                    continue;
                };
                let public = host.rsplit(':').next().unwrap_or(host);
                if !public.is_empty() {
                    add(format!("{public}→{inside}"));
                }
            }
        }
        Value::Array(list) => {
            for p in list {
                let (Some(public), Some(inside)) =
                    (p["host_port"].as_u64(), p["container_port"].as_u64())
                else {
                    continue;
                };
                if public == 0 {
                    continue;
                }
                let proto = p["protocol"].as_str().unwrap_or("tcp");
                add(format!("{public}→{inside}/{proto}"));
            }
        }
        _ => {}
    }
    out
}
