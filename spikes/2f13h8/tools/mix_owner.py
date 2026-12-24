#!/usr/bin/env python3
"""Sahibin sessiz ortamda kaydettiği sözlere aynı kafe gürültüsünü SNR 5 dB'de ekler.

Kullanım: mix_owner.py <kayıt kökü>   (kökte sessiz/*.wav olmalı; kafe/*.wav yazılır)
Gürültü: synth.py'nin ürettiği /tmp/spike/2f13h8/audio/noise/cafe.wav (yoksa önce synth.py).
Gerçek kafede ayrıca kayıt yapılırsa o klasör de doğrudan run_engines.py'ye verilebilir.
"""
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import synth  # noqa: E402

root = os.path.expanduser(sys.argv[1])
noise = synth.read_wav(sys.argv[2] if len(sys.argv) > 2 else "/tmp/spike/2f13h8/audio/noise/cafe.wav")
rng = np.random.default_rng(16)
src = os.path.join(root, "sessiz")
for f in sorted(os.listdir(src)):
    if f.endswith(".wav"):
        synth.write_wav(os.path.join(root, "kafe", f), synth.mix(synth.read_wav(os.path.join(src, f)), noise, 5.0, rng))
print("kafe/ yazıldı:", root)
