#!/usr/bin/env python3
"""S16 test sesi: derlemdeki 200 cümleyi macOS `say -v Yelda` ile iki farklı okumada (take) üretir,
kafe gürültüsü yapar ve SNR 5 dB'de karıştırır. Hepsi yerelde, ücretsiz.

Çıktı (--out, varsayılan /tmp/spike/2f13h8/audio):
  clean/<id>_t<1|2>.wav   16 kHz mono int16, baş ve sonda 300 ms sessizlik
  cafe/<id>_t<1|2>.wav    aynı ses + kafe gürültüsü, SNR 5 dB (konuşmanın etkin kısmına göre)
  noise/cafe.wav          gürültü kaynağı (karışık dilli kalabalık + fincan tıkırtısı + uğultu)

UYARI: Yelda yapay ve çok temiz bir ses. Sahibin sesinin yerine geçmez; motorları aynı koşulda
karşılaştırmak ve düzeneği sınamak içindir. Sahip kaydı için tools/record.py var.
"""
import argparse
import csv
import os
import subprocess
import sys
import tempfile
import wave

import numpy as np

SR = 16000
HERE = os.path.dirname(os.path.abspath(__file__))
CORPUS = os.path.join(HERE, "..", "corpus", "cumleler.tsv")

# Kafedeki konuşmalar: komut kelimesi içermeyen sıradan cümleler (Türkçe ağırlıklı, birkaç dil).
BABBLE = [
    ("Yelda", "Dün akşam annemlere gittik, yemekten sonra uzun uzun sohbet ettik ve geç döndük."),
    ("Yelda", "Bu kahvenin çekirdeği Etiyopya'dan geliyormuş, biraz meyvemsi bir tadı var bence."),
    ("Yelda", "Hafta sonu hava güzel olursa sahile inip yürüyüş yapmayı düşünüyoruz, sen de gel."),
    ("Yelda", "Kardeşimin düğünü ilkbaharda olacak, salon bulmak gerçekten çok zor oldu bu sene."),
    ("Yelda", "Metroda bugün inanılmaz kalabalık vardı, iki tren kaçırdım, işe geç kaldım yine."),
    ("Yelda", "Kedim sabahları beni uyandırmak için yüzüme patisiyle dokunuyor, çok komik oluyor."),
    ("Yelda", "Geçen ay okuduğum romanın sonu beklediğim gibi değildi ama yine de sevdim açıkçası."),
    ("Yelda", "Pazardan domates, biber, patlıcan aldım, akşama güzel bir türlü yaparım diye düşündüm."),
    ("Samantha", "I told her we should meet at the station around six, but she never called me back."),
    ("Daniel", "The match last night was unbelievable, they scored twice in the final five minutes."),
    ("Anna", "Wir wollten eigentlich ins Kino gehen, aber am Ende sind wir einfach zu Hause geblieben."),
    ("Thomas", "Je pense que nous devrions réserver une table pour samedi soir, le restaurant est petit."),
    ("Alice", "Ho comprato un nuovo cappotto ieri, era in saldi e il colore è davvero bellissimo."),
    ("Mónica", "Mi hermano vive en Barcelona desde hace tres años y dice que no piensa volver nunca."),
    ("Melina", "Το καλοκαίρι πήγαμε στο νησί και καθίσαμε δύο εβδομάδες κοντά στη θάλασσα."),
    ("Milena", "Мы долго гуляли по парку, а потом зашли в маленькое кафе на углу улицы."),
]


def say(text, path, voice="Yelda", rate=None):
    cmd = ["say", "-v", voice, "-o", path, "--data-format=LEI16@16000"]
    if rate:
        cmd += ["-r", str(rate)]
    subprocess.run(cmd + [text], check=True)


def read_wav(path):
    with wave.open(path) as w:
        assert w.getframerate() == SR and w.getnchannels() == 1 and w.getsampwidth() == 2, path
        return np.frombuffer(w.readframes(w.getnframes()), dtype=np.int16).astype(np.float32) / 32768.0


def write_wav(path, x):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    y = np.clip(x, -1.0, 1.0)
    with wave.open(path, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes((y * 32767.0).astype(np.int16).tobytes())


def active_rms(x, frame=320):
    """Konuşmanın etkin kısmının RMS'i (en gürültülü %50 çerçeve), SNR'yi sessizlik kaydırmasın."""
    n = len(x) // frame
    if n == 0:
        return float(np.sqrt(np.mean(x**2)) + 1e-9)
    e = np.sqrt(np.mean(x[: n * frame].reshape(n, frame) ** 2, axis=1))
    e = np.sort(e)[n // 2 :]
    return float(np.sqrt(np.mean(e**2)) + 1e-9)


def make_cafe(seconds, rng, tmp):
    """Kalabalık (6–8 üst üste konuşan), fincan/çatal tıkırtısı ve alçak frekanslı uğultu."""
    n = int(seconds * SR)
    out = np.zeros(n, dtype=np.float32)
    clips = []
    for i, (voice, text) in enumerate(BABBLE):
        for rate in (170, 210):
            p = os.path.join(tmp, f"b{i}_{rate}.wav")
            say(text, p, voice=voice, rate=rate)
            c = read_wav(p)
            clips.append(c / (active_rms(c) + 1e-9))
    # Her "masa" ayrı bir konuşmacı akışı; arka arkaya rastgele cümleler, aralarında kısa duraklar.
    for _talker in range(8):
        pos = int(rng.uniform(0, 2) * SR)
        gain = rng.uniform(0.25, 1.0)
        while pos < n:
            c = clips[rng.integers(len(clips))]
            end = min(n, pos + len(c))
            out[pos:end] += gain * c[: end - pos]
            pos = end + int(rng.uniform(0.2, 1.5) * SR)
    # Tıkırtılar: 2–5 kHz sönümlü sinüsler, dakikada ~40.
    t = np.arange(int(0.12 * SR)) / SR
    for _ in range(int(seconds / 60 * 40)):
        f = rng.uniform(2000, 5000)
        clink = np.sin(2 * np.pi * f * t) * np.exp(-t * rng.uniform(25, 60)) * rng.uniform(0.5, 2.0)
        p = rng.integers(0, n - len(t))
        out[p : p + len(t)] += clink.astype(np.float32)
    # Uğultu: alçak geçiren süzgeçten geçmiş beyaz gürültü (havalandırma, kahve makinesi).
    hum = rng.standard_normal(n).astype(np.float32)
    k = np.ones(40, dtype=np.float32) / 40
    hum = np.convolve(hum, k, mode="same") * 0.6
    out += hum
    return out / (np.max(np.abs(out)) + 1e-9) * 0.9


def mix(speech, noise, snr_db, rng):
    start = rng.integers(0, len(noise) - len(speech) - 1)
    seg = noise[start : start + len(speech)].copy()
    s = active_rms(speech)
    nr = float(np.sqrt(np.mean(seg**2)) + 1e-9)
    seg *= s / nr / (10 ** (snr_db / 20))
    y = speech + seg
    peak = np.max(np.abs(y))
    if peak > 0.99:
        y = y / peak * 0.99
    return y


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default="/tmp/spike/2f13h8/audio")
    ap.add_argument("--snr", type=float, default=5.0)
    ap.add_argument("--seed", type=int, default=16)
    a = ap.parse_args()
    rng = np.random.default_rng(a.seed)
    rows = list(csv.DictReader(open(CORPUS, encoding="utf-8"), delimiter="\t"))
    pad = np.zeros(int(0.3 * SR), dtype=np.float32)
    with tempfile.TemporaryDirectory() as tmp:
        noise_path = os.path.join(a.out, "noise", "cafe.wav")
        if os.path.exists(noise_path):
            noise = read_wav(noise_path)
        else:
            noise = make_cafe(240, rng, tmp)
            write_wav(noise_path, noise)
        # İki okuma: take 1 normal hız, take 2 biraz hızlı ("tekrar" denince ikinci söyleyiş).
        for r in rows:
            for take, rate in ((1, 175), (2, 205)):
                p = os.path.join(tmp, "s.wav")
                say(r["text"], p, rate=rate)
                sp = np.concatenate([pad, read_wav(p), pad])
                write_wav(os.path.join(a.out, "clean", f"{r['id']}_t{take}.wav"), sp)
                write_wav(os.path.join(a.out, "cafe", f"{r['id']}_t{take}.wav"), mix(sp, noise, a.snr, rng))
    print(f"{len(rows)} cümle × 2 okuma → {a.out}", file=sys.stderr)


if __name__ == "__main__":
    main()
