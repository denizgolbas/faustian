#!/usr/bin/env python3
"""İkinci kafe gürültüsü (cafe2): synth.py'deki kafe ile aynı yapı, ama kalabalıkta Yelda yok.

Neden: makinede tek Türkçe ses var (Yelda). synth.py'nin kafesinde Türkçe masalar da Yelda; hedef
konuşmacıyla aynı ses kalabalıkta da olunca motorlar hedefi tınıdan ayıramaz. Gerçek kafede böyle
bir durum olmaz; bu yüzden ilk kafe gürültüsü gerçekte olmayacak kadar zor. cafe2 bunu ayırır:
yalnız başka dillerde konuşan kalabalık, tıkırtı ve uğultu, yine SNR 5 dB.
Kullanım: cafe2.py  → /tmp/spike/2f13h8/audio/cafe2/<id>_t<1|2>.wav
"""
import os
import sys
import tempfile

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import synth  # noqa: E402

A = "/tmp/spike/2f13h8/audio"
synth.BABBLE = [b for b in synth.BABBLE if b[0] != "Yelda"]
rng = np.random.default_rng(1616)
with tempfile.TemporaryDirectory() as tmp:
    noise = synth.make_cafe(240, rng, tmp)
synth.write_wav(os.path.join(A, "noise", "cafe2.wav"), noise)
for f in sorted(os.listdir(os.path.join(A, "clean"))):
    if f.endswith(".wav"):
        sp = synth.read_wav(os.path.join(A, "clean", f))
        synth.write_wav(os.path.join(A, "cafe2", f), synth.mix(sp, noise, 5.0, rng))
print("cafe2 yazıldı")
