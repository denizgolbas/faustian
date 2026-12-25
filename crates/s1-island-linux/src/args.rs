use std::time::Duration;

use crate::backend::BackendSetting;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Args {
    /// Which display backend to start on. `auto` picks X11 whenever an X server is reachable.
    pub backend: BackendSetting,
    /// Quit after this long even if nothing else happened.
    pub exit_after: Option<Duration>,
    /// Run the scripted bridge test (s1-bridge) instead of the probe page, then quit with
    /// its verdict as the exit code.
    pub bridge_test: bool,
    /// Test only (cargo feature `test-hooks`): hold the island thread back this long after
    /// it acknowledges close.
    #[cfg(feature = "test-hooks")]
    pub close_stall: Option<Duration>,
    /// Test only (cargo feature `test-hooks`): break one bridge guarantee on purpose, to show
    /// the bridge test catches it (`s1_bridge::mutate`, `ci/mutations.sh`).
    #[cfg(feature = "test-hooks")]
    pub mutate: Option<s1_bridge::mutate::Mutation>,
}

pub const USAGE: &str =
    "usage: faustian-island-linux [--backend auto|x11|wayland] [--exit-after-ms N] [--bridge-test]";

pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut out = Args::default();
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--backend" => {
                let value = it.next().ok_or("--backend needs auto, x11 or wayland")?;
                out.backend = value.parse()?;
            }
            "--exit-after-ms" => out.exit_after = Some(millis(&arg, it.next())?),
            "--bridge-test" => out.bridge_test = true,
            #[cfg(feature = "test-hooks")]
            "--close-stall-ms" => out.close_stall = Some(millis(&arg, it.next())?),
            #[cfg(feature = "test-hooks")]
            "--mutate" => {
                let name = it.next().ok_or("--mutate needs a fault name")?;
                let m = s1_bridge::mutate::Mutation::parse(&name)
                    .ok_or_else(|| format!("unknown fault: {name}"))?;
                out.mutate = Some(m);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(out)
}

fn millis(flag: &str, value: Option<String>) -> Result<Duration, String> {
    let value = value.ok_or_else(|| format!("{flag} needs a number"))?;
    let ms: u64 = value.parse().map_err(|_| format!("bad {flag}: {value}"))?;
    Ok(Duration::from_millis(ms))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn defaults_to_auto_backend() {
        assert_eq!(parse_args(Vec::<String>::new()).unwrap(), Args::default());
        assert_eq!(Args::default().backend, BackendSetting::Auto);
    }

    #[test]
    fn parses_all_flags() {
        let a = parse_args(s(&[
            "--backend",
            "x11",
            "--exit-after-ms",
            "1500",
            "--bridge-test",
        ]))
        .unwrap();
        assert_eq!(a.backend, BackendSetting::X11);
        assert_eq!(a.exit_after, Some(Duration::from_millis(1500)));
        assert!(a.bridge_test);
    }

    /// The quit-race hook exists only in a `test-hooks` build; a normal build refuses it.
    #[test]
    fn close_stall_only_with_test_hooks() {
        let got = parse_args(s(&["--close-stall-ms", "10"]));
        #[cfg(feature = "test-hooks")]
        assert_eq!(got.unwrap().close_stall, Some(Duration::from_millis(10)));
        #[cfg(not(feature = "test-hooks"))]
        assert_eq!(got, Err("unknown argument: --close-stall-ms".into()));
    }

    /// The fault switch exists only in a `test-hooks` build too.
    #[test]
    fn mutate_only_with_test_hooks() {
        let got = parse_args(s(&["--mutate", "no-csp-header"]));
        #[cfg(feature = "test-hooks")]
        {
            use s1_bridge::mutate::Mutation;
            assert_eq!(got.unwrap().mutate, Some(Mutation::NoCspHeader));
            assert!(parse_args(s(&["--mutate", "nope"])).is_err());
            assert!(parse_args(s(&["--mutate"])).is_err());
        }
        #[cfg(not(feature = "test-hooks"))]
        assert_eq!(got, Err("unknown argument: --mutate".into()));
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse_args(s(&["--backend"])).is_err());
        assert!(parse_args(s(&["--backend", "mir"])).is_err());
        assert!(parse_args(s(&["--exit-after-ms", "soon"])).is_err());
        assert!(parse_args(s(&["--close-stall-ms"])).is_err());
        assert!(parse_args(s(&["--nope"])).is_err());
    }
}
