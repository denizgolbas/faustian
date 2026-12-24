use std::time::Duration;

use crate::backend::BackendSetting;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Args {
    /// Which display backend to start on. `auto` picks X11 whenever an X server is reachable.
    pub backend: BackendSetting,
    /// Quit after this long even if nothing else happened.
    pub exit_after: Option<Duration>,
}

pub const USAGE: &str =
    "usage: faustian-island-linux [--backend auto|x11|wayland] [--exit-after-ms N]";

pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut out = Args::default();
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--backend" => {
                let value = it.next().ok_or("--backend needs auto, x11 or wayland")?;
                out.backend = value.parse()?;
            }
            "--exit-after-ms" => {
                let ms = it.next().ok_or("--exit-after-ms needs a number")?;
                let ms: u64 = ms
                    .parse()
                    .map_err(|_| format!("bad --exit-after-ms: {ms}"))?;
                out.exit_after = Some(Duration::from_millis(ms));
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(out)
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
        let a = parse_args(s(&["--backend", "x11", "--exit-after-ms", "1500"])).unwrap();
        assert_eq!(a.backend, BackendSetting::X11);
        assert_eq!(a.exit_after, Some(Duration::from_millis(1500)));
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse_args(s(&["--backend"])).is_err());
        assert!(parse_args(s(&["--backend", "mir"])).is_err());
        assert!(parse_args(s(&["--exit-after-ms", "soon"])).is_err());
        assert!(parse_args(s(&["--nope"])).is_err());
    }
}
