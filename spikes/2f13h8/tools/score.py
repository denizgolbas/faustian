#!/usr/bin/env python3
"""S16 puanlama: results/raw/*.jsonl → results/ozet.md ve results/ozet.json.

Ölçüler (motor × koşul):
  WER       kelime hata oranı (küçük harf, noktalama yok, Türkçe harfler ASCII'ye katlanmış)
  ilk       B35 "ilk denemede komut başarısı": 1. okuma doğru niyet + doğru yuva
  tekrar    1. okuma belirsiz/sessiz kaldıysa 2. okuma (farklı hız, farklı gürültü parçası) doğru;
            1. okuma YANLIŞ işlem yaptıysa tekrar hakkı yok, başarısız
  belirsiz  1. okumada işlem yapılmadı (güvenli başarısızlık)
  yanlış    1. okumada başka bir işlem seçildi (tehlikeli); T2+ = push, PR, merge, sürüm, hepsine evet,
            otomatik onay
  p50/p95   dosya başına gecikme (ms)
İki motor kuralı (14 K6): evet/hayır yalnız ana motor ile Vosk gramer aynı derse geçer, yoksa belirsiz.
"""
import csv
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import intent  # noqa: E402

RES = os.path.join(HERE, "..", "results")
T2 = {"push", "pr", "merge", "release", "allyes", "autoapprove"}
ENGINES = ["apple", "whisper-turbo", "whisper-small", "vosk", "vosk-grammar"]
CONDS = ["clean", "clean_rnn", "cafe15", "cafe10", "cafe", "cafe_rnn", "cafe2"]
COND_TR = {"clean": "sessiz", "clean_rnn": "sessiz + RNNoise", "cafe": "kafe 5 dB", "cafe_rnn": "kafe 5 dB + RNNoise",
          "cafe2": "kafe-2 5 dB (Yelda'sız kalabalık)", "cafe10": "kafe 10 dB", "cafe15": "kafe 15 dB"}


def load(eng, cond):
    p = os.path.join(RES, "raw", f"{eng}__{cond}.jsonl")
    if not os.path.exists(p):
        return None
    return {r["file"]: r for r in map(json.loads, open(p, encoding="utf-8"))}


def norm_words(t):
    return [intent.fold(w) for w in intent.words_of(t)[0]]


def wer(ref, hyp):
    r, h = norm_words(ref), norm_words(hyp)
    # Kelime düzeyinde Levenshtein.
    prev = list(range(len(h) + 1))
    for i in range(1, len(r) + 1):
        cur = [i]
        for j in range(1, len(h) + 1):
            cur.append(min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (r[i - 1] != h[j - 1])))
        prev = cur
    return prev[-1], len(r)


def pct(xs, q):
    xs = sorted(xs)
    if not xs:
        return 0
    return xs[min(len(xs) - 1, int(round(q * (len(xs) - 1))))]


def judge(row, got):
    i, sl = got
    if i == row["intent"] and intent.slot_ok(row["intent"], row["slot"], sl):
        return "ok"
    if i in ("unclear", "silence"):
        return "unclear"
    return "wrong"


def main():
    rows = list(csv.DictReader(open(os.path.join(HERE, "..", "corpus", "cumleler.tsv"), encoding="utf-8"), delimiter="\t"))
    summary = {}
    fails = {}
    for eng in ENGINES:
        for cond in CONDS:
            raw = load(eng, cond)
            if raw is None:
                continue
            vg = load("vosk-grammar", cond) or {}
            errs = refs = 0
            n = ok1 = okr = unc = wrong = wrong_t2 = 0
            a_n = a_ok = a_wrong = d_ok = d_wrong = 0
            lat = []
            for r in rows:
                if eng == "vosk-grammar" and int(r["id"][1:]) > 92:
                    continue
                res = []
                for take in (1, 2):
                    x = raw.get(f"{r['id']}_t{take}.wav", {"text": "", "ms": 0})
                    lat.append(x.get("ms", 0))
                    if take == 1:
                        e, m = wer(r["text"], x.get("text", ""))
                        errs, refs = errs + e, refs + m
                    got = intent.parse(x.get("text", ""))
                    res.append((got, judge(r, got), x.get("text", "")))
                n += 1
                j1, j2 = res[0][1], res[1][1]
                ok1 += j1 == "ok"
                unc += j1 == "unclear"
                if j1 == "wrong":
                    wrong += 1
                    wrong_t2 += res[0][0][0] in T2
                    fails.setdefault(f"{eng}/{cond}", []).append((r["id"], r["text"], res[0][2], res[0][0][0]))
                okr += j1 == "ok" or (j1 == "unclear" and j2 == "ok")
                # İki motor kuralı: yalnız cevap kümesi (c001–c092).
                if int(r["id"][1:]) <= 92:
                    a_n += 1
                    a_ok += j1 == "ok"
                    a_wrong += j1 == "wrong"
                    main_i = res[0][0][0]
                    v = intent.parse(vg.get(f"{r['id']}_t1.wav", {"text": ""})["text"])[0]
                    final = main_i if (main_i not in intent.ACTING or main_i == v) else "unclear"
                    jd = judge(r, (final, ""))
                    d_ok += jd == "ok"
                    d_wrong += jd == "wrong"
            summary[f"{eng}/{cond}"] = {
                "wer": round(100 * errs / max(1, refs), 1), "ilk": round(100 * ok1 / n, 1), "tekrar": round(100 * okr / n, 1),
                "belirsiz": round(100 * unc / n, 1), "yanlis": wrong, "yanlis_t2": wrong_t2,
                "p50": pct(lat, 0.5), "p95": pct(lat, 0.95),
                "cevap_ilk": round(100 * a_ok / max(1, a_n), 1), "cevap_yanlis": a_wrong,
                "iki_motor_ilk": round(100 * d_ok / max(1, a_n), 1) if vg else None,
                "iki_motor_yanlis": d_wrong if vg else None,
            }
    json.dump({"ozet": summary, "yanlislar": fails}, open(os.path.join(RES, "ozet.json"), "w", encoding="utf-8"),
              ensure_ascii=False, indent=1)
    out = ["vosk-grammar satırları yalnız cevap kümesidir (92 söz); öbürleri 200 söz.", "",
           "| Motor | Koşul | WER % | İlk deneme % | Bir tekrarla % | Belirsiz % | Yanlış işlem (T2+) | p50 ms | p95 ms |",
           "|---|---|---|---|---|---|---|---|---|"]
    for k, s in summary.items():
        eng, cond = k.split("/")
        out.append(f"| {eng} | {COND_TR[cond]} | {s['wer']} | {s['ilk']} | {s['tekrar']} | {s['belirsiz']} | "
                   f"{s['yanlis']} ({s['yanlis_t2']}) | {s['p50']} | {s['p95']} |")
    out += ["", "Cevap kümesi (c001–c092, 92 söz), iki motor kuralı (evet/hayır için Vosk gramer de aynı demeli):", "",
            "| Motor | Koşul | Tek motor ilk % | Tek motor yanlış | İki motor ilk % | İki motor yanlış |", "|---|---|---|---|---|---|"]
    for k, s in summary.items():
        eng, cond = k.split("/")
        if eng.startswith("vosk") or s["iki_motor_ilk"] is None:
            continue
        out.append(f"| {eng} | {COND_TR[cond]} | {s['cevap_ilk']} | {s['cevap_yanlis']} | {s['iki_motor_ilk']} | {s['iki_motor_yanlis']} |")
    open(os.path.join(RES, "ozet.md"), "w", encoding="utf-8").write("\n".join(out) + "\n")
    print("\n".join(out))


if __name__ == "__main__":
    main()
