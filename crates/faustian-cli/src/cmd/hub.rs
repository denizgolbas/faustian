//! `faustian hub status` (from hub.json, no connection); `faustian status` is in [`super::read`].

use crate::ctx::Ctx;
use crate::docs::HubStatusDoc;
use crate::exit::{CliError, code};
use clap::ArgMatches;
use faustian_hub_life::{HubStatus, SystemClock};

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
