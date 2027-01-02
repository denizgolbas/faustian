//! CLI-1.19, plan/11 §10 "Ops coverage": every op in `schema/ops.json` has a CLI path that
//! runs a command of the tree, or `none` with a reason; every op with a `tool` is a tool of
//! the team MCP server (`faustiand::mcp::tools`) or waits for it in a shrinking list; the ops an agent does with its `ITEM:` lines
//! (`faustiand::projects::lines::OPS`) are in the table, open to agents, with no command.

use serde_json::Value;
use std::collections::BTreeSet;

fn ops() -> Vec<Value> {
    let text = std::fs::read_to_string("../../schema/ops.json").unwrap();
    let doc: Value = serde_json::from_str(&text).unwrap();
    doc["ops"].as_array().unwrap().clone()
}

#[test]
fn every_op_has_a_command_or_a_reason() {
    let mut wrong = Vec::new();
    let all = ops();
    for op in &all {
        let name = op["name"].as_str().unwrap();
        let cli = &op["cli"];
        if let Some(path) = cli["path"].as_array().or(cli["local"].as_array()) {
            let words: Vec<String> = path
                .iter()
                .map(|w| w.as_str().unwrap().to_string())
                .collect();
            match faustian_cli::tree::canonical(&words) {
                Some(cmd) if faustian_cli::tree::ops_of(cmd).contains(&name) => {}
                Some(cmd) => wrong.push(format!(
                    "{name}: {words:?} runs {}, which does not list it",
                    cmd.path
                )),
                None => wrong.push(format!("{name}: {words:?} is no command of the tree")),
            }
        } else if let Some(why) = cli["none"].as_str() {
            if why.trim().is_empty() {
                wrong.push(format!("{name}: cli.none without a reason"));
            }
        } else {
            wrong.push(format!("{name}: cli is neither a path nor none: {cli}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(
        all.len(),
        faustian_proto::OPS.len(),
        "schema/ops.json is the table this build has"
    );
}

/// The `tool` ops the team server has no tool for yet (none is the CLI's: they come with the
/// items of their areas). The list only shrinks: an op here that gets its tool fails until
/// its line goes.
const NO_TOOL_YET: &[&str] = &[
    "mcpServers.list",
    "mcpServers.set",
    "mcpServers.add",
    "mcpServers.remove",
    "mcpServers.edit",
    "permission.answer",
    "chat.mcp",
    "chat.mcpSet",
    "machines.list",
    "jobs.list",
    "jobs.create",
    "jobs.update",
    "jobs.run",
    "jobs.history",
    "runs.get",
    "runs.cancel",
    "browser.open",
    "browser.list",
    "browser.navigate",
    "browser.read",
    "browser.screenshot",
    "browser.click",
    "browser.type",
    "browser.close",
    "changes.list",
    "changes.get",
    "changes.diff",
    "changes.decide",
    "editor.apply",
];

#[test]
fn every_tool_op_is_a_tool_of_the_team_server() {
    let tools: BTreeSet<String> = faustiand::mcp::tools()
        .as_array()
        .expect("a list of tools")
        .iter()
        .filter_map(|t| t["name"].as_str().map(str::to_string))
        .collect();
    let all = ops();
    let mut wrong = Vec::new();
    for op in &all {
        let name = op["name"].as_str().unwrap();
        let Some(tool) = op["tool"].as_str() else {
            continue;
        };
        match (tools.contains(tool), NO_TOOL_YET.contains(&name)) {
            (false, false) => wrong.push(format!("{name}: the team server has no tool {tool}")),
            (true, true) => wrong.push(format!(
                "{name}: {tool} is served now; drop it from NO_TOOL_YET"
            )),
            _ => {}
        }
    }
    for name in NO_TOOL_YET {
        if !all
            .iter()
            .any(|o| o["name"] == *name && o["tool"].is_string())
        {
            wrong.push(format!("{name}: in NO_TOOL_YET but no op with a tool"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_item_line_ops_are_agents_with_no_command() {
    let all = ops();
    for name in faustiand::projects::lines::OPS {
        let op = all
            .iter()
            .find(|o| o["name"] == name)
            .unwrap_or_else(|| panic!("{name}: an ITEM: line op missing from schema/ops.json"));
        assert_eq!(
            op["agents"], true,
            "{name}: an agent does it with its ITEM: lines"
        );
        assert!(
            op["cli"]["none"].is_string(),
            "{name}: no command of the CLI does it: {}",
            op["cli"]
        );
    }
}
