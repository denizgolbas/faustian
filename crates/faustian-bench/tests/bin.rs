//! The bench binary is `faustian-bench` (the workspace's `faustian` is the CLI's), and its usage
//! says so: no scenario or an unknown flag is exit 2 with the usage line.

use std::process::Command;

#[test]
fn usage_names_faustian_bench_and_exits_2() {
    for args in [&[][..], &["--nope"][..], &["--bench-child"][..]] {
        let out = Command::new(env!("CARGO_BIN_EXE_faustian-bench"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.starts_with("usage: faustian-bench --bench <scenario|all>"),
            "{args:?}: {err}"
        );
        assert!(out.stdout.is_empty(), "{args:?}");
    }
}
