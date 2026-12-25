//! The focus test's script against the real handover and a model page, with no fault:
//! every check passes, with each host's capabilities and both candidate key tables.

mod sim;

use std::time::Instant;

use s1_bridge::origin::Platform;
use sim::{LINUX, MAC_HIDDEN, MAC_SHOWN, Sim, WINDOWS, failed};

#[test]
fn the_script_passes_on_a_correct_host_with_both_key_tables() {
    for (platform, caps) in [
        (Platform::Linux, LINUX),
        (Platform::Win, WINDOWS),
        (Platform::Mac, MAC_HIDDEN),
        (Platform::Mac, MAC_SHOWN),
    ] {
        for table in ["plan03", "klavye"] {
            let now = Instant::now();
            let report = Sim::new(platform, table, caps, now).run(now);
            let red: Vec<_> = report.checks.iter().filter(|c| !c.pass).collect();
            assert!(red.is_empty(), "{platform:?} {table}: {red:#?}");
            assert!(report.pass);
            assert_eq!((report.keys.as_str(), report.caps), (table, caps));
            // Only the two refusals the script provokes.
            let c = &report.handover;
            assert_eq!(
                (c.stale_leaves, c.chords_unfocused, c.chords_unreserved),
                (1, 1, 1)
            );
            assert_eq!((c.bad_bodies, c.native_keys_while_island), (0, 0));
            // A reserved chord pressed in the island came by exactly one of the two paths.
            assert!(if caps.hook {
                c.chords == 0 && c.chords_hooked > 0
            } else {
                c.chords_hooked == 0 && c.chords > 0
            });
            assert!(failed(&report).is_empty());
        }
    }
}

/// The table-dependent checks really differ between the tables: what ran from the island.
#[test]
fn the_two_tables_give_different_runs() {
    let now = Instant::now();
    let plan = Sim::new(Platform::Linux, "plan03", LINUX, now).run(now);
    let klavye = Sim::new(Platform::Linux, "klavye", LINUX, now).run(now);
    // plan03: palette, Ctrl+0 (area.agents), two F6 = 4 chords from the island.
    // klavye: palette, Ctrl+J (chat.new), two F6, Shift+F6 = 5.
    assert_eq!(plan.handover.chords, 4);
    assert_eq!(klavye.handover.chords, 5);
    assert_eq!(klavye.checks.len(), plan.checks.len() + 1);
    // The same on a host with a hook: the same chords, by the other path.
    let hooked = Sim::new(Platform::Mac, "klavye", sim::MAC_SHOWN, now).run(now);
    assert_eq!(
        (hooked.handover.chords_hooked, hooked.handover.chords),
        (5, 0)
    );
}
