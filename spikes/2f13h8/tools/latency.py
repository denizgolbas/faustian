#!/usr/bin/env python3
"""S16 gecikme ölçümü: motorlar sırayla ve tek başına, 40 dosyada (her 5. cümlenin 1. okuması,
sessiz ve kafe 10 dB). Ana tur yoğun takas altında koştuğu için gecikmesi güvenilmezdi; bu tur
yalnız gecikme içindir. Ölçüm başında ve sonunda yük ortalaması yazılır. results/gecikme.md yazar.
"""
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import run_engines as re_  # noqa: E402
import score  # noqa: E402

A = "/tmp/spike/2f13h8/audio"


def load():
    return subprocess.run(["sysctl", "-n", "vm.loadavg"], capture_output=True, text=True).stdout.split()[1]


def main():
    ids = [f"c{i:03d}" for i in range(1, 201, 5)]
    out = ["| Motor | Koşul | n | p50 ms | p95 ms | en kısa ms | yük (önce → sonra) |", "|---|---|---|---|---|---|---|"]
    for cond in ("clean", "cafe10"):
        paths = [os.path.join(A, cond, f"{i}_t1.wav") for i in ids]
        for eng in ("apple", "whisper-turbo", "whisper-small", "vosk", "vosk-grammar"):
            ps = [p for p in paths if eng != "vosk-grammar" or int(os.path.basename(p)[1:4]) <= 92]
            l0 = load()
            if eng == "apple":
                rows = re_.run_apple(ps)
            elif eng.startswith("whisper"):
                rows = re_.run_whisper(eng, ps)
            else:
                rows = re_.run_vosk(ps, grammar=eng == "vosk-grammar")
            ms = [r["ms"] for r in rows]
            out.append(f"| {eng} | {score.COND_TR[cond]} | {len(ms)} | {score.pct(ms, 0.5)} | {score.pct(ms, 0.95)} | "
                       f"{min(ms)} | {l0} → {load()} |")
            print(out[-1], flush=True)
    open(os.path.join(HERE, "..", "results", "gecikme.md"), "w", encoding="utf-8").write("\n".join(out) + "\n")


if __name__ == "__main__":
    main()
