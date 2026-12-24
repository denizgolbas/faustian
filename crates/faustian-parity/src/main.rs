//! `faustian-parity check [--root <repo>]`: every check of the crate; exit 1 on any problem.
//! `faustian-parity expand [--root <repo>] [--write]`: print (or write) acceptance/v2-parity-pass.md.

use faustian_parity::{
    check_inventory, check_items, check_parity, expand, inventory_headings, pass_coverage,
    PassNames,
};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const PARITY: &str = "acceptance/v2-parity.yaml";
const INVENTORY_MAP: &str = "acceptance/v2-parity-envanter.yaml";
const INVENTORY: &str = "plan/01-inventory.md";
const PASS_JSON: &str = "acceptance/v2-pass-names.json";
const PASS_MD: &str = "acceptance/v2-parity-pass.md";
const ITEMS: &str = ".faustian/project/items";

fn read(root: &Path, rel: &str) -> Result<String, String> {
    std::fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel}: {e}"))
}

fn run() -> Result<bool, String> {
    let mut args = std::env::args().skip(1);
    let cmd = args.next().unwrap_or_default();
    let mut root = PathBuf::from(".");
    let mut write = false;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--root" => root = PathBuf::from(args.next().ok_or("--root needs a path")?),
            "--write" => write = true,
            _ => return Err(format!("unknown argument: {a}")),
        }
    }
    let (parity, mut problems) = check_parity(&read(&root, PARITY)?);
    let pass = PassNames::from_json(&read(&root, PASS_JSON)?)?;
    match cmd.as_str() {
        "check" => {
            let ids = parity.ids();
            let headings = inventory_headings(&read(&root, INVENTORY)?);
            problems.extend(check_inventory(
                &headings,
                &read(&root, INVENTORY_MAP)?,
                &ids,
            ));
            let items = root.join(ITEMS);
            if items.is_dir() {
                problems.extend(check_items(&parity, &items));
            } else {
                problems.push(format!("{ITEMS} yok"));
            }
            let want = expand(&parity, &pass);
            if read(&root, PASS_MD).ok().as_deref() != Some(want.as_str()) {
                problems.push(format!(
                    "{PASS_MD} eski; `cargo run --manifest-path crates/faustian-parity/Cargo.toml -- expand --write` ile yeniden üret"
                ));
            }
            let c = pass_coverage(&parity, &pass);
            println!(
                "{PARITY}: {} satır; plan/01: {} özellik başlığı; v2 PASS: {} dosya, {} dosya hiçbir satırda yok, {} atıf bu v2 koşusunda yok",
                parity.rows.len(),
                headings.len(),
                pass.dosyalar.len(),
                c.uncited.len(),
                c.unknown.len()
            );
            if !c.uncited.is_empty() {
                println!(
                    "uyarı: satırı olmayan v2 test dosyaları: {}",
                    c.uncited.join(", ")
                );
            }
            for p in &problems {
                println!("HATA {p}");
            }
            println!(
                "{}",
                if problems.is_empty() {
                    "şema denetimi yeşil".to_owned()
                } else {
                    format!("{} sorun", problems.len())
                }
            );
            Ok(problems.is_empty())
        }
        "expand" => {
            if !problems.is_empty() {
                for p in &problems {
                    eprintln!("HATA {p}");
                }
                return Ok(false);
            }
            let text = expand(&parity, &pass);
            if write {
                std::fs::write(root.join(PASS_MD), text).map_err(|e| format!("{PASS_MD}: {e}"))?;
                println!("{PASS_MD} yazıldı");
            } else {
                print!("{text}");
            }
            Ok(true)
        }
        _ => Err("usage: faustian-parity (check | expand [--write]) [--root <repo>]".into()),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
