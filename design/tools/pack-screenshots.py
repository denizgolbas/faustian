"""cbs19b: shots-raw/screenshots/*.png (frame.mjs) → design/screenshots/*.webp (kayıplı).
Pillow (HPND lisansı) gerekir. Kullanım: python3 design/tools/pack-screenshots.py [kalite]"""
import os, sys
from PIL import Image
here = os.path.dirname(os.path.abspath(__file__))
raw, out = os.path.join(here, '..', 'shots-raw', 'screenshots'), os.path.join(here, '..', 'screenshots')
q = int(sys.argv[1]) if len(sys.argv) > 1 else 50
os.makedirs(out, exist_ok=True)
n = 0
for f in sorted(os.listdir(raw)):
    if f.endswith('.png'):
        Image.open(os.path.join(raw, f)).convert('RGB').save(os.path.join(out, f[:-4] + '.webp'), 'WEBP', quality=q, method=6)
        n += 1
print(f'{n} görüntü → design/screenshots')
