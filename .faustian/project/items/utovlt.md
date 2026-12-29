---
id: utovlt
parent: hexhor
order: "bx"
title: "Sohbet sayfasının belleği uzun sohbette büyümüyor"
status: running
flags: [gorunen]
createdBy: agent Düdüklü Vahit
created: 2026-12-27T13:45:25Z
updated: 2026-12-29T06:45:41Z
rev: 5
account: claude-altay-ea-claude
---
#652 büyümeyi azalttı, durdurmadı; sürüm paketinde ölçüm bekleniyor.

Sürüm paketinde ölçüldü (Uşak 95): on tur sonunda 321 MB yerine 147 MB; tur başına hâlâ yaklaşık +4,7 MB büyüyor ve boşta geri verilmiyor. Sıradaki deneme: yalnız son bloğu yeniden çizmek.

28 Aralık ölçümü (dvvkc0, v3 7d06414a, sürüm paketi, 3 koşu × 10 tur, ~570 satırlık cevap): sohbet sayfası tur başına 4–5 MB büyüyor (bir koşuda 11 MB), boşta geri vermiyor; 10 turda ~110–190 MB. Büyümenin yarısı WebKit belleği (DOM/JS), yarısı eski cevapların grafik katmanları. Ölü düğüm birikmiyor. Kapanmadı; nedeni ayırmak için iki ölçüm daha yapılıyor.

29 Aralık ikinci ölçüm (dvvkc0, v3 7d06414a, ürüne değişiklik yok): önceki notun "yarısı grafik katmanları" kısmı yanlış çıktı. Grafik belleği ilk turda bir kez ~30 MB alıyor, sonra turla büyümüyor. Eski cevapların içi boşaltılınca da (DOM ~5650 yerine ~630 düğüm) WebKit belleği aynı hızla büyüyor; eski cevapların DOM'u 10 turda yalnız ~4 MB tutuyor. Büyümenin asıl kısmı (~4 MB/tur) DOM dışında (JS yığını, dizeler ya da ayırıcının geri vermediği bellek). Sayfa kodunda geçmiş biriktiren bir yapı bulunmadı. Boşta 60 sn geri verme yok. Ara sıra tur başına ~12 MB'lık "hızlı mod" çıkıyor, nedeni bilinmiyor. Kapanmadı. Ölçüm, v3'teki Windows proje yolu kırmızısı düzelene kadar bekliyor; sonraki adım bellek ayırma yığınlarını tur 2 ve tur 10 arasında karşılaştırmak.
