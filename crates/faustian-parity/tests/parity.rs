use faustian_parity::{
    check_inventory, check_parity, cited_tests, expand, inventory_headings, pass_coverage,
    PassNames,
};
use std::path::Path;

const ROW: &str = r#"
  - id: SOH-01
    alan: "Sohbet"
    ozellik: "x"
    kaynak: "y"
    maddeler: [srgfc4]
    faz: P1
    denetim: "v2-test: cli"
    tur4_bulgu: var
    cli: "faustian start"
    cli_durum: "var"
    durum: kirmizi
"#;

fn doc(rows: &str) -> String {
    format!("surum: 1\nv2_kaynak: \"v2\"\ndenetim_tarihi: \"2026-12-24\"\nsatirlar:{rows}")
}

fn problems(rows: &str) -> Vec<String> {
    check_parity(&doc(rows)).1
}

#[test]
fn a_good_row_passes() {
    assert_eq!(problems(ROW), Vec::<String>::new());
}

#[test]
fn missing_cli_breaks_the_check() {
    let p = problems(&ROW.replace("    cli: \"faustian start\"\n", ""));
    assert_eq!(p, vec!["SOH-01: `cli` alanı eksik"]);
}

#[test]
fn empty_cli_breaks_the_check() {
    let p = problems(&ROW.replace("cli: \"faustian start\"", "cli: \"\""));
    assert_eq!(p, vec!["SOH-01: `cli` boş"]);
}

#[test]
fn every_required_field_is_checked() {
    for f in [
        "alan",
        "ozellik",
        "kaynak",
        "maddeler",
        "faz",
        "denetim",
        "tur4_bulgu",
        "cli_durum",
        "durum",
    ] {
        let rows: String = ROW
            .lines()
            .filter(|l| !l.trim_start().starts_with(&format!("{f}:")))
            .map(|l| format!("{l}\n"))
            .collect();
        let p = problems(&rows);
        assert!(
            p.contains(&format!("SOH-01: `{f}` alanı eksik")),
            "{f}: {p:?}"
        );
    }
}

#[test]
fn an_exception_needs_its_reason() {
    let bad = ROW.replace("cli_durum: \"var\"", "cli_durum: \"istisna\"");
    assert_eq!(
        problems(&bad),
        vec!["SOH-01: `cli_durum: istisna` ise `cli` \"İSTİSNA: <gerekçe>\" olmalı"]
    );
    let empty = bad.replace("faustian start", "İSTİSNA:  ");
    assert_eq!(problems(&empty).len(), 1);
    let good = bad.replace("faustian start", "İSTİSNA: pencereye ait");
    assert_eq!(problems(&good), Vec::<String>::new());
    let mismatch = ROW.replace("faustian start", "İSTİSNA: pencereye ait");
    assert_eq!(
        problems(&mismatch),
        vec!["SOH-01: `cli` bir istisna ama `cli_durum: var`"]
    );
    let partly = mismatch.replace("cli_durum: \"var\"", "cli_durum: \"yeni-madde j2czny\"");
    assert_eq!(problems(&partly), Vec::<String>::new());
}

#[test]
fn closed_lists_and_formats() {
    let p = problems(
        &ROW.replace("faz: P1", "faz: P9")
            .replace("durum: kirmizi", "durum: yeşil")
            .replace("cli_durum: \"var\"", "cli_durum: \"yeni-madde XYZ\"")
            .replace("[srgfc4]", "[srgfc4, nope]")
            .replace("SOH-01", "SOH-1"),
    );
    assert_eq!(p.len(), 5, "{p:?}");
    assert!(p.iter().any(|m| m.contains("`faz: P9` geçersiz")));
    assert!(p.iter().any(|m| m.contains("`durum: yeşil` geçersiz")));
    assert!(p.iter().any(|m| m.contains("cli_durum: yeni-madde XYZ")));
    assert!(p.iter().any(|m| m.contains("`nope`")));
    assert!(p.iter().any(|m| m.contains("ABC-12")));
}

#[test]
fn unknown_fields_duplicates_and_prefix_area() {
    let second = ROW.replace("alan: \"Sohbet\"", "alan: \"Kod\"");
    let p = problems(&format!(
        "{ROW}{second}",
        ROW = ROW.replace("durum: kirmizi", "durum: kirmizi\n    notlar: x")
    ));
    assert!(
        p.iter().any(|m| m.contains("bilinmeyen alan `notlar`")),
        "{p:?}"
    );
    assert!(p.iter().any(|m| m.contains("iki kez")), "{p:?}");
    assert!(p.iter().any(|m| m.contains("tek alanda")), "{p:?}");
}

#[test]
fn empty_items_need_an_owner_question_and_drops_need_the_owner() {
    let empty = ROW.replace("[srgfc4]", "[]");
    assert_eq!(problems(&empty).len(), 1);
    let waits = empty.replace(
        "durum: kirmizi",
        "durum: kirmizi\n    sahip_karari_bekliyor: \"bırakılsın mı\"",
    );
    assert_eq!(problems(&waits), Vec::<String>::new());
    let dropped = ROW.replace("durum: kirmizi", "durum: birakildi");
    assert!(problems(&dropped)[0].contains("`birakma`"));
    let signed = dropped.replace(
        "durum: birakildi",
        "durum: birakildi\n    birakma: {sahip: \"Deniz\", tarih: \"2026-12-24\", gerekce: \"kullanılmıyor\"}",
    );
    assert_eq!(problems(&signed), Vec::<String>::new());
}

#[test]
fn bad_top_level() {
    let p = check_parity("surum: 2\nsatirlar: {}\n").1;
    assert!(p.iter().any(|m| m.contains("`surum` 1")), "{p:?}");
    assert!(p.iter().any(|m| m.contains("`v2_kaynak` eksik")), "{p:?}");
    assert!(p.iter().any(|m| m.contains("liste")), "{p:?}");
}

#[test]
fn reads_inventory_headings() {
    let md = "## 2. APIs\n### 2.1 Messages\n## 3. Features\n### 3.1 The editor (Monaco)\n### 3.13 Notebooks\n## 4. Other\n### 4.1 X\n## 6. Day one\n1. **Window and shell:** one window\n10. **Install and update:** mac\n## 7. Q\n1. **How much:** x\n";
    let h: Vec<(String, String)> = inventory_headings(md)
        .into_iter()
        .map(|h| (h.bolum, h.baslik))
        .collect();
    assert_eq!(
        h,
        vec![
            ("3.1".into(), "The editor (Monaco)".into()),
            ("3.13".into(), "Notebooks".into()),
            ("6.1".into(), "Window and shell".into()),
            ("6.10".into(), "Install and update".into()),
        ]
    );
}

#[test]
fn inventory_map_must_cover_every_heading() {
    let md = "## 3. F\n### 3.1 Editor\n### 3.2 Terminal\n";
    let h = inventory_headings(md);
    let ids = ["KOD-01"].into_iter().collect();
    let map = "kaynak: x\nbasliklar:\n  - {bolum: \"3.1\", baslik: \"Editor\", satirlar: [KOD-01]}\n  - {bolum: \"3.9\", baslik: \"Gone\", satirlar: [KOD-99]}\n";
    let p = check_inventory(&h, map, &ids);
    assert_eq!(p.len(), 3, "{p:?}");
    assert!(p[0].contains("§3.2") && p[0].contains("eşlemede yok"));
    assert!(p.iter().any(|m| m.contains("§3.9: plan/01'de böyle")));
    assert!(p.iter().any(|m| m.contains("`KOD-99`")));
    let renamed = "kaynak: x\nbasliklar:\n  - {bolum: \"3.1\", baslik: \"Old\", satirlar: [KOD-01]}\n  - {bolum: \"3.2\", baslik: \"Terminal\", satirlar: []}\n";
    let p = check_inventory(&h, renamed, &ids);
    assert_eq!(p.len(), 2, "{p:?}");
}

#[test]
fn cited_test_names() {
    assert_eq!(
        cited_tests("v2-test: session-exit, stub-agent (faustiand'a karşı)"),
        vec!["session-exit", "stub-agent"]
    );
    assert_eq!(
        cited_tests("madde ölçütü + v2-test: report-groups"),
        vec!["report-groups"]
    );
    assert_eq!(
        cited_tests("v2-test: chat-tree (beta.22) + madde ölçütü"),
        vec!["chat-tree"]
    );
    assert_eq!(
        cited_tests("v2-test: link-hub, mcp-server (beta.22)"),
        vec!["link-hub", "mcp-server"]
    );
    assert!(cited_tests("maestro: 01-pair…05-files").is_empty());
}

#[test]
fn expands_pass_names_under_rows() {
    let (parity, p) = check_parity(&doc(ROW));
    assert!(p.is_empty());
    let pass = PassNames::from_json(
        r#"{"kaynak":{"v2_surum":"t"},"ozet":{},"dosyalar":[
            {"dosya":"cli","pass_sayisi":2,"pass":["a","b"]},
            {"dosya":"jobs","pass_sayisi":1,"pass":["c"]}]}"#,
    )
    .unwrap();
    let c = pass_coverage(&parity, &pass);
    assert_eq!(c.uncited, vec!["jobs"]);
    assert_eq!(c.by_row["SOH-01"], vec!["cli"]);
    let md = expand(&parity, &pass);
    assert!(md.contains("| SOH-01 | x | [`cli`](#cli) (2) |"), "{md}");
    assert!(md.contains("### cli\n\nSatırlar: SOH-01."), "{md}");
    assert!(md.contains("- `jobs` (1 ad)"), "{md}");
}

/// The real files in this repo pass every check (the same thing CI runs).
#[test]
fn the_repo_files_are_green() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(root.join("acceptance/v2-parity.yaml")).unwrap();
    let (parity, p) = check_parity(&text);
    assert_eq!(p, Vec::<String>::new());
    let md = std::fs::read_to_string(root.join("plan/01-inventory.md")).unwrap();
    let h = inventory_headings(&md);
    assert_eq!(h.len(), 27, "plan/01 §3 has 17 headings and §6 has 10");
    let map = std::fs::read_to_string(root.join("acceptance/v2-parity-envanter.yaml")).unwrap();
    assert_eq!(
        check_inventory(&h, &map, &parity.ids()),
        Vec::<String>::new()
    );
    assert!(parity.rows.len() >= 183);
}
