//! The grants table, from `schema/hub/grants.json` (plan/12 §6, ED-M1-39).
//!
//! An op row names the grant a caller must hold; this file says what each grant is and whether
//! an agent inside Faustian holds it: `default` (every agent), `byUser` (only a chat the user
//! gave it to) or `never`. It is generated as a section at the end of four files the other
//! generators make (the op table's Rust file, proto.js, protocol.ts, protocol.md), so the hub,
//! the CLI and `faustian-mcp` read the grants beside the ops:
//!
//! - `GRANTS`, `AGENT_GRANTS` (what an agent holds unless the user changes it);
//! - `refusal(op, grants, agent)`: why a caller may not call an op, or nothing. The rule and its
//!   words are v2's (`remote/agents.js` `refusal()`); `schema/tools/ops-parity.test.js` holds the
//!   two together.

use crate::ir::Op;
use serde_json::Value;
use std::fmt::Write as _;
use std::path::Path;

const FILE: &str = "hub/grants.json";
const AGENTS: &[&str] = &["default", "byUser", "never"];

pub struct Grant {
    pub name: String,
    pub since: String,
    /// default, byUser or never.
    pub agents: String,
    pub description: String,
}

pub fn load(root: &Path, ops: &[Op]) -> Result<Vec<Grant>, String> {
    let at = format!("schema/{FILE}");
    let text = std::fs::read_to_string(root.join("schema").join(FILE))
        .map_err(|e| format!("{at}: {e}"))?;
    let doc: Value = serde_json::from_str(&text).map_err(|e| format!("{at}: {e}"))?;
    let rows = doc
        .get("grants")
        .and_then(Value::as_array)
        .ok_or(format!("{at}: no grants"))?;
    let mut grants: Vec<Grant> = Vec::new();
    for row in rows {
        let row = row
            .as_object()
            .ok_or(format!("{at}: a grant is not an object"))?;
        let s = |k: &str| {
            row.get(k)
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or(format!("{at}: a grant has no {k}"))
        };
        let name = s("name")?;
        for k in row.keys() {
            if !["name", "since", "agents", "description"].contains(&k.as_str()) {
                return Err(format!("{at} {name}: unknown field {k}"));
            }
        }
        let grant = Grant {
            since: s("since")?,
            agents: s("agents")?,
            description: s("description")?,
            name,
        };
        if grant.since != "v2" && grant.since != "v3" {
            return Err(format!("{at} {}: since must be v2 or v3", grant.name));
        }
        if !AGENTS.contains(&grant.agents.as_str()) {
            return Err(format!(
                "{at} {}: agents must be default, byUser or never",
                grant.name
            ));
        }
        if grants.iter().any(|g| g.name == grant.name) {
            return Err(format!("{at}: {} twice", grant.name));
        }
        grants.push(grant);
    }
    // Every grant an op names is in the table, and the table has no grant that no op names.
    let mut used: Vec<&str> = Vec::new();
    for op in ops {
        for key in ["grant", "agentGrant"] {
            if let Some(g) = op.row.get(key).and_then(Value::as_str) {
                if !grants.iter().any(|x| x.name == g) {
                    return Err(format!("{}: {key} {g} is not in schema/{FILE}", op.name));
                }
                used.push(g);
            }
        }
    }
    for g in &grants {
        if !used.contains(&g.name.as_str()) {
            return Err(format!("{at}: no op needs {}", g.name));
        }
    }
    Ok(grants)
}

fn agent_grants(grants: &[Grant]) -> Vec<&str> {
    grants
        .iter()
        .filter(|g| g.agents == "default")
        .map(|g| g.name.as_str())
        .collect()
}

fn rust(grants: &[Grant]) -> String {
    let mut o = String::from(
        "\n// ---- schema/hub/grants.json (xtask/src/grants.rs)\n\n/// Whether an agent inside Faustian holds a grant.\n#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum AgentsHold {\n    /// Every agent does.\n    Default,\n    /// Only a chat the user gave it to.\n    ByUser,\n    /// No agent can be given it.\n    Never,\n}\n\n/// One grant (schema/hub/grants.json).\n#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub struct GrantInfo {\n    pub name: &'static str,\n    pub since: &'static str,\n    pub agents: AgentsHold,\n    pub description: &'static str,\n}\n\n/// Every grant an op names.\npub const GRANTS: &[GrantInfo] = &[\n",
    );
    for g in grants {
        let hold = match g.agents.as_str() {
            "default" => "Default",
            "byUser" => "ByUser",
            _ => "Never",
        };
        let _ = writeln!(
            o,
            "    GrantInfo {{ name: {:?}, since: {:?}, agents: AgentsHold::{hold}, description: {:?} }},",
            g.name, g.since, g.description
        );
    }
    let list: Vec<String> = agent_grants(grants)
        .iter()
        .map(|g| format!("{g:?}"))
        .collect();
    let _ = write!(
        o,
        "];\n\n/// What an agent inside Faustian holds unless the user changes it.\npub const AGENT_GRANTS: &[&str] = &[{}];\n\n/// The grant of this name.\npub fn grant(name: &str) -> Option<&'static GrantInfo> {{\n    GRANTS.iter().find(|g| g.name == name)\n}}\n\n/// Why a caller that holds `grants` may not call `op`, or `None` when it may. `agent`: the\n/// caller is an agent inside Faustian (a chat's token). The rule and the words are v2's\n/// (remote/agents.js refusal()); what `agentsIf` names is checked by the hub besides.\npub fn refusal(op: &OpInfo, grants: &[&str], agent: bool) -> Option<String> {{\n    if agent && !op.agents {{\n        return Some(format!(\"{{}}: agents cannot do this; only the user can (in the chat tab or on the phone)\", op.name));\n    }}\n    let as_agent = agent && op.agent_grant.is_some_and(|g| grants.contains(&g));\n    if !grants.contains(&op.grant) && !as_agent {{\n        return Some(format!(\"not allowed: {{}} needs the {{}} grant\", op.name, op.grant));\n    }}\n    None\n}}\n",
        list.join(", ")
    );
    o
}

/// The same section for proto.js (`ts` false) and protocol.ts.
fn js(grants: &[Grant], ts: bool) -> String {
    let rows: Vec<Value> = grants
        .iter()
        .map(|g| {
            serde_json::json!({"name": g.name, "since": g.since, "agents": g.agents, "description": g.description})
        })
        .collect();
    let export = if ts { "export " } else { "" };
    let mut o = String::from("\n// ---- schema/hub/grants.json (xtask/src/grants.rs)\n\n");
    if ts {
        o.push_str("export interface GrantInfo { name: string; since: string; agents: 'default' | 'byUser' | 'never'; description: string }\n");
    }
    let _ = writeln!(
        o,
        "/** Every grant an op names. agents: default (every agent inside Faustian holds it), byUser (only a chat the user gave it to) or never. */\n{export}const GRANTS{} = {};",
        if ts { ": GrantInfo[]" } else { "" },
        serde_json::to_string(&rows).expect("grants")
    );
    let _ = writeln!(
        o,
        "/** What an agent inside Faustian holds unless the user changes it. */\n{export}const AGENT_GRANTS{} = {};",
        if ts { ": string[]" } else { "" },
        serde_json::to_string(&agent_grants(grants)).expect("grants")
    );
    let (op, held, agent, ret, has) = if ts {
        (
            "op: { name: string; grant: string; agents?: boolean; agentGrant?: string }",
            "grants: ReadonlySet<string> | readonly string[]",
            "agent: boolean",
            ": string",
            "(g: string): boolean",
        )
    } else {
        ("op", "grants", "agent", "", "(g)")
    };
    let _ = write!(
        o,
        "\n/**\n * Why a caller that holds `grants` may not call the op (a row of OPS), or '' when it may.\n * `agent`: the caller is an agent inside Faustian (a chat's token). The rule and the words are\n * v2's (remote/agents.js refusal()); what `agentsIf` names is checked by the hub besides.\n */\n{export}function refusal({op}, {held}, {agent}){ret} {{\n  const has = {has} => (Array.isArray(grants) ? grants.includes(g) : (grants{}).has(g));\n  if (agent && op.agents === false) {{ return `${{op.name}}: agents cannot do this; only the user can (in the chat tab or on the phone)`; }}\n  const asAgent = agent && !!op.agentGrant && has(op.agentGrant);\n  if (!has(op.grant) && !asAgent) {{ return `not allowed: ${{op.name}} needs the ${{op.grant}} grant`; }}\n  return '';\n}}\n",
        if ts { " as ReadonlySet<string>" } else { "" }
    );
    if !ts {
        o.push_str("\nObject.assign(module.exports, { GRANTS, AGENT_GRANTS, refusal });\n");
    }
    o
}

fn markdown(grants: &[Grant]) -> String {
    let mut o = String::from(
        "\n## Grants\n\nWhat a caller must hold to call an op (schema/hub/grants.json). Agents: whether an agent inside Faustian holds it: `default` (every agent), `byUser` (only a chat the user gave it to) or `never`. An op with agents: no is closed to agents whatever they hold.\n\n| Grant | Since | Agents | What |\n|---|---|---|---|\n",
    );
    for g in grants {
        let _ = writeln!(
            o,
            "| `{}` | {} | {} | {} |",
            g.name,
            g.since,
            g.agents,
            g.description.replace('|', "\\|")
        );
    }
    o
}

/// Adds the grants section to the four generated files that carry it.
pub fn append(grants: &[Grant], outputs: &mut [(String, String)]) -> Result<(), String> {
    let sections = [
        ("crates/faustian-proto/src/generated/ops.rs", rust(grants)),
        ("schema/gen/proto.js", js(grants, false)),
        ("schema/gen/protocol.ts", js(grants, true)),
        ("schema/gen/protocol.md", markdown(grants)),
    ];
    for (file, section) in sections {
        let (_, text) = outputs
            .iter_mut()
            .find(|(path, _)| path == file)
            .ok_or(format!("grants: {file} is not generated any more"))?;
        text.push_str(&section);
    }
    Ok(())
}
