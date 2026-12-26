//! The rust lane must not say "skipped" while a Rust hub exists. The first workflow matched text
//! (`grep -A2 '^\[\[bin\]\]' | grep 'name = "faustiand"'`) and missed a package named `faustiand`
//! with an implicit `src/main.rs`, and a `[[bin]]` whose `name` is more than two lines down. Now
//! `oracle rust-hub` asks `cargo metadata`. Each case is a throwaway manifest.

use faustian_oracle::rusthub::find;
use std::path::PathBuf;

fn krate(tag: &str, manifest: &str, files: &[&str]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("oracle-rusthub-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src/bin")).unwrap();
    std::fs::write(dir.join("Cargo.toml"), manifest).unwrap();
    for f in files {
        std::fs::write(dir.join(f), "fn main() {}\n").unwrap();
    }
    dir
}

fn detect(tag: &str, manifest: &str, files: &[&str]) -> Option<String> {
    let dir = krate(tag, manifest, files);
    let r = find(Some(&dir.join("Cargo.toml"))).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    r
}

const PKG: &str =
    "[package]\nname = \"{}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n[workspace]\n";

fn pkg(name: &str) -> String {
    PKG.replace("{}", name)
}

#[test]
fn a_package_named_faustiand_with_an_implicit_main_is_found() {
    assert_eq!(
        detect("implicit", &pkg("faustiand"), &["src/main.rs"]),
        Some("faustiand".into())
    );
}

#[test]
fn a_bin_section_with_the_name_far_down_is_found() {
    let m = format!(
        "{}\n[[bin]]\npath = \"src/bin/d.rs\"\ntest = false\nbench = false\ndoc = false\nname = \"faustiand\"\n",
        pkg("hub-server")
    );
    assert_eq!(
        detect("fardown", &m, &["src/bin/d.rs"]),
        Some("hub-server".into())
    );
}

#[test]
fn a_bin_in_src_bin_is_found() {
    assert_eq!(
        detect(
            "srcbin",
            &pkg("hub-core"),
            &["src/lib.rs", "src/bin/faustiand.rs"]
        ),
        Some("hub-core".into())
    );
}

#[test]
fn a_library_or_another_bin_is_not_a_hub() {
    assert_eq!(
        detect("lib", &pkg("faustiand"), &["src/lib.rs"]),
        None,
        "a lib named faustiand builds no faustiand binary"
    );
    assert_eq!(detect("other", &pkg("hub-cli"), &["src/main.rs"]), None);
}

#[test]
fn this_workspace_has_its_rust_hub_in_faustiand() {
    // 2mwct1 added the hub (crates/faustiand); the CI rust lane runs on it.
    let m = faustian_oracle::repo_root().join("Cargo.toml");
    assert_eq!(find(Some(&m)).unwrap().as_deref(), Some("faustiand"));
}
