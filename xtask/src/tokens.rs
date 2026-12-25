//! `cargo xtask tokens [--check]` (item v57vpn, UI-1.2).
//!
//! The token source is `design/tokens/tokens.json`; `node design/tools/tokens.mjs` generates
//! `design/tokens.css`, `crates/faustian-tokens/src/generated.rs` and the catalogue data from it
//! (item 0mf43w). This command is the Rust-side gate on top of that single pipeline:
//!
//! 1. runs the generator (`--check`: with its own `--check`, so a stale generated file fails);
//! 2. recomputes every WCAG contrast pair of `contrastPairs` for every theme in Rust, from the
//!    source file, independently of the JavaScript check, and fails on any pair under its
//!    minimum. A pair group this code does not know is an error, so the two checks cannot
//!    silently drift apart.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, ExitCode};

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Color {
    r: f64,
    g: f64,
    b: f64,
    a: f64,
}

fn parse(hex: &str) -> Result<Color, String> {
    let h = hex.trim().trim_start_matches('#');
    let h = match h.len() {
        3 | 4 => h.chars().flat_map(|c| [c, c]).collect::<String>(),
        6 | 8 => h.to_string(),
        _ => return Err(format!("not a color: {hex}")),
    };
    let byte =
        |i: usize| u8::from_str_radix(&h[i..i + 2], 16).map_err(|_| format!("not a color: {hex}"));
    Ok(Color {
        r: f64::from(byte(0)?),
        g: f64::from(byte(2)?),
        b: f64::from(byte(4)?),
        a: if h.len() == 8 {
            f64::from(byte(6)?) / 255.0
        } else {
            1.0
        },
    })
}

fn over(top: Color, base: Color) -> Color {
    let a = top.a;
    Color {
        r: top.r * a + base.r * (1.0 - a),
        g: top.g * a + base.g * (1.0 - a),
        b: top.b * a + base.b * (1.0 - a),
        a: 1.0,
    }
}

fn lum(c: Color) -> f64 {
    let lin = |v: f64| {
        let v = v / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

fn ratio(fg: Color, bg: Color) -> f64 {
    let f = if fg.a < 1.0 { over(fg, bg) } else { fg };
    let (a, b) = (lum(f), lum(bg));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// One theme's colors with `$extends` applied and `$`-comments dropped.
fn themes(doc: &Value) -> Result<BTreeMap<String, BTreeMap<String, Color>>, String> {
    let all = doc["color"].as_object().ok_or("no `color` table")?;
    let mut out = BTreeMap::new();
    for (name, theme) in all {
        let mut merged: BTreeMap<String, String> = BTreeMap::new();
        if let Some(base) = theme.get("$extends").and_then(Value::as_str) {
            let b = all
                .get(base)
                .ok_or(format!("{name}: unknown $extends {base}"))?;
            for (k, v) in b.as_object().into_iter().flatten() {
                if !k.starts_with('$') {
                    merged.insert(k.clone(), v.as_str().unwrap_or_default().to_string());
                }
            }
        }
        for (k, v) in theme.as_object().into_iter().flatten() {
            if !k.starts_with('$') {
                merged.insert(k.clone(), v.as_str().unwrap_or_default().to_string());
            }
        }
        let mut cols = BTreeMap::new();
        for (k, v) in merged {
            // shadows are not colors
            if k.starts_with("shadow") {
                continue;
            }
            cols.insert(
                k.clone(),
                parse(&v).map_err(|e| format!("{name}.{k}: {e}"))?,
            );
        }
        out.insert(name.clone(), cols);
    }
    Ok(out)
}

#[derive(Debug, PartialEq)]
pub struct Row {
    pub theme: String,
    pub group: String,
    pub fg: String,
    pub bg: String,
    pub ratio: f64,
    pub min: f64,
}

impl Row {
    pub fn ok(&self) -> bool {
        self.ratio >= self.min
    }
}

fn names(v: &Value) -> Vec<&str> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

fn pairs(v: &Value) -> Vec<(&str, &str)> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| Some((p.get(0)?.as_str()?, p.get(1)?.as_str()?)))
        .collect()
}

/// Every pair of `contrastPairs` for every theme.
pub fn contrast_rows(doc: &Value) -> Result<Vec<Row>, String> {
    let themes = themes(doc)?;
    let groups = doc["contrastPairs"]
        .as_object()
        .ok_or("no `contrastPairs`")?;
    let mut rows = Vec::new();
    for (theme, cols) in &themes {
        let c = |n: &str| {
            cols.get(n)
                .copied()
                .ok_or(format!("{theme}: no color `{n}`"))
        };
        for (group, g) in groups {
            if group.starts_with('$') {
                continue;
            }
            let min = g["min"].as_f64().ok_or(format!("{group}: no `min`"))?;
            let mut push = |fg: &str, bg: String, r: f64| {
                rows.push(Row {
                    theme: theme.clone(),
                    group: group.clone(),
                    fg: fg.to_string(),
                    bg,
                    ratio: r,
                    min,
                });
            };
            match group.as_str() {
                "text" | "code" | "non-text" => {
                    for fg in names(&g["fg"]) {
                        for bg in names(&g["bg"]) {
                            push(fg, bg.to_string(), ratio(c(fg)?, c(bg)?));
                        }
                    }
                }
                "on-soft" => {
                    for (fg, soft) in pairs(&g["pairs"]) {
                        for base in names(&g["base"]) {
                            push(
                                fg,
                                format!("{soft}/{base}"),
                                ratio(c(fg)?, over(c(soft)?, c(base)?)),
                            );
                        }
                    }
                }
                "code-on-diff" => {
                    for fg in names(&g["fg"]) {
                        for soft in names(&g["soft"]) {
                            for base in names(&g["base"]) {
                                push(
                                    fg,
                                    format!("{soft}/{base}"),
                                    ratio(c(fg)?, over(c(soft)?, c(base)?)),
                                );
                            }
                        }
                    }
                }
                "tint" => {
                    let alpha = g["alpha"].as_f64().ok_or("tint: no alpha")?;
                    for fg in names(&g["fg"]) {
                        for base in names(&g["base"]) {
                            let tint = Color { a: alpha, ..c(fg)? };
                            push(
                                fg,
                                format!("{fg}@{alpha}/{base}"),
                                ratio(c(fg)?, over(tint, c(base)?)),
                            );
                        }
                    }
                }
                "on-fill" => {
                    for (fg, bg) in pairs(&g["pairs"]) {
                        push(fg, bg.to_string(), ratio(c(fg)?, c(bg)?));
                    }
                }
                other => {
                    return Err(format!(
                        "contrastPairs.{other}: a group this check does not know"
                    ));
                }
            }
        }
    }
    Ok(rows)
}

pub fn run(root: &Path, check: bool) -> ExitCode {
    let mut gen_cmd = Command::new("node");
    gen_cmd.arg(root.join("design/tools/tokens.mjs"));
    if check {
        gen_cmd.arg("--check");
    }
    match gen_cmd.status() {
        Ok(s) if s.success() => {}
        Ok(_) => {
            eprintln!(
                "tokens: generated files are not what tokens.json makes (run `cargo xtask tokens`)"
            );
            return ExitCode::from(1);
        }
        Err(e) => {
            eprintln!("tokens: cannot run node: {e}");
            return ExitCode::from(1);
        }
    }
    let doc: Value = match std::fs::read_to_string(root.join("design/tokens/tokens.json"))
        .map_err(|e| e.to_string())
        .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
    {
        Ok(d) => d,
        Err(e) => {
            eprintln!("tokens: tokens.json: {e}");
            return ExitCode::from(1);
        }
    };
    let rows = match contrast_rows(&doc) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("tokens: {e}");
            return ExitCode::from(1);
        }
    };
    let bad: Vec<&Row> = rows.iter().filter(|r| !r.ok()).collect();
    for r in &bad {
        eprintln!(
            "BAD {:<10} {:<12} {} on {}: {:.2} (min {})",
            r.theme, r.group, r.fg, r.bg, r.ratio, r.min
        );
    }
    let n_themes = rows
        .iter()
        .map(|r| r.theme.as_str())
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    println!(
        "tokens: {} contrast pairs in {n_themes} themes, {} below their minimum",
        rows.len(),
        bad.len()
    );
    if bad.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real() -> Value {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../design/tokens/tokens.json");
        serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
    }

    #[test]
    fn the_real_tokens_pass_in_every_theme() {
        let rows = contrast_rows(&real()).unwrap();
        let bad: Vec<_> = rows.iter().filter(|r| !r.ok()).collect();
        assert!(bad.is_empty(), "{bad:?}");
        for t in ["dark", "light", "dark-warm", "dark-hc", "light-hc"] {
            assert!(rows.iter().any(|r| r.theme == t), "{t} was not checked");
        }
    }

    #[test]
    fn known_ratios() {
        let black = parse("#000").unwrap();
        let white = parse("#ffffff").unwrap();
        assert!((ratio(white, black) - 21.0).abs() < 1e-9);
        assert!((ratio(white, white) - 1.0).abs() < 1e-9);
    }

    // Planted faults: the check must go red for each (a check that cannot fail proves nothing).
    #[test]
    fn planted_faults_are_red() {
        let mut d = real();
        d["color"]["dark"]["tx-1"] = Value::String("#0c0c0f".into());
        assert!(
            contrast_rows(&d)
                .unwrap()
                .iter()
                .any(|r| !r.ok() && r.theme == "dark")
        );

        let mut d = real();
        d["color"]["dark-hc"]["focus"] = Value::String("#111111".into());
        assert!(
            contrast_rows(&d)
                .unwrap()
                .iter()
                .any(|r| !r.ok() && r.theme == "dark-hc")
        );

        // the inherited color is checked too: break it in the parent only
        let mut d = real();
        d["color"]["dark"]["err"] = Value::String("#202020".into());
        let rows = contrast_rows(&d).unwrap();
        assert!(
            rows.iter().any(|r| !r.ok() && r.theme == "dark-warm"),
            "warm dark inherits err"
        );

        // a transparent color is blended on its base, not compared raw
        let mut d = real();
        d["color"]["light"]["err-soft"] = Value::String("#000000ff".into());
        assert!(
            contrast_rows(&d)
                .unwrap()
                .iter()
                .any(|r| !r.ok() && r.theme == "light")
        );
    }

    #[test]
    fn unknown_names_and_groups_are_errors_not_passes() {
        let mut d = real();
        d["contrastPairs"]["text"]["fg"] = serde_json::json!(["tx-1", "no-such-color"]);
        assert!(contrast_rows(&d).is_err());
        let mut d = real();
        d["contrastPairs"]["brand-new-group"] = serde_json::json!({"min": 4.5});
        assert!(contrast_rows(&d).is_err());
    }
}
