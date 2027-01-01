//! `faustian status` (over the wire) and `faustian hub status` (from hub.json, no connection).

use crate::ctx::Ctx;
use crate::docs::{HubStatusDoc, StatusDoc};
use crate::exit::{CliError, code};
use clap::ArgMatches;
use faustian_hub_life::{HubStatus, SystemClock};
use serde_json::{Map, Value, json};
use std::io::Write;

/// `faustian status`: the hub's `hub.status`; not running is a document too, with exit 3.
pub fn status(ctx: &mut Ctx, _: &ArgMatches) -> Result<i32, CliError> {
    match ctx.call("hub.status", json!({})) {
        Ok(data) => {
            let hub = match data {
                Value::Object(o) => o,
                other => {
                    let mut m = Map::new();
                    m.insert("data".into(), other);
                    m
                }
            };
            let doc = StatusDoc { running: true, hub };
            ctx.out.doc(&doc, |w| status_text(w, &doc))?;
            Ok(code::OK)
        }
        Err(e) if e.exit == code::NOT_RUNNING => {
            let doc = StatusDoc {
                running: false,
                hub: Map::new(),
            };
            ctx.out
                .doc(&doc, |w| writeln!(w, "Faustian is not running."))?;
            Ok(code::NOT_RUNNING)
        }
        Err(e) => Err(e),
    }
}

fn status_text(w: &mut dyn Write, doc: &StatusDoc) -> std::io::Result<()> {
    let h = &doc.hub;
    let s = |k: &str| h.get(k).and_then(Value::as_str).unwrap_or("");
    writeln!(w, "Faustian is running.")?;
    if !s("version").is_empty() {
        writeln!(w, "  version   {}", s("version"))?;
    }
    if !s("state").is_empty() {
        writeln!(w, "  state     {}", s("state"))?;
    }
    if let Some(p) = h.get("protocol").and_then(Value::as_u64) {
        writeln!(w, "  protocol  {p}")?;
    }
    if let Some(ws) = h.get("windows").and_then(Value::as_array) {
        writeln!(w, "  windows   {}", ws.len())?;
    }
    if let Some(on) = h.get("phone").and_then(Value::as_bool) {
        let n = h.get("phones").and_then(Value::as_u64).unwrap_or(0);
        writeln!(
            w,
            "  phone     {} ({n} paired)",
            if on { "on" } else { "off" }
        )?;
    }
    Ok(())
}

/// `faustian hub status`: the life-cycle files (HUB-12). Never connects, starts or locks
/// anything; exit 3 when no hub runs.
pub fn hub_status(ctx: &mut Ctx, _: &ArgMatches) -> Result<i32, CliError> {
    let root = ctx.global.root()?;
    let status = HubStatus::read(&root, &SystemClock)
        .map_err(|e| CliError::failed(format!("cannot read {}: {e}", root.hub_json().display())))?;
    let running = status.running;
    let doc = HubStatusDoc(status);
    ctx.out
        .doc(&doc, |w| w.write_all(doc.0.text().as_bytes()))?;
    Ok(if running { code::OK } else { code::NOT_RUNNING })
}
