//! The instruction counter's driver (ED-S4-11). No timing: run it under
//! `valgrind --tool=cachegrind --cache-sim=no` with `n = 0` and `n = units`;
//! (difference / units) is the cost of one unit. `scripts/instr-kit.sh` does that for every
//! scenario.
//!
//!     kod_bench_instr list              # name, units, counted (tab-separated)
//!     kod_bench_instr <scenario> <n>    # setup, then n units

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd] if cmd == "list" => {
            for s in kod_bench::scenarios() {
                println!(
                    "{}\t{}\t{}",
                    s.name,
                    s.units,
                    if s.instr { "yes" } else { "no" }
                );
            }
        }
        [name, n] => {
            let scenario = kod_bench::find(name).unwrap_or_else(|| panic!("no scenario {name}"));
            let n: usize = n.parse().expect("n is a number");
            kod_bench::run_units(&scenario, n);
        }
        _ => {
            eprintln!("usage: kod_bench_instr list | kod_bench_instr <scenario> <n>");
            std::process::exit(2);
        }
    }
}
