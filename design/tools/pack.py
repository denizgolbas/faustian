"""shots-raw/*.png → shots/<ekran>/<durum>.<tema>.<dil>.webp (kayıplı, kalite 88).
Depoya giren takım: her durum koyu+TR ve açık+EN; normal durum dört birleşimin hepsi; HC'deki durumlar ayrıca dark-hc+TR.
Öteki birleşimler view.html ile canlı açılır ve check.mjs her birleşimi denetler.
Pillow (HPND lisansı) gerekir.  Kullanım: python3 design/tools/pack.py"""
import os, sys
from PIL import Image
here = os.path.dirname(os.path.abspath(__file__))
raw, out = os.path.join(here, '..', 'shots-raw'), os.path.join(here, '..', 'shots')
# Yüksek karşıtlıkta da görüntüsü tutulan durumlar (koyu·TR): ipucu rozeti --focus zeminde.
HC = {('ajanlar', 'ipucuYan')}
n = 0
for screen in sorted(os.listdir(raw)):
    d = os.path.join(raw, screen)
    if not os.path.isdir(d): continue
    for f in sorted(os.listdir(d)):
        if not f.endswith('.png'): continue
        parts = f[:-4].split('.')
        if len(parts) != 3: continue  # adlı ek görüntüler (varyant vb.) ayrı paketlenir
        state, theme, lang = parts
        keep = (theme, lang) in (('dark', 'tr'), ('light', 'en')) or state == 'normal' or ((screen, state) in HC and (theme, lang) == ('dark-hc', 'tr'))
        if not keep: continue
        os.makedirs(os.path.join(out, screen), exist_ok=True)
        Image.open(os.path.join(d, f)).convert('RGB').save(os.path.join(out, screen, f[:-4] + '.webp'), 'WEBP', quality=88, method=6)
        n += 1
print(f'{n} görüntü → design/shots')
