---
id: utovlt
parent: hexhor
order: "bx"
title: "Sohbet sayfasının belleği uzun sohbette büyümüyor"
status: accepted
flags: [gorunen]
createdBy: agent Düdüklü Vahit
created: 2026-12-27T13:45:25Z
updated: 2026-12-30T12:25:25Z
rev: 10
account: claude-altay-ea-claude
---
#652 büyümeyi azalttı, durdurmadı; sürüm paketinde ölçüm bekleniyor.

Sürüm paketinde ölçüldü (Uşak 95): on tur sonunda 321 MB yerine 147 MB; tur başına hâlâ yaklaşık +4,7 MB büyüyor ve boşta geri verilmiyor. Sıradaki deneme: yalnız son bloğu yeniden çizmek.

28 Aralık ölçümü (dvvkc0, v3 7d06414a, sürüm paketi, 3 koşu × 10 tur, ~570 satırlık cevap): sohbet sayfası tur başına 4–5 MB büyüyor (bir koşuda 11 MB), boşta geri vermiyor; 10 turda ~110–190 MB. Büyümenin yarısı WebKit belleği (DOM/JS), yarısı eski cevapların grafik katmanları. Ölü düğüm birikmiyor. Kapanmadı; nedeni ayırmak için iki ölçüm daha yapılıyor.

29 Aralık ikinci ölçüm (dvvkc0, v3 7d06414a, ürüne değişiklik yok): önceki notun "yarısı grafik katmanları" kısmı yanlış çıktı. Grafik belleği ilk turda bir kez ~30 MB alıyor, sonra turla büyümüyor. Eski cevapların içi boşaltılınca da (DOM ~5650 yerine ~630 düğüm) WebKit belleği aynı hızla büyüyor; eski cevapların DOM'u 10 turda yalnız ~4 MB tutuyor. Büyümenin asıl kısmı (~4 MB/tur) DOM dışında (JS yığını, dizeler ya da ayırıcının geri vermediği bellek). Sayfa kodunda geçmiş biriktiren bir yapı bulunmadı. Boşta 60 sn geri verme yok. Ara sıra tur başına ~12 MB'lık "hızlı mod" çıkıyor, nedeni bilinmiyor. Kapanmadı. Ölçüm, v3'teki Windows proje yolu kırmızısı düzelene kadar bekliyor; sonraki adım bellek ayırma yığınlarını tur 2 ve tur 10 arasında karşılaştırmak.

29 Aralık, 3. bellek ölçümü (dvvkc0, v3 522ba3c0 release, MallocStackLogging, 2.→10. tur): footprint 64→165 MB (12,6 MB/tur). Büyümenin çoğu WebKit Malloc'ta tipsiz +78 MB ve CSS animasyon nesneleri +8,5 MB. Sebep chat.js:379 renderLog: her güncellemede `log.append(tail)` tail'i yeniden taşıyor, `.working` içindeki spin ve shimmer animasyonları iptal edilip yeniden başlıyor (turda ~525). Sayfa çizim adımı almadığı için animationcancel olayları ve KeyframeEffect'ler birikiyor. Kanıt: iki animasyon kapalıyken 2,9 MB/tur. Kalan büyüme DOM satırları (+5 MB, beklenen) ve tipsiz +9 MB. Koordinatör kararı: düzeltme dvvkc0'da (tail yalnız son çocuk değilken eklenir), sonrasında aynı yöntemle yeniden ölçüm. Önceki 'hızlı mod' gözlemi geçersiz (style-src 'self' yüzünden <style> kuralları uygulanmamıştı).

29 Aralık, #1196 (14b9c391) birleşti: tail yalnız son çocuk değilken ekleniyor; çalışma işaretinin animasyonları bir tur boyunca aynı kalıyor (drive testi, düzeltmesiz kırmızı). Yeniden ölçüm (release, 2.→10. tur, 3 koşu): 12,6 MB/tur'dan 4,4–8,9 MB/tur'a indi; CSS animasyon birikimi (tipli +8,5 MB, 4.200 olay) kalktı. Kalan: tipsiz WebKit Malloc +32–58 MB / 8 tur, yığını libpas yüzünden görünmüyor. Önceki '~18 KB/animasyon' bağı yanlıştı. Sonraki adım: __XPC_Malloc=1 ile sistem malloc'unda yığınlar. Madde açık.

29 Aralık, kalan büyümenin sebebi (dvvkc0, sistem malloc'u, release 14b9c391): uygulamanın sayfaya her güncellemeyi ayrı bir betik metni olarak göndermesi (evaluateJavaScript, `window.__faustian.receive({...})`). JSC kaynak metnine göre anahtarlanmış bir önbellekte her farklı betiği tutuyor (~26 KB/betik). Deney: 4600 farklı 12 KB betik → footprint 28→147 MB; 4600 tıpatıp aynı betik → 28→29 MB; 120 KB'lık betikler tutulmuyor; 12000'de budanıyor (1596 kaldı). Uzun turda ~550 güncelleme/tur bunu açıklıyor. Koordinatör kararı: sayfaya giden zarflar sabit gövdeli tek girişle, veri argüman olarak gidecek; önce macOS (callAsyncJavaScript), sonra Linux (webkit_web_view_call_async_javascript_function), Windows önce ölçülecek (PostWebMessageAsJson).

29 Aralık, #1216 (12bcbbe1), macOS: zarflar ilk gezintiden sonra `callAsyncJavaScript` ile tek ve hiç değişmeyen bir gövdeyle gidiyor, zarfın JSON'u argüman. Release paket, slow tur ×10: eskiden 6,9–9,6 MB/tur ve tur başına ~4,5k CachedScriptFetcher; şimdi 1,9–2,2 MB/tur, CachedScriptFetcher artmıyor. Kalan ~2 MB/tur kaydın kendi DOM'u. Sıra testi (400 zarf, karışık yol) yeşil. Sürücünün payı ayrı sayıldı (2. ve 10. turda 5 ayrı çağrı; LOOK_AGAIN kullanılmadı). macOS işleri PR CI'ında koşmadı; yerelde smoke 7/7, drive seti 24/24, clippy. Sırada Linux (WebKitGTK 2.52.6, webkit_web_view_call_async_javascript_function), sonra Windows ölçümü.
30 Ara (dvvkc0, v3 d38fe218, release, slow ×10, heap -s sınıfları; WebKit bölgesinde yığın kaydı yok): 2.→10. tur arasındaki tipsiz büyüme toplanmamış çöp. Gizli sayfa boşta GC yapmıyor; sayfa içi GC dürtmesiyle tipsiz bellek 2. tur seviyesine iniyor; tur başı rakamlar bu yüzden 1,75–8,6 MB arasında oynuyor. Tutulan: 18,2→22,2 MB (+4,0); bunun %65'i DOM/render sınıfı, +1,8 MB tipsiz. Aynı kaydı yeniden çizen sayfa aynı belleği tutuyor, kayıt kapanınca düşmeyen parça yok. Footprint 1,75–1,9 MB/tur (#1216 sonrasıyla aynı). Kanıt: ~/faustian-kanit/utovlt-mem (s1, s2, d1–d3; heap/vmmap/rows.json, sum.py).
30 Ara, koordinatör kararı: kapanır. Ölçüt 'kayıtta olmayan birikme yok': aynı kaydı sıfırdan çizen sayfa uzun yaşamış sayfayla aynı belleği tutuyor (22,2 MB), kayıt boşaltılınca footprint 149→68 MB. %80 tipli sınıf eşiği yalnız vekildi; tipsiz 1,8 MB yığın kaydı olmadan sınıflanamıyor, ama o da yeniden çizimde aynı. Kalan büyüme kaydın kendi payı (~2 MB/tur, uzun cevapta). Yan gözlem (#log'dan çıkarılan düğümler GC'den sonra yaşıyor) ayrı madde i7tpqd.

