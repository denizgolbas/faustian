//! ED-S4-11: wall clock of every kit scenario with criterion.
//!
//!     cargo bench -p kod_bench --bench s4                    # all scenarios
//!     cargo bench -p kod_bench --bench s4 -- 'anchors|diff'  # a filter
//!
//! One criterion iteration is one batch of `units` units (for example 10,000 inserts). A
//! scenario that changes its state gets a fresh, untimed setup per batch, so every batch measures
//! the same thing. `scripts/bench-table.py` turns `target/criterion/*/new/estimates.json` into a
//! Markdown table with the time per unit.

use std::time::Duration;

use criterion::{BatchSize, Criterion, criterion_group, criterion_main};

fn kit(c: &mut Criterion) {
    // criterion takes one filter (a regex); `a|b` picks several scenarios. Setups are skipped
    // for scenarios the filter leaves out.
    let filter: Vec<String> = std::env::args()
        .skip(1)
        .find(|a| !a.starts_with('-'))
        .map(|f| f.split('|').map(str::to_owned).collect())
        .unwrap_or_default();
    for s in kod_bench::scenarios() {
        if !filter.is_empty() && !filter.iter().any(|f| s.name.contains(f.as_str())) {
            continue;
        }
        let mut group = c.benchmark_group("s4");
        group
            .sample_size(10)
            .sampling_mode(criterion::SamplingMode::Flat)
            .warm_up_time(Duration::from_millis(500))
            .measurement_time(Duration::from_secs(3));
        let units = s.units;
        if s.mutates {
            group.bench_function(s.name, |b| {
                b.iter_batched(
                    || (s.prepare)(),
                    |mut r| {
                        for i in 0..units {
                            r.step(i);
                        }
                        r // dropped outside the timed part
                    },
                    BatchSize::PerIteration,
                )
            });
        } else {
            let mut r = (s.prepare)();
            group.bench_function(s.name, |b| {
                b.iter(|| {
                    for i in 0..units {
                        r.step(i);
                    }
                })
            });
        }
        group.finish();
    }
}

criterion_group!(benches, kit);
criterion_main!(benches);
