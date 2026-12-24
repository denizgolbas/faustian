//! `wbs-delta manifest|build|apply|file|fullsize` — the REL-0.5 bench driver. Prints JSON.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use wbs_delta::{Algo, BidiffTuning};

fn algo(s: &str) -> Result<Algo> {
    Ok(match s {
        "bidiff" => Algo::Bidiff,
        "qbsdiff" => Algo::Qbsdiff,
        _ => bail!("algo must be bidiff or qbsdiff"),
    })
}

fn tuning(args: &[String]) -> Result<BidiffTuning> {
    let mut t = BidiffTuning::default();
    if let Some(p) = args.first() {
        t.sort_partitions = p.parse().context("sort partitions")?;
    }
    if let Some(c) = args.get(1) {
        let n: usize = c.parse().context("scan chunk size")?;
        t.scan_chunk_size = (n > 0).then_some(n);
    }
    Ok(t)
}

fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let s: Vec<&str> = a.iter().map(String::as_str).collect();
    match s.as_slice() {
        ["manifest", dir] => {
            println!(
                "{}",
                serde_json::to_string_pretty(&wbs_delta::manifest_of(Path::new(dir))?)?
            );
        }
        ["build", al, old, new, out, ..] => {
            let st = wbs_delta::build(
                Path::new(old),
                Path::new(new),
                Path::new(out),
                algo(al)?,
                tuning(&a[5..])?,
            )?;
            println!("{}", serde_json::to_string_pretty(&st)?);
        }
        ["apply", old, delta, staging] => {
            let st = wbs_delta::apply(Path::new(old), Path::new(delta), Path::new(staging))?;
            println!("{}", serde_json::to_string_pretty(&st)?);
        }
        // One file pair: patch size, build time, apply time, round-trip check.
        ["file", al, old, new, ..] => {
            let (o, n) = (fs::read(old)?, fs::read(new)?);
            let t = Instant::now();
            let blob = wbs_delta::diff_bytes(algo(al)?, &o, &n, tuning(&a[4..])?)?;
            let build = t.elapsed().as_secs_f64();
            let t = Instant::now();
            let mut out = Vec::with_capacity(n.len());
            wbs_delta::patch_bytes(algo(al)?, &o, &blob, &mut out)?;
            let apply = t.elapsed().as_secs_f64();
            println!(
                "{}",
                serde_json::json!({"algo": al, "old": o.len(), "new": n.len(), "patch": blob.len(),
                    "build_secs": build, "apply_secs": apply, "round_trip_ok": out == n})
            );
        }
        // Size of the whole tree as one tar compressed with zstd -19 (the bench's "full" column).
        ["fullsize", dir] => {
            let t = Instant::now();
            let mut enc = zstd::stream::Encoder::new(CountWriter(0), 19)?;
            {
                let mut tar = tar::Builder::new(&mut enc);
                tar.follow_symlinks(false);
                tar.append_dir_all(".", dir)?;
                tar.finish()?;
            }
            let n = enc.finish()?.0;
            println!(
                "{}",
                serde_json::json!({"full_zstd19": n, "secs": t.elapsed().as_secs_f64()})
            );
        }
        _ => bail!(
            "usage: wbs-delta manifest <dir> | build <algo> <old> <new> <out.tar> [partitions [chunk]] | \
             apply <old> <delta.tar> <staging> | file <algo> <old> <new> [partitions [chunk]] | fullsize <dir>"
        ),
    }
    Ok(())
}

struct CountWriter(u64);
impl Write for CountWriter {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0 += b.len() as u64;
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
