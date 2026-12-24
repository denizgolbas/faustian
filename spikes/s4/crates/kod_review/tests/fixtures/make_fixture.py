#!/usr/bin/env python3
"""Writes the ledger fixture of ED-S4-12 into ./review (run from this directory).

Not run by the tests: its output is checked in. It is kept so that the fixture can be read and
rebuilt. The texts are assembled here with plain string replacement, so the expected files do not
come from the code under test.

Three change sets on one file, as the hub would have recorded them (plan/04 §4):
  cs1 (chat-a): a new struct field, and the line that fills it
  cs2 (chat-b): a clearer panic message, and a new function at the end
  cs3 (chat-a): rewrites the line cs1 added, changes `describe`, adds a comment at the top
"""
import hashlib
import json
import pathlib
import shutil

root = pathlib.Path(__file__).parent / "review"
hunks = root / "golden" / "hunks.txt"
kept_hunks = hunks.read_bytes() if hunks.exists() else None
if root.exists():
    shutil.rmtree(root)
(root / "ledger").mkdir(parents=True)
(root / "golden").mkdir()
# `golden/hunks.txt` is not made here: it is the listing printed by `replay ... list`, read once by
# eye and then frozen. Keep it when rebuilding.
(root / "disk" / "src").mkdir(parents=True)

BASE = """use std::collections::HashMap;

pub struct Config {
    pub name: String,
    pub retries: u32,
}

pub fn load(path: &str) -> Config {
    let text = std::fs::read_to_string(path).unwrap();
    parse(&text)
}

fn parse(text: &str) -> Config {
    let mut values = HashMap::new();
    for line in text.lines() {
        let (key, value) = line.split_once('=').unwrap();
        values.insert(key, value);
    }
    Config {
        name: values["name"].to_string(),
        retries: values["retries"].parse().unwrap(),
    }
}

pub fn describe(config: &Config) -> String {
    format!("{} ({} retries)", config.name, config.retries)
}
"""


def swap(text, old, new):
    assert text.count(old) == 1, old
    return text.replace(old, new)


FIELD = "    pub retries: u32,\n"
FILL = '        retries: values["retries"].parse().unwrap(),\n'
FILL_1 = '        timeout_ms: values["timeout_ms"].parse().unwrap(),\n'
FILL_3 = '        timeout_ms: values.get("timeout_ms").map_or(30_000, |v| v.parse().unwrap()),\n'
READ = "    let text = std::fs::read_to_string(path).unwrap();\n"
READ_2 = '    let text = std::fs::read_to_string(path).expect("config file is readable");\n'
DESCRIBE = '    format!("{} ({} retries)", config.name, config.retries)\n'
DESCRIBE_3 = (
    '    format!(\n'
    '        "{} ({} retries, {} ms)",\n'
    '        config.name, config.retries, config.timeout_ms\n'
    '    )\n'
)
DEFAULT_2 = """
pub fn default_config() -> Config {
    parse("name=default\\nretries=3\\ntimeout_ms=30000")
}
"""
HEADER_3 = "//! Reads the service configuration.\n\n"

after1 = swap(BASE, FIELD, FIELD + "    pub timeout_ms: u64,\n")
after1 = swap(after1, FILL, FILL + FILL_1)
after2 = swap(after1, READ, READ_2) + DEFAULT_2
after3 = HEADER_3 + swap(swap(after2, FILL_1, FILL_3), DESCRIBE, DESCRIBE_3)

# Expected files, built without any diff: after3 with one change taken back. Hunks are numbered
# in file order, so change set 3 has: 1 the comment at the top, 2 the rewritten line, 3 `describe`.
reject_cs3_h2 = swap(after3, FILL_3, FILL_1)
reject_cs3_h3 = swap(after3, DESCRIBE_3, DESCRIBE)
# cs1's second hunk with cascade takes cs3's rewrite of the same line with it.
reject_cs1_h2_cascade = swap(after3, FILL_3, "")


def blob(text):
    data = text.encode()
    name = hashlib.sha256(data).hexdigest()
    path = root / "blobs" / name[:2] / name[2:]
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    return name


CS = ["01jg7k00000000000000000001", "01jg7k00000000000000000002", "01jg7k00000000000000000003"]
records = []


def add(record_type, **fields):
    records.append({"v": 1, "seq": len(records) + 1, "t": 1798142400000 + 1000 * len(records), "type": record_type, **fields})


def change_set(cs, chat, call, before, after, said):
    add("cs.open", cs=cs, chat=chat, toolCall=call, machine=None, agentName=chat, color="#3366ff",
        source="acp-diff", turn=None, said=said)
    add("file.observed", cs=cs, file=0, path="src/config.rs", before=blob(before), after=blob(after),
        kind="modified", attribution="exact", diffAlgo="histogram-v1", eol="lf", encoding="utf-8")


change_set(CS[0], "chat-a", "call-1", BASE, after1, "add a timeout setting")
change_set(CS[1], "chat-b", "call-7", after1, after2, "better error, default config")
change_set(CS[2], "chat-a", "call-2", after2, after3, "timeout is optional; show it")

(root / "format.json").write_text('{"format": "faustian-review", "v": 1}\n')
with open(root / "ledger" / "000001.jsonl", "w", newline="\n") as out:
    for record in records:
        out.write(json.dumps(record, separators=(",", ":")) + "\n")

for name, text in [
    ("disk/src/config.rs", after3),
    ("golden/base.rs", BASE),
    ("golden/after2.rs", after2),
    ("golden/reject-cs3-hunk2.rs", reject_cs3_h2),
    ("golden/reject-cs3-hunk3.rs", reject_cs3_h3),
    ("golden/reject-cs1-hunk2-cascade.rs", reject_cs1_h2_cascade),
]:
    (root / name).write_bytes(text.encode())
if kept_hunks is not None:
    hunks.write_bytes(kept_hunks)
print("written", root)
