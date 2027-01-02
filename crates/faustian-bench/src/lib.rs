//! S12 bench harness (plan/09 §4): scripted scenarios with stand-in agents, timestamps paired
//! per event, and memory read from outside the measured processes. The product app will call
//! [`scenarios::run`] behind `faustian-bench --bench <scenario>` with its own [`target::Target`].

pub mod budgets;
pub mod result;
pub mod sample;
pub mod scenarios;
pub mod stats;
pub mod stub;
pub mod target;
pub mod viewer;
