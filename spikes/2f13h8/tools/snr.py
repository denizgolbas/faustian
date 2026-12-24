#!/usr/bin/env python3
"""Aynı kafe gürültüsünü (synth.py, noise/cafe.wav) başka SNR'lerde karıştırır: SNR eğrisi için.
Kullanım: snr.py 10 15  → /tmp/spike/2f13h8/audio/cafe10, cafe15
"""
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import synth  # noqa: E402

A = "/tmp/spike/2f13h8/audio"
noise = synth.read_wav(os.path.join(A, "noise", "cafe.wav"))
for snr in map(float, sys.argv[1:]):
    rng = np.random.default_rng(16)
    out = os.path.join(A, f"cafe{int(snr)}")
    for f in sorted(os.listdir(os.path.join(A, "clean"))):
        if f.endswith(".wav"):
            synth.write_wav(os.path.join(out, f), synth.mix(synth.read_wav(os.path.join(A, "clean", f)), noise, snr, rng))
    print(out)
