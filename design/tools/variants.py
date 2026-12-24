"""Varyant karşılaştırma görüntüleri: A solda, B sağda, aralarında 24 px.
Kullanım: python3 variants.py <ad> <A.png> <B.png>  →  design/shots/varyant/<ad>.webp"""
import os, sys
from PIL import Image
here = os.path.dirname(os.path.abspath(__file__))
name, a, b = sys.argv[1:4]
A, B = Image.open(a).convert('RGB'), Image.open(b).convert('RGB')
gap = 24
out = Image.new('RGB', (A.width + gap + B.width, max(A.height, B.height)), (128, 128, 128))
out.paste(A, (0, 0)); out.paste(B, (A.width + gap, 0))
d = os.path.join(here, '..', 'shots', 'varyant'); os.makedirs(d, exist_ok=True)
out.save(os.path.join(d, name + '.webp'), 'WEBP', quality=88, method=6)
print('yazıldı:', os.path.join('design/shots/varyant', name + '.webp'))
