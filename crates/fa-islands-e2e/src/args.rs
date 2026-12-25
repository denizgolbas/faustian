//! The command line.

use std::{path::PathBuf, time::Duration};

use crate::fault::Fault;

pub const USAGE: &str = "usage: faustian-islands-e2e --pages <v2 extension/media> --out <dir> \
[--strings <strings.json>] [--chat-items N] [--steady-ms N] [--sample-ms N] [--exit-after-ms N] \
[--verbose] [--mutate <fault>]";

#[derive(Debug, Clone)]
pub struct Args {
    pub pages: PathBuf,
    pub out: PathBuf,
    /// v2's interface strings (`ci/prepare.sh` of s3-chats); without them the pages show keys.
    pub strings: Option<PathBuf>,
    pub chat_items: usize,
    /// How long the chats-5 state is held after the streams finished.
    pub steady: Duration,
    /// How often the engine's memory is measured. The app does it every 10 s (plan/03 §4.8);
    /// the scene does it more often so that it does not take minutes.
    pub sample: Duration,
    pub exit_after: Duration,
    pub verbose: bool,
    pub mutate: Option<Fault>,
}

pub fn parse(mut it: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut pages = None;
    let mut out = None;
    let mut args = Args {
        pages: PathBuf::new(),
        out: PathBuf::new(),
        strings: None,
        chat_items: 300,
        steady: Duration::from_secs(20),
        sample: Duration::from_secs(1),
        exit_after: Duration::from_secs(420),
        verbose: false,
        mutate: None,
    };
    let ms = |name: &str, v: Option<String>| -> Result<Duration, String> {
        v.and_then(|v| v.parse::<u64>().ok())
            .filter(|&n| n > 0)
            .map(Duration::from_millis)
            .ok_or_else(|| format!("{name} needs a number of milliseconds"))
    };
    while let Some(a) = it.next() {
        match a.as_str() {
            "--pages" => pages = it.next().map(PathBuf::from),
            "--out" => out = it.next().map(PathBuf::from),
            "--strings" => args.strings = it.next().map(PathBuf::from),
            "--chat-items" => {
                args.chat_items = it
                    .next()
                    .and_then(|v| v.parse().ok())
                    .filter(|&n| n > 0)
                    .ok_or("--chat-items needs a number")?
            }
            "--steady-ms" => args.steady = ms("--steady-ms", it.next())?,
            "--sample-ms" => args.sample = ms("--sample-ms", it.next())?,
            "--exit-after-ms" => args.exit_after = ms("--exit-after-ms", it.next())?,
            "--verbose" => args.verbose = true,
            "--mutate" => {
                let v = it.next().ok_or("--mutate needs a fault")?;
                let f = Fault::parse(&v).ok_or_else(|| format!("unknown fault: {v}"))?;
                if !cfg!(feature = "test-hooks") {
                    return Err("--mutate needs a build with the feature test-hooks".into());
                }
                args.mutate = Some(f);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    args.pages = pages.ok_or("--pages is required")?;
    args.out = out.ok_or("--out is required")?;
    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_str(s: &str) -> Result<Args, String> {
        parse(s.split_whitespace().map(String::from))
    }

    #[test]
    fn defaults_and_values() {
        let a = parse_str("--pages p --out o").unwrap();
        assert_eq!(
            (a.chat_items, a.steady, a.sample),
            (300, Duration::from_secs(20), Duration::from_secs(1))
        );
        let a =
            parse_str("--pages p --out o --steady-ms 500 --sample-ms 250 --chat-items 4").unwrap();
        assert_eq!(
            (a.chat_items, a.steady.as_millis(), a.sample.as_millis()),
            (4, 500, 250)
        );
    }

    #[test]
    fn bad_arguments_are_refused() {
        for bad in [
            "--out o",
            "--pages p",
            "--pages p --out o --steady-ms x",
            "--pages p --out o --sample-ms 0",
            "--pages p --out o --mutate nope",
            "--pages p --out o --what",
        ] {
            assert!(parse_str(bad).is_err(), "{bad}");
        }
        let r = parse_str("--pages p --out o --mutate no-freeze");
        assert_eq!(r.is_ok(), cfg!(feature = "test-hooks"));
    }
}
