//! T-0.9 (73tcpn): the checks behind `acceptance/v2-parity.yaml`, the "every v2 feature still
//! works" list (plan/10 §3.2, plan/17).
//!
//! - [`check_parity`]: the schema. Every row has every field, values come from closed lists, and
//!   the `cli` column is never missing: a CLI form, or `İSTİSNA: <reason>` with
//!   `cli_durum: istisna`. Every problem is listed, not only the first.
//! - [`inventory_headings`] + [`check_inventory`]: every feature heading of plan/01 (§3.1–3.17 and
//!   the day-one list in §6) is mapped to at least one row in `acceptance/v2-parity-envanter.yaml`.
//! - [`check_items`]: every item id a row names exists under `.faustian/project/items`.
//! - [`PassNames`] + [`expand`]: the v2 `PASS` names (made by `acceptance/tools/v2-pass-names.mjs`)
//!   listed under the rows whose `denetim` names that v2 test file.

use regex::Regex;
use serde::Deserialize;
use serde_yaml::{Mapping, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::OnceLock;

/// Phases a row may belong to. `CLI` is the CLI wave group of plan/11 (items in "Dalga N (CLI)").
pub const FAZ: &[&str] = &["P0", "P1", "P2", "P3", "P4", "P5", "CLI"];
/// Round 4 audit result (plan/17). `t09-eklendi`: the row was added by T-0.9's inventory check.
pub const TUR4_BULGU: &[&str] = &[
    "var",
    "kismi-olcut-eklendi",
    "eksik-yeni-madde",
    "t09-eklendi",
];
/// Row status. CI writes it; `birakildi` only by the owner, with a `birakma` block.
pub const DURUM: &[&str] = &["kirmizi", "yesil", "birakildi"];

const TOP_FIELDS: &[&str] = &["surum", "v2_kaynak", "denetim_tarihi", "satirlar"];
const ROW_REQUIRED: &[&str] = &[
    "id",
    "alan",
    "ozellik",
    "kaynak",
    "maddeler",
    "faz",
    "denetim",
    "tur4_bulgu",
    "cli",
    "cli_durum",
    "durum",
];
/// `sahip_karari_bekliyor`: the row waits for an owner decision (for example a proposed drop);
/// only then may `maddeler` be empty. `birakma`: who dropped the row and why (`durum: birakildi`).
const ROW_OPTIONAL: &[&str] = &["sahip_karari_bekliyor", "birakma"];
const BIRAKMA_FIELDS: &[&str] = &["sahip", "tarih", "gerekce"];

fn re(cell: &'static OnceLock<Regex>, pat: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pat).expect("valid regex"))
}
fn row_id_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"^[A-Z]{3}-\d{2}$")
}
fn item_id_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"^[a-z0-9]{6}$")
}
fn date_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"^\d{4}-\d{2}-\d{2}$")
}

/// One row, as far as the other checks need it.
#[derive(Debug, Clone)]
pub struct Row {
    pub id: String,
    pub alan: String,
    pub ozellik: String,
    pub maddeler: Vec<String>,
    pub denetim: String,
    pub cli_durum: String,
}

#[derive(Debug, Default)]
pub struct Parity {
    pub rows: Vec<Row>,
}

impl Parity {
    pub fn ids(&self) -> BTreeSet<&str> {
        self.rows.iter().map(|r| r.id.as_str()).collect()
    }
}

fn str_field<'a>(m: &'a Mapping, key: &str) -> Option<&'a str> {
    m.get(key).and_then(Value::as_str)
}

fn unknown_keys(m: &Mapping, allowed: &[&str]) -> Vec<String> {
    m.keys()
        .map(|k| {
            k.as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| format!("{k:?}"))
        })
        .filter(|k| !allowed.contains(&k.as_str()))
        .collect()
}

/// Checks the parity file against its schema. Returns the rows it could read and every problem.
pub fn check_parity(text: &str) -> (Parity, Vec<String>) {
    let mut problems = Vec::new();
    let mut parity = Parity::default();
    let doc: Value = match serde_yaml::from_str(text) {
        Ok(v) => v,
        Err(e) => return (parity, vec![format!("YAML okunamadı: {e}")]),
    };
    let Some(top) = doc.as_mapping() else {
        return (parity, vec!["kök bir eşleme (mapping) değil".into()]);
    };
    for k in unknown_keys(top, TOP_FIELDS) {
        problems.push(format!("kök: bilinmeyen alan `{k}`"));
    }
    for k in TOP_FIELDS {
        if !top.contains_key(*k) {
            problems.push(format!("kök: `{k}` eksik"));
        }
    }
    if top.get("surum").and_then(Value::as_u64) != Some(1) {
        problems.push("kök: `surum` 1 olmalı".into());
    }
    if str_field(top, "v2_kaynak").is_none_or(|s| s.trim().is_empty()) {
        problems.push("kök: `v2_kaynak` boş olmamalı".into());
    }
    if !str_field(top, "denetim_tarihi").is_some_and(|s| date_re().is_match(s)) {
        problems.push("kök: `denetim_tarihi` YYYY-AA-GG olmalı".into());
    }
    let Some(rows) = top.get("satirlar").and_then(Value::as_sequence) else {
        problems.push("kök: `satirlar` bir liste olmalı".into());
        return (parity, problems);
    };

    let mut seen = BTreeSet::new();
    let mut prefix_alan: BTreeMap<String, (String, String)> = BTreeMap::new();
    for (i, v) in rows.iter().enumerate() {
        let Some(m) = v.as_mapping() else {
            problems.push(format!("satır #{}: eşleme değil", i + 1));
            continue;
        };
        let id = str_field(m, "id").unwrap_or("").to_owned();
        let at = if id.is_empty() {
            format!("satır #{}", i + 1)
        } else {
            id.clone()
        };
        let mut p = |msg: String| problems.push(format!("{at}: {msg}"));

        for k in unknown_keys(m, &[ROW_REQUIRED, ROW_OPTIONAL].concat()) {
            p(format!("bilinmeyen alan `{k}`"));
        }
        for k in ROW_REQUIRED {
            match m.get(*k) {
                None => p(format!("`{k}` alanı eksik")),
                Some(Value::Null) => p(format!("`{k}` boş")),
                Some(Value::String(s)) if s.trim().is_empty() => p(format!("`{k}` boş")),
                Some(Value::String(_)) if *k == "maddeler" => {
                    p("`maddeler` bir liste olmalı".into())
                }
                Some(Value::Sequence(_)) if *k != "maddeler" => p(format!("`{k}` metin olmalı")),
                Some(Value::Sequence(_) | Value::String(_)) => {}
                Some(_) => p(format!("`{k}` metin olmalı")),
            }
        }

        if !id.is_empty() {
            if !row_id_re().is_match(&id) {
                p("`id` ABC-12 biçiminde olmalı".into());
            }
            if !seen.insert(id.clone()) {
                p("`id` iki kez kullanılmış".into());
            }
        }
        let alan = str_field(m, "alan").unwrap_or("").to_owned();
        if let (Some(prefix), false) = (id.get(..3), alan.is_empty()) {
            match prefix_alan.get(prefix) {
                Some((a, first)) if *a != alan => p(format!(
                    "`{prefix}` satırları tek alanda olmalı: {first} `{a}`, bu satır `{alan}`"
                )),
                Some(_) => {}
                None => {
                    prefix_alan.insert(prefix.to_owned(), (alan.clone(), id.clone()));
                }
            }
        }

        let one_of = |key: &str, allowed: &[&str]| -> Option<String> {
            let s = str_field(m, key)?;
            (!s.is_empty() && !allowed.contains(&s)).then(|| {
                format!(
                    "`{key}: {s}` geçersiz; olabilecekler: {}",
                    allowed.join(", ")
                )
            })
        };
        for (k, allowed) in [("faz", FAZ), ("tur4_bulgu", TUR4_BULGU), ("durum", DURUM)] {
            if let Some(msg) = one_of(k, allowed) {
                p(msg);
            }
        }

        let maddeler: Vec<String> = m
            .get("maddeler")
            .and_then(Value::as_sequence)
            .map(|s| {
                s.iter()
                    .map(|v| {
                        v.as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| format!("{v:?}"))
                    })
                    .collect()
            })
            .unwrap_or_default();
        for it in &maddeler {
            if !item_id_re().is_match(it) {
                p(format!("`maddeler` içinde geçersiz madde kimliği `{it}`"));
            }
        }
        let waits = str_field(m, "sahip_karari_bekliyor");
        if m.contains_key("sahip_karari_bekliyor") && waits.is_none_or(|s| s.trim().is_empty()) {
            p("`sahip_karari_bekliyor` doluysa gerekçe yazılı olmalı".into());
        }
        let durum = str_field(m, "durum").unwrap_or("");
        if maddeler.is_empty()
            && m.get("maddeler").is_some_and(Value::is_sequence)
            && waits.is_none()
            && durum != "birakildi"
        {
            p(
                "`maddeler` boş; bir maddeye bağlanmalı ya da `sahip_karari_bekliyor` yazılmalı"
                    .into(),
            );
        }

        // The CLI column (plan/13 editörsüz kararı): a CLI form, a new item that adds it, or an
        // exception with its reason.
        let cli = str_field(m, "cli").unwrap_or("");
        let cli_durum = str_field(m, "cli_durum").unwrap_or("");
        let exception = cli.starts_with("İSTİSNA:");
        match cli_durum.split_once(' ') {
            _ if cli_durum.is_empty() => {}
            None if cli_durum == "var" || cli_durum == "istisna" => {}
            Some(("yeni-madde", it)) if item_id_re().is_match(it) => {}
            _ => p(format!(
                "`cli_durum: {cli_durum}` geçersiz; olabilecekler: var, istisna, yeni-madde <madde>"
            )),
        }
        if cli_durum == "istisna" {
            let reason = cli.strip_prefix("İSTİSNA:").unwrap_or("").trim();
            if !exception || reason.is_empty() {
                p("`cli_durum: istisna` ise `cli` \"İSTİSNA: <gerekçe>\" olmalı".into());
            }
        } else if exception && cli_durum == "var" {
            // `İSTİSNA` + `yeni-madde`: the window part has no CLI form, the rest comes with a new
            // item (ERS-01: the TUI's `--plain` mode in j2czny). `İSTİSNA` + `var` contradicts itself.
            p("`cli` bir istisna ama `cli_durum: var`".into());
        }

        if durum == "birakildi" {
            match m.get("birakma").and_then(Value::as_mapping) {
                None => {
                    p("`durum: birakildi` için `birakma` (sahip, tarih, gerekce) gerekli".into())
                }
                Some(b) => {
                    for k in unknown_keys(b, BIRAKMA_FIELDS) {
                        p(format!("`birakma` içinde bilinmeyen alan `{k}`"));
                    }
                    for k in BIRAKMA_FIELDS {
                        if str_field(b, k).is_none_or(|s| s.trim().is_empty()) {
                            p(format!("`birakma.{k}` eksik"));
                        }
                    }
                }
            }
        } else if m.contains_key("birakma") {
            p("`birakma` yalnız `durum: birakildi` satırında olur".into());
        }

        if !id.is_empty() {
            parity.rows.push(Row {
                id,
                alan,
                ozellik: str_field(m, "ozellik").unwrap_or("").to_owned(),
                maddeler,
                denetim: str_field(m, "denetim").unwrap_or("").to_owned(),
                cli_durum: cli_durum.to_owned(),
            });
        }
    }
    (parity, problems)
}

/// A feature heading of plan/01: `3.N` for "### 3.N Title" in §3, `6.N` for "N. **Title:**" in §6.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    pub bolum: String,
    pub baslik: String,
}

/// The feature headings of plan/01-inventory.md: §3 (VS Code features, one by one) and §6 (the
/// day-one list). §2 lists API groups, not features, so it is not read.
pub fn inventory_headings(md: &str) -> Vec<Heading> {
    static H3: OnceLock<Regex> = OnceLock::new();
    static ITEM: OnceLock<Regex> = OnceLock::new();
    let h3 = re(&H3, r"^### (3\.\d+) (.+?)\s*$");
    let item = re(&ITEM, r"^(\d+)\. \*\*(.+?):\*\*");
    let mut out = Vec::new();
    let mut section = "";
    for line in md.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            section = rest.split('.').next().unwrap_or("");
            continue;
        }
        if section == "3" {
            if let Some(c) = h3.captures(line) {
                out.push(Heading {
                    bolum: c[1].to_owned(),
                    baslik: c[2].to_owned(),
                });
            }
        } else if section == "6" {
            if let Some(c) = item.captures(line) {
                out.push(Heading {
                    bolum: format!("6.{}", &c[1]),
                    baslik: c[2].to_owned(),
                });
            }
        }
    }
    out
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct InventoryMap {
    kaynak: String,
    basliklar: Vec<InventoryEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct InventoryEntry {
    bolum: String,
    baslik: String,
    satirlar: Vec<String>,
}

/// Every plan/01 feature heading has an entry with the same title and at least one existing row;
/// no entry names a heading or row that does not exist.
pub fn check_inventory(headings: &[Heading], map_yaml: &str, ids: &BTreeSet<&str>) -> Vec<String> {
    let mut problems = Vec::new();
    let map: InventoryMap = match serde_yaml::from_str(map_yaml) {
        Ok(m) => m,
        Err(e) => return vec![format!("envanter eşlemesi okunamadı: {e}")],
    };
    if map.kaynak.trim().is_empty() {
        problems.push("envanter eşlemesi: `kaynak` boş".into());
    }
    if headings.is_empty() {
        problems.push("plan/01'de hiç özellik başlığı bulunamadı (biçim değişti mi?)".into());
    }
    let mut by_bolum: BTreeMap<&str, &InventoryEntry> = BTreeMap::new();
    for e in &map.basliklar {
        if by_bolum.insert(e.bolum.as_str(), e).is_some() {
            problems.push(format!("envanter §{}: iki kez yazılmış", e.bolum));
        }
    }
    for h in headings {
        match by_bolum.get(h.bolum.as_str()) {
            None => problems.push(format!(
                "envanter §{} \"{}\": eşlemede yok; en az bir satıra bağlanmalı",
                h.bolum, h.baslik
            )),
            Some(e) if e.baslik != h.baslik => problems.push(format!(
                "envanter §{}: başlık plan/01'de \"{}\", eşlemede \"{}\"",
                h.bolum, h.baslik, e.baslik
            )),
            Some(e) if e.satirlar.is_empty() => {
                problems.push(format!("envanter §{} \"{}\": satır yok", h.bolum, h.baslik))
            }
            Some(_) => {}
        }
    }
    let known: BTreeSet<&str> = headings.iter().map(|h| h.bolum.as_str()).collect();
    for e in &map.basliklar {
        if !known.contains(e.bolum.as_str()) {
            problems.push(format!(
                "envanter §{}: plan/01'de böyle bir başlık yok",
                e.bolum
            ));
        }
        for r in &e.satirlar {
            if !ids.contains(r.as_str()) {
                problems.push(format!("envanter §{}: `{r}` diye bir satır yok", e.bolum));
            }
        }
    }
    problems
}

/// Every item a row names (in `maddeler` or `cli_durum: yeni-madde <id>`) has a file in `items`.
pub fn check_items(parity: &Parity, items: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    for r in &parity.rows {
        let extra = r.cli_durum.strip_prefix("yeni-madde ");
        for it in r.maddeler.iter().map(String::as_str).chain(extra) {
            if item_id_re().is_match(it) && !items.join(format!("{it}.md")).is_file() {
                problems.push(format!(
                    "{}: `{it}` maddesi {} içinde yok",
                    r.id,
                    items.display()
                ));
            }
        }
    }
    problems
}

/// The output of `acceptance/tools/v2-pass-names.mjs`.
#[derive(Debug, Deserialize)]
pub struct PassNames {
    pub kaynak: serde_json::Value,
    pub ozet: serde_json::Value,
    pub dosyalar: Vec<PassFile>,
}

#[derive(Debug, Deserialize)]
pub struct PassFile {
    pub dosya: String,
    pub pass_sayisi: usize,
    pub pass: Vec<String>,
    #[serde(default)]
    pub toplu_denetim: Option<usize>,
    #[serde(default)]
    pub fail: Vec<String>,
}

impl PassNames {
    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("v2-pass-names.json okunamadı: {e}"))
    }
}

/// The v2 test files a `denetim` text names after `v2-test:`, e.g.
/// `"madde ölçütü + v2-test: link-hub, mcp-server (beta.22)"` → `[link-hub, mcp-server]`.
pub fn cited_tests(denetim: &str) -> Vec<String> {
    static NAME: OnceLock<Regex> = OnceLock::new();
    static PAREN: OnceLock<Regex> = OnceLock::new();
    let name = re(&NAME, r"^[a-z0-9][a-z0-9-]*$");
    let paren = re(&PAREN, r"\([^)]*\)");
    let mut out = Vec::new();
    for part in denetim.split("v2-test:").skip(1) {
        let part = part.split(" + ").next().unwrap_or("");
        let part = paren.replace_all(part, "");
        for t in part.split(',') {
            if let Some(w) = t.split_whitespace().next() {
                if name.is_match(w) && !out.iter().any(|o| o == w) {
                    out.push(w.to_owned());
                }
            }
        }
    }
    out
}

/// What the rows and the v2 PASS list say about each other.
#[derive(Debug, Default)]
pub struct PassCoverage {
    /// Row id → test files it cites that are in the PASS list.
    pub by_row: BTreeMap<String, Vec<String>>,
    /// Test file → rows citing it.
    pub by_file: BTreeMap<String, Vec<String>>,
    /// v2 test files with PASS names that no row cites.
    pub uncited: Vec<String>,
    /// (row, file) pairs where the row cites a v2 test the PASS list does not have.
    pub unknown: Vec<(String, String)>,
}

pub fn pass_coverage(parity: &Parity, pass: &PassNames) -> PassCoverage {
    let files: BTreeSet<&str> = pass.dosyalar.iter().map(|f| f.dosya.as_str()).collect();
    let mut c = PassCoverage::default();
    for r in &parity.rows {
        for t in cited_tests(&r.denetim) {
            if files.contains(t.as_str()) {
                c.by_row.entry(r.id.clone()).or_default().push(t.clone());
                c.by_file.entry(t).or_default().push(r.id.clone());
            } else {
                c.unknown.push((r.id.clone(), t));
            }
        }
    }
    c.uncited = files
        .iter()
        .filter(|f| !c.by_file.contains_key(**f))
        .map(|f| f.to_string())
        .collect();
    c
}

fn json_str(v: &serde_json::Value, k: &str) -> String {
    match v.get(k) {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
        None => "?".into(),
    }
}

/// The generated `acceptance/v2-parity-pass.md`: for each row the v2 test files it cites, then for
/// each v2 test file its PASS names and the rows above it. Deterministic, so CI can compare it.
pub fn expand(parity: &Parity, pass: &PassNames) -> String {
    use std::fmt::Write;
    let c = pass_coverage(parity, pass);
    let mut s = String::new();
    let _ = writeln!(s, "# v2 PASS adları, satır altında (T-0.9, 73tcpn)\n");
    let _ = writeln!(
        s,
        "Üretilen dosya; elle düzenlenmez. `cargo run --manifest-path crates/faustian-parity/Cargo.toml -- expand --write` yazar, CI eskimişse kırılır.\n"
    );
    let _ = writeln!(
        s,
        "Kaynak: v2 `{}` (`{}`), `{}`, {}. {} test dosyası, {} PASS satırı, {} ayrı PASS adı, {} toplu assert denetimi.\n",
        json_str(&pass.kaynak, "v2_surum"),
        json_str(&pass.kaynak, "v2_commit"),
        json_str(&pass.kaynak, "komut"),
        json_str(&pass.kaynak, "platform"),
        json_str(&pass.ozet, "dosya"),
        json_str(&pass.ozet, "pass_satiri"),
        json_str(&pass.ozet, "ayri_pass_adi"),
        json_str(&pass.ozet, "toplu_denetim"),
    );
    let _ = writeln!(s, "## Hiçbir satırın göstermediği v2 test dosyaları\n");
    if c.uncited.is_empty() {
        let _ = writeln!(s, "Yok.\n");
    } else {
        let _ = writeln!(
            s,
            "Bu dosyaların PASS adları henüz bir satıra bağlı değil (T-2.1, jgysjx):\n"
        );
        for f in &c.uncited {
            let n = pass
                .dosyalar
                .iter()
                .find(|d| d.dosya == *f)
                .map_or(0, |d| d.pass.len());
            let _ = writeln!(s, "- `{f}` ({n} ad)");
        }
        let _ = writeln!(s);
    }
    let _ = writeln!(
        s,
        "## Satırın gösterdiği ama bu v2 koşusunda olmayan testler\n"
    );
    if c.unknown.is_empty() {
        let _ = writeln!(s, "Yok.\n");
    } else {
        let _ = writeln!(
            s,
            "Çoğu v2'nin sonraki sürümünde ya da açık PR'larda (`v2_kaynak`); v2 P2'de dondurulunca betik yeniden koşulur.\n"
        );
        let live: Vec<&str> = pass
            .kaynak
            .get("kosulmayan_canli_testler")
            .and_then(serde_json::Value::as_array)
            .map(|a| a.iter().filter_map(serde_json::Value::as_str).collect())
            .unwrap_or_default();
        for (r, f) in &c.unknown {
            let note = if live.contains(&f.as_str()) {
                " (canlı test; run.js koşmaz, gerçek simülatör ya da Docker ister)"
            } else {
                ""
            };
            let _ = writeln!(s, "- {r}: `{f}`{note}");
        }
        let _ = writeln!(s);
    }
    let _ = writeln!(s, "## Satırlar\n");
    let _ = writeln!(s, "| Satır | Özellik | v2 test dosyaları (ayrı PASS adı) |");
    let _ = writeln!(s, "|---|---|---|");
    for r in &parity.rows {
        let files = c.by_row.get(&r.id).map(|fs| {
            fs.iter()
                .map(|f| {
                    let n = pass
                        .dosyalar
                        .iter()
                        .find(|d| d.dosya == *f)
                        .map_or(0, |d| d.pass.len());
                    format!("[`{f}`](#{f}) ({n})")
                })
                .collect::<Vec<_>>()
                .join(", ")
        });
        let _ = writeln!(
            s,
            "| {} | {} | {} |",
            r.id,
            r.ozellik.replace('|', "\\|"),
            files.unwrap_or_else(|| "—".into())
        );
    }
    let _ = writeln!(s, "\n## v2 test dosyaları ve PASS adları\n");
    for f in &pass.dosyalar {
        let _ = writeln!(s, "### {}\n", f.dosya);
        let rows = c
            .by_file
            .get(&f.dosya)
            .map_or("—".to_owned(), |r| r.join(", "));
        let _ = writeln!(s, "Satırlar: {rows}. PASS satırı: {}.\n", f.pass_sayisi);
        if let Some(n) = f.toplu_denetim {
            let _ = writeln!(s, "Bu dosya ad basmıyor; assert ile {n} denetim geçti.\n");
        }
        for n in &f.pass {
            let _ = writeln!(s, "- {}", n.replace('\n', " "));
        }
        for n in &f.fail {
            let _ = writeln!(s, "- **FAIL** {}", n.replace('\n', " "));
        }
        let _ = writeln!(s);
    }
    s
}
