#!/usr/bin/env python3
"""Sınıf kırılımı: cevaplar (c001–c092), Türkçe komutlar, İngilizce terimli komutlar (commit, push,
PR, merge, release). İlk deneme başarısı %, motor × koşul. results/siniflar.md yazar."""
import csv
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import intent  # noqa: E402
import score  # noqa: E402

TERM = {"commit", "push", "pr", "merge", "release"}
rows = list(csv.DictReader(open(os.path.join(HERE, "..", "corpus", "cumleler.tsv"), encoding="utf-8"), delimiter="\t"))


def cls(r):
    if int(r["id"][1:]) <= 92:
        return "cevap"
    return "terim" if r["intent"] in TERM else "komut"


out = ["| Motor | Koşul | Cevap (92) % | Türkçe komut (80) % | İngilizce terimli komut (28) % |", "|---|---|---|---|---|"]
for eng in ["apple", "whisper-turbo", "whisper-small", "vosk"]:
    for cond in score.CONDS:
        raw = score.load(eng, cond)
        if raw is None:
            continue
        n, ok = {}, {}
        for r in rows:
            x = raw.get(f"{r['id']}_t1.wav", {"text": ""})
            c = cls(r)
            n[c] = n.get(c, 0) + 1
            ok[c] = ok.get(c, 0) + (score.judge(r, intent.parse(x.get("text", ""))) == "ok")
        f = lambda c: round(100 * ok[c] / n[c], 1)  # noqa: E731
        out.append(f"| {eng} | {score.COND_TR[cond]} | {f('cevap')} | {f('komut')} | {f('terim')} |")
open(os.path.join(HERE, "..", "results", "siniflar.md"), "w", encoding="utf-8").write("\n".join(out) + "\n")
print("\n".join(out))
