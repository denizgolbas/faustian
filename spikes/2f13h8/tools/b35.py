#!/usr/bin/env python3
"""B35 sayıları (RAPOR §4, plan/09 ve plan/14): depodaki results/raw/*.jsonl dosyalarından.

macOS yığını: Apple açık dikte + Vosk gramer. Evet/hayır yalnız ikisi aynı derse geçer (iki motor
kuralı); öbür niyetler Apple'dan. Cevaplar = c001–c092, komutlar = c093–c200.
"ilk" = 1. okuma doğru; "tekrarla" = 1. okuma doğru ya da 1. okuma belirsiz/sessiz ve 2. okuma doğru
(1. okuma yanlış işlem yaptıysa tekrar hakkı yok; score.py ile aynı kural). results/b35.md yazar.
"""
import csv
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import intent  # noqa: E402
import score  # noqa: E402


def decide(main, vg, key):
    got = intent.parse(main.get(key, {"text": ""}).get("text", ""))
    if got[0] in intent.ACTING and intent.parse(vg.get(key, {"text": ""}).get("text", ""))[0] != got[0]:
        return ("unclear", "")
    return got


def main():
    rows = list(csv.DictReader(open(os.path.join(HERE, "..", "corpus", "cumleler.tsv"), encoding="utf-8"), delimiter="\t"))
    out = ["| Koşul | Küme | n | İlk % | Bir tekrarla % |", "|---|---|---|---|---|"]
    for cond in ("clean", "cafe15", "cafe10", "cafe"):
        apple, vg = score.load("apple", cond), score.load("vosk-grammar", cond)
        if apple is None or vg is None:
            continue
        for name, sub in (("B35a cevaplar", rows[:92]), ("B35b komutlar", rows[92:])):
            first = retry = 0
            for r in sub:
                j1 = score.judge(r, decide(apple, vg, f"{r['id']}_t1.wav"))
                j2 = score.judge(r, decide(apple, vg, f"{r['id']}_t2.wav"))
                first += j1 == "ok"
                retry += j1 == "ok" or (j1 == "unclear" and j2 == "ok")
            out.append(f"| {score.COND_TR[cond]} | {name} | {len(sub)} | {100 * first / len(sub):.1f} | "
                       f"{100 * retry / len(sub):.1f} |")
    open(os.path.join(HERE, "..", "results", "b35.md"), "w", encoding="utf-8").write("\n".join(out) + "\n")
    print("\n".join(out))


if __name__ == "__main__":
    main()
