"""cbs19b: shots-raw/screenshots/*.png (frame.mjs) → design/screenshots/*.webp (kayıplı).
Pillow (HPND lisansı) gerekir. Kullanım: python3 design/tools/pack-screenshots.py [kalite] [--raw dizin] [--out dizin]"""
import os, sys
from PIL import Image
here = os.path.dirname(os.path.abspath(__file__))
args = sys.argv[1:]
def opt(name, default):
    return args[args.index(name) + 1] if name in args else default
raw, out = opt('--raw', os.path.join(here, '..', 'shots-raw', 'screenshots')), opt('--out', os.path.join(here, '..', 'screenshots'))
q = int(args[0]) if args and args[0].isdigit() else 50
os.makedirs(out, exist_ok=True)
n = 0
for f in sorted(os.listdir(raw)):
    if f.endswith('.png'):
        Image.open(os.path.join(raw, f)).convert('RGB').save(os.path.join(out, f[:-4] + '.webp'), 'WEBP', quality=q, method=6)
        n += 1
print(f'{n} görüntü → design/screenshots')
