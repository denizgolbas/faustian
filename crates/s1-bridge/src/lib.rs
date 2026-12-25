//! UI-S1.6 spike (wqeph2): bridge v0, shared by the three island hosts.
//!
//! One envelope and one set of `sys` messages on every OS (plan/03-ui-stack-deep.md §4.3–4.5):
//! - [`envelope`]: `{v, t, id?, re?, ok?, err?, b?}`, parsing and limits;
//! - [`sys`]: `sys.hello`, `sys.init`, `sys.ready`, `sys.ping`/`sys.pong` bodies;
//! - [`origin`]: the `faustian-island://<kind>/` origin, its Windows spelling, the navigation
//!   rule and the CSP;
//! - [`session`]: the host side of one island's bridge (checks, allow-list, rate, replies);
//! - [`assets`]: `bridge.js` (the page side) and the bridge test pages;
//! - [`test_run`]: the scripted bridge test every host runs with `--bridge-test`;
//! - [`mutate`]: deliberate faults (cargo feature `test-hooks` only) that the test must catch.
//!
//! No GUI dependency: everything here is tested on every OS.

pub mod assets;
pub mod envelope;
pub mod mutate;
pub mod origin;
pub mod session;
pub mod sys;
pub mod test_run;

#[cfg(test)]
mod golden;
