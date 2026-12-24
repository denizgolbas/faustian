#!/usr/bin/env python3
"""S16: her motoru her koşulda bütün dosyalara çalıştırır, results/raw/<motor>__<koşul>.jsonl yazar.

Motorlar (hepsi yerel, ücretsiz):
  apple          Speech › DictationTranscriber tr-TR, cihaz üstü (apple-batch), terim listesi ile
  whisper-small  whisper.cpp + ggml-small (MIT), whisper-server, Metal, prompt = terim listesi
  whisper-turbo  whisper.cpp + ggml-large-v3-turbo-q5_0 (MIT), aynı
  vosk           Vosk vosk-model-small-tr-0.3 (Apache-2.0), serbest
  vosk-grammar   aynı model, kapalı küme (yalnız cevap kelimeleri + [unk]); yalnız c001–c092
Koşullar: klasör adları (clean, cafe, clean_rnn, cafe_rnn) --audio altında.
Gecikme: dosya tamamen verildikten sonra sonuca kadar geçen süre (model sıcak, yükleme hariç).
"""
import argparse
import json
import os
import subprocess
import sys
import time
import wave

import requests

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import intent  # noqa: E402

SPIKE = "/tmp/spike/2f13h8"
WHISPER = {
    "whisper-small": "ggml-small.bin",
    "whisper-turbo": "ggml-large-v3-turbo-q5_0.bin",
}


def files(audio, cond, only_answers=False):
    d = os.path.join(audio, cond)
    out = sorted(f for f in os.listdir(d) if f.endswith(".wav"))
    if only_answers:
        out = [f for f in out if int(f[1:4]) <= 92]
    return [os.path.join(d, f) for f in out]


def run_apple(paths):
    hints = ",".join(intent.HINTS)
    p = subprocess.run([os.path.join(SPIKE, "apple-batch"), "--hints", hints], input="\n".join(paths),
                       capture_output=True, text=True, check=True)
    return [json.loads(line) for line in p.stdout.splitlines() if line.strip()]


def run_whisper(name, paths, port=8716):
    srv = subprocess.Popen([os.path.join(SPIKE, "dl/whisper.cpp/build/bin/whisper-server"), "-m",
                            os.path.join(SPIKE, "dl/models", WHISPER[name]), "-l", "tr", "--port", str(port),
                            "-t", "8"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        url = f"http://127.0.0.1:{port}/inference"
        for _ in range(300):
            try:
                requests.get(f"http://127.0.0.1:{port}/", timeout=1)
                break
            except Exception:
                time.sleep(0.2)
        prompt = ", ".join(intent.HINTS) + "."
        out = []
        # Isınma: ilk istek Metal çekirdeklerini derler.
        for path in [paths[0]] + paths:
            t0 = time.time()
            with open(path, "rb") as fh:
                r = requests.post(url, files={"file": fh}, data={"response_format": "verbose_json", "prompt": prompt,
                                                                 "temperature": "0.0", "language": "tr"}, timeout=120)
            ms = int((time.time() - t0) * 1000)
            j = r.json()
            probs = [w["probability"] for s in j.get("segments", []) for w in s.get("words", [])]
            out.append({"file": os.path.basename(path), "text": j.get("text", "").strip(),
                        "conf": sum(probs) / len(probs) if probs else 0.0, "ms": ms})
        return out[1:]
    finally:
        srv.terminate()
        srv.wait()


def run_vosk(paths, grammar=False):
    import vosk

    vosk.SetLogLevel(-1)
    model = vosk.Model(os.path.join(SPIKE, "dl/vosk-model-small-tr-0.3"))
    g = None
    if grammar:
        # Soru ekleri ve geri alma kelimeleri de gramerde olmalı: yoksa Vosk onları düşürür ve
        # "olur mu" → "olur" (evet), "evet ama sonra" → "evet onayla" olur (S16 bulgusu).
        extra = set(intent.NEGATORS) | {"mi", "mı", "mu", "mü"}
        g = json.dumps(sorted({p for v in intent.PHRASES.values() for p in v} | intent.FILLERS | extra) + ["[unk]"],
                       ensure_ascii=False)
    out = []
    for path in paths:
        w = wave.open(path)
        data = w.readframes(w.getnframes())
        t0 = time.time()
        rec = vosk.KaldiRecognizer(model, 16000, g) if g else vosk.KaldiRecognizer(model, 16000)
        rec.SetWords(True)
        rec.AcceptWaveform(data)
        res = json.loads(rec.FinalResult())
        ms = int((time.time() - t0) * 1000)
        words = res.get("result", [])
        conf = sum(x["conf"] for x in words) / len(words) if words else 0.0
        text = res.get("text", "").replace("[unk]", "").strip()
        out.append({"file": os.path.basename(path), "text": text, "conf": conf, "ms": ms})
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--audio", default=os.path.join(SPIKE, "audio"))
    ap.add_argument("--out", default=os.path.join(HERE, "..", "results", "raw"))
    ap.add_argument("--engines", default="apple,whisper-small,whisper-turbo,vosk,vosk-grammar")
    ap.add_argument("--conds", default="clean,cafe,clean_rnn,cafe_rnn")
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    for eng in a.engines.split(","):
        for cond in a.conds.split(","):
            paths = files(a.audio, cond, only_answers=(eng == "vosk-grammar"))
            dest = os.path.join(a.out, f"{eng}__{cond}.jsonl")
            if os.path.exists(dest) and sum(1 for _ in open(dest)) >= len(paths):
                print(f"{eng} {cond}: zaten var, atlandı", file=sys.stderr, flush=True)
                continue
            t0 = time.time()
            if eng == "apple":
                rows = run_apple(paths)
            elif eng in WHISPER:
                rows = run_whisper(eng, paths)
            elif eng == "vosk":
                rows = run_vosk(paths)
            else:
                rows = run_vosk(paths, grammar=True)
            with open(dest, "w", encoding="utf-8") as fh:
                for r in rows:
                    fh.write(json.dumps(r, ensure_ascii=False) + "\n")
            print(f"{eng} {cond}: {len(rows)} dosya, {time.time() - t0:.0f} sn", file=sys.stderr, flush=True)


if __name__ == "__main__":
    main()
