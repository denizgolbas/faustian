//! The focus test's self-check without a window: each deliberate fault (`mutate`) must turn
//! the check that guards against it red, with every check still listed. CI repeats this with
//! the real Linux host (`ci/mutations.sh`).
//!
//! A fault is process-wide, so this file is its own test binary with one test.
#![cfg(feature = "test-hooks")]

mod sim;

use std::time::Instant;

use s1_bridge::origin::Platform;
use s1_focus::mutate::{self, Mutation};
use sim::{LINUX, Sim, failed};

#[test]
fn every_fault_turns_its_check_red() {
    for table in ["plan03", "klavye"] {
        mutate::clear();
        let now = Instant::now();
        let clean = Sim::new(Platform::Linux, table, LINUX, now).run(now);
        assert!(clean.pass);
        for fault in Mutation::ALL.into_iter().filter(|f| !f.host_only()) {
            mutate::set(fault);
            let now = Instant::now();
            let report = Sim::new(Platform::Linux, table, LINUX, now).run(now);
            let red = failed(&report);
            assert!(!report.pass, "{}: the test passed", fault.name());
            assert!(
                red.contains(&fault.caught_by()),
                "{} ({table}): {:?} is not red; red: {red:#?}",
                fault.name(),
                fault.caught_by()
            );
            assert_eq!(
                report.checks.len(),
                clean.checks.len(),
                "{}: checks went missing",
                fault.name()
            );
            println!(
                "{} ({table}): {} red, first: {}",
                fault.name(),
                red.len(),
                red[0]
            );
        }
    }
}
