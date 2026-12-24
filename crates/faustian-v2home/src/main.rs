//! `faustian-v2home generate <dest> [--root <repo>]`: builds a v2-shaped home in `dest`.
//! `faustian-v2home check [--root <repo>]`: the inventory against the plan and a freshly built home.

use faustian_v2home::generate;
use std::path::PathBuf;
use std::process::ExitCode;

fn run() -> Result<bool, String> {
    let mut args = std::env::args().skip(1);
    let cmd = args.next().unwrap_or_default();
    let mut root = PathBuf::from(".");
    let mut dest = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--root" => root = PathBuf::from(args.next().ok_or("--root needs a path")?),
            other if dest.is_none() && !other.starts_with("--") => {
                dest = Some(PathBuf::from(other))
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    match cmd.as_str() {
        "generate" => {
            let dest = dest.ok_or("generate needs a destination folder")?;
            let created = generate(&root, &dest)?;
            println!("{} files in {}", created.len(), dest.display());
            Ok(true)
        }
        "check" => {
            let (inv, problems) = faustian_v2home::check(&root)?;
            for p in &problems {
                eprintln!("{p}");
            }
            println!("{} rows, {} problems", inv.file.len(), problems.len());
            Ok(problems.is_empty())
        }
        _ => Err("usage: faustian-v2home generate <dest> | check [--root <repo>]".into()),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
