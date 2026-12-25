//! Synthetic chats. Nothing here comes from a real conversation: the text is built from a
//! fixed word list by a seeded generator, so every run draws the same chats.
//!
//! Items have the shape v2's chat page paints (`media/chat.js` `paint`, `media/steps.js`):
//! `user`, `agent` (Markdown), `thought`, `tool` (read, edit with a diff, execute with
//! input and output, search) and `plan`.

use serde_json::{Value, json};

/// xorshift64*: small, seeded, the same on every OS.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn draw(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A number in `0..n` (`n` at least 1).
    pub fn below(&mut self, n: usize) -> usize {
        (self.draw() % n.max(1) as u64) as usize
    }

    /// A number in `lo..=hi`.
    pub fn between(&mut self, lo: usize, hi: usize) -> usize {
        lo + self.below(hi - lo + 1)
    }

    pub fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[self.below(from.len())]
    }
}

const WORDS: &[&str] = &[
    "liste",
    "satır",
    "dosya",
    "tablo",
    "sayfa",
    "bölme",
    "başlık",
    "değer",
    "anahtar",
    "kayıt",
    "sonuç",
    "adım",
    "örnek",
    "deneme",
    "ölçüm",
    "süre",
    "bellek",
    "kare",
    "pencere",
    "görünüm",
    "ada",
    "köprü",
    "ileti",
    "zarf",
    "oturum",
    "istek",
    "yanıt",
    "sıra",
    "durum",
    "ayar",
    "the",
    "parser",
    "reads",
    "each",
    "line",
    "and",
    "keeps",
    "a",
    "small",
    "buffer",
    "when",
    "it",
    "is",
    "full",
    "we",
    "flush",
    "to",
    "disk",
    "then",
    "retry",
    "güncelle",
    "ekle",
    "kaldır",
    "oku",
    "yaz",
    "karşılaştır",
    "sırala",
    "birleştir",
    "ayır",
    "say",
];
const FILES: &[&str] = &[
    "src/liste.rs",
    "src/ayar.rs",
    "src/tablo/satir.rs",
    "src/gorunum/bolme.rs",
    "web/sayfa.js",
    "web/stil.css",
    "test/liste_test.rs",
    "belge/notlar.md",
    "araclar/olc.sh",
    "src/kopru/zarf.rs",
];
const COMMANDS: &[&str] = &[
    "cargo test -p liste",
    "cargo clippy --all-targets",
    "ls -la src",
    "grep -rn satir src",
    "node araclar/olc.js",
    "git status --short",
    "cargo build --release",
];
const LANGS: &[&str] = &["rust", "js", "sh", "json", "css"];

pub fn words(rng: &mut Rng, n: usize) -> String {
    (0..n)
        .map(|_| rng.pick(WORDS))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn sentence(rng: &mut Rng) -> String {
    let n = rng.between(6, 16);
    let mut s = words(rng, n);
    if let Some(first) = s.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    s.push('.');
    s
}

pub fn paragraph(rng: &mut Rng) -> String {
    let n = rng.between(2, 5);
    (0..n).map(|_| sentence(rng)).collect::<Vec<_>>().join(" ")
}

pub fn code(rng: &mut Rng, lines: usize) -> String {
    (0..lines)
        .map(|i| {
            let (a, b) = (rng.pick(WORDS), rng.pick(WORDS));
            match rng.below(4) {
                0 => format!("let {a}_{i} = {b}({});", rng.below(900)),
                1 => format!("    if {a} > {} {{ return {b}; }}", rng.below(90)),
                2 => format!("// {}", words(rng, 5)),
                _ => format!("fn {a}_{b}(x: usize) -> usize {{ x + {} }}", rng.below(9)),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// An agent answer in Markdown of about `chars` characters: paragraphs, a list, sometimes a
/// fenced code block, a table and inline code.
pub fn markdown(rng: &mut Rng, chars: usize) -> String {
    let mut out = String::new();
    while out.len() < chars {
        match rng.below(9) {
            0 => out.push_str(&format!("## {}\n\n", words(rng, 3))),
            1 | 2 => {
                for _ in 0..rng.between(2, 5) {
                    out.push_str(&format!("- {}\n", sentence(rng)));
                }
                out.push('\n');
            }
            3 => {
                let lines = rng.between(4, 14);
                out.push_str(&format!(
                    "```{}\n{}\n```\n\n",
                    rng.pick(LANGS),
                    code(rng, lines)
                ));
            }
            4 => {
                out.push_str("| ad | değer | not |\n|---|---|---|\n");
                for _ in 0..rng.between(2, 4) {
                    out.push_str(&format!(
                        "| {} | {} | {} |\n",
                        rng.pick(WORDS),
                        rng.below(5000),
                        words(rng, 3)
                    ));
                }
                out.push('\n');
            }
            5 => out.push_str(&format!(
                "**{}** `{}` {}\n\n",
                words(rng, 2),
                rng.pick(FILES),
                sentence(rng)
            )),
            _ => out.push_str(&format!("{}\n\n", paragraph(rng))),
        }
    }
    out
}

/// The first millisecond of 2026 (UTC) plus an offset: item times must not depend on the clock.
pub const T0_MS: u64 = 1_767_225_600_000;

pub fn user(id: &str, text: &str, n: usize) -> Value {
    json!({ "id": id, "kind": "user", "text": text, "time": T0_MS + n as u64 * 61_000 })
}

pub fn agent(id: &str, text: &str) -> Value {
    json!({ "id": id, "kind": "agent", "text": text })
}

pub fn thought(id: &str, text: &str) -> Value {
    json!({ "id": id, "kind": "thought", "text": text })
}

pub fn plan(id: &str, rng: &mut Rng) -> Value {
    let n = rng.between(3, 6);
    let done = rng.below(n + 1);
    let entries: Vec<Value> = (0..n)
        .map(|i| json!({ "text": sentence(rng), "done": i < done }))
        .collect();
    json!({ "id": id, "kind": "plan", "entries": entries })
}

/// A tool call. `status` is `in_progress`, `completed` or `failed`.
pub fn tool(id: &str, rng: &mut Rng, status: &str) -> Value {
    let file = format!("/work/ornek-proje/{}", rng.pick(FILES));
    let base = json!({
        "id": id, "kind": "tool", "status": status, "title": "", "input": "", "output": "",
        "note": "", "locations": [], "diffs": [],
    });
    let mut item = base;
    match rng.below(5) {
        0 => {
            item["toolKind"] = "read".into();
            item["title"] = format!("Read {file}").into();
            item["input"] = file.clone().into();
            item["locations"] = json!([{ "path": file, "line": rng.between(1, 400) }]);
        }
        1 | 2 => {
            let lines = rng.between(6, 30);
            let old = code(rng, lines);
            let mut lines: Vec<String> = old.lines().map(str::to_string).collect();
            for _ in 0..rng.between(1, 4) {
                let at = rng.below(lines.len());
                lines[at] = format!("let {} = {};", rng.pick(WORDS), rng.below(100));
            }
            lines.push(format!("// {}", words(rng, 4)));
            item["toolKind"] = "edit".into();
            item["title"] = format!("Edit {file}").into();
            item["input"] = file.clone().into();
            item["locations"] = json!([{ "path": file, "line": rng.between(1, 400) }]);
            item["diffs"] = json!([{ "path": file, "oldText": old, "newText": lines.join("\n") }]);
        }
        3 => {
            let command = rng.pick(COMMANDS);
            item["toolKind"] = "execute".into();
            item["title"] = command.into();
            item["note"] = command.into();
            item["input"] = command.into();
            if status != "in_progress" {
                let lines = rng.between(3, 40);
                item["output"] = (0..lines)
                    .map(|i| format!("{i:>3}  {}", words(rng, 6)))
                    .collect::<Vec<_>>()
                    .join("\n")
                    .into();
            }
        }
        _ => {
            item["toolKind"] = "search".into();
            item["title"] = format!("Search {}", rng.pick(WORDS)).into();
            item["input"] = rng.pick(WORDS).into();
            if status != "in_progress" {
                item["output"] = (0..rng.between(2, 12))
                    .map(|_| format!("{}:{}: {}", rng.pick(FILES), rng.below(300), words(rng, 5)))
                    .collect::<Vec<_>>()
                    .join("\n")
                    .into();
            }
        }
    }
    item
}

/// One finished turn: a user message, sometimes a thought and a plan, some tool calls, the
/// answer. Ids are `<prefix>-<n>`; `next` counts them.
pub fn turn(rng: &mut Rng, prefix: &str, next: &mut usize, out: &mut Vec<Value>) {
    let mut id = || {
        *next += 1;
        format!("{prefix}-{}", *next)
    };
    let n = out.len();
    out.push(user(&id(), &paragraph(rng), n));
    if rng.below(3) == 0 {
        out.push(thought(&id(), &paragraph(rng)));
    }
    if rng.below(6) == 0 {
        out.push(plan(&id(), rng));
    }
    for _ in 0..rng.between(1, 6) {
        let status = if rng.below(12) == 0 {
            "failed"
        } else {
            "completed"
        };
        out.push(tool(&id(), rng, status));
    }
    let chars = rng.between(300, 2200);
    out.push(agent(&id(), &markdown(rng, chars)));
}

/// A finished chat of exactly `items` items.
pub fn chat(seed: u64, prefix: &str, items: usize) -> Vec<Value> {
    let mut rng = Rng::new(seed);
    let mut out = Vec::with_capacity(items + 8);
    let mut next = 0;
    while out.len() < items {
        turn(&mut rng, prefix, &mut next, &mut out);
    }
    out.truncate(items);
    out
}

pub fn ids(items: &[Value]) -> Vec<Value> {
    items.iter().map(|i| i["id"].clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_chat() {
        let a = chat(7, "c1", 300);
        assert_eq!(a.len(), 300);
        assert_eq!(a, chat(7, "c1", 300));
        assert_ne!(a, chat(8, "c1", 300));
        let mut seen = std::collections::HashSet::new();
        for item in &a {
            assert!(
                seen.insert(item["id"].as_str().unwrap().to_string()),
                "duplicate id"
            );
        }
        assert_eq!(ids(&a).len(), 300);
    }

    #[test]
    fn items_have_what_the_page_reads() {
        let all = chat(3, "c", 600);
        let kinds: std::collections::HashSet<&str> =
            all.iter().map(|i| i["kind"].as_str().unwrap()).collect();
        for kind in ["user", "agent", "thought", "tool", "plan"] {
            assert!(kinds.contains(kind), "{kind}");
        }
        for item in &all {
            match item["kind"].as_str().unwrap() {
                "user" => {
                    assert!(item["time"].as_u64().unwrap() >= T0_MS && item["text"].is_string())
                }
                "tool" => {
                    // media/steps.js reads these without checking.
                    assert!(item["locations"].is_array() && item["diffs"].is_array());
                    assert!(item["toolKind"].is_string() && item["status"].is_string());
                    for d in item["diffs"].as_array().unwrap() {
                        assert!(
                            d["path"].is_string()
                                && d["oldText"].is_string()
                                && d["newText"].is_string()
                        );
                    }
                }
                "plan" => assert!(!item["entries"].as_array().unwrap().is_empty()),
                _ => assert!(item["text"].is_string()),
            }
        }
        let tools: std::collections::HashSet<&str> =
            all.iter().filter_map(|i| i["toolKind"].as_str()).collect();
        assert_eq!(tools.len(), 4);
    }

    #[test]
    fn markdown_has_blocks_and_is_about_the_size_asked() {
        let mut rng = Rng::new(1);
        let text = markdown(&mut rng, 4000);
        assert!(text.len() >= 4000 && text.len() < 6500, "{}", text.len());
        assert!(text.contains("```") && text.contains("- ") && text.contains("|---|"));
        // Nothing a real chat would hold: only the word list, digits and Markdown marks.
        assert!(!text.contains('@') && !text.contains("http"));
    }
}
