---
id: 9k7wqw
parent: sks0er
order: zzt
title: "Ray (Filo) ve tuval: Izgara/Yığın/Odak, 6 bölme kuralı"
status: accepted
flags: [p1, ui, sonnet]
blockedBy: [yz9pm4, ydm9g7]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-29T07:55:45Z
rev: 17
account: claude-ravenbord
effort: high
mode: auto
model: sonnet
reviewAccount: claude-ravenboard
reviewModel: opus
size: M
tool: claude
---
Canlı ajan satırları olan ray (⌘1…9, dar pencerede daralma) ve en çok 6 bölmeli tuval (sohbet, editör, fark, inceleme, önizleme, terminal); Izgara, Yığın ve Odak düzenleri. Onaylanan tasarıma göre (Kapı D-G).

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,0 kişi-hafta):
- **UI-1.7** Ray (Filo): canlı ajan satırları, ⌘1…9, 960 px'te daralma — M, P1; bağlı: UI-1.4
- **UI-1.8** Tuval: Izgara/Yığın/Odak, bölme işlemleri, 6 bölme kuralı — L, P1; bağlı: UI-1.4

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/03-ui-stack-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Kapı D-G: sahip tasarımı inceler ve onaylar (yz9pm4); Uygulama, pencere, Workspace varlıkları; state… (ydm9g7)
- Bunu bekleyenler: Sohbet bölmesi: yerel başlık + sohbet adası, c… (g3y7t7); Bekleyenler (⌘I), kullanıcı önizleme bölmesi v… (n0da5z); Erişilebilirlik iskeleti: AccessKit ağacı ve c… (vzc23z); Kapı G1: iç kullanım tamam (w8cq5q); Terminal çekmecesi kabı (içerik 05'ten) (xssa3k); Esnek arayüz · Serbest yerleştirme: her panel … (ccnvz3)
- Dalga: 15 (P1) · süre: ~2,3 kişi-hafta (insan ölçeği) · **ajan ~66 saat** (aralık 22–167 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] UI-1.7: 50 ajan akıcı kayıyor; durum olaydan ≤ 1 kare sonra değişiyor
- [x] UI-1.8: bütün bölme işlemleri çalışıyor; 7. bölmede Yığın'a geçiyor
- [x] Bölme sınırı sabit 6 değil, `ui.maxPanes` limit kaydından; Izgara / Yığın / Odak serbest yerleştirmenin hazır şablonları (test)

#950 ile: İngilizce sayfada rayda "Waiting on you", "Agents", "Review", "Projects", "History" yazıyor; önceden Bekleyenler, İnceleme, Projeler Türkçe kalıyordu. Dar rayın adları da aynı yerden geliyor.

#989 ile: 960 px'ten dar pencerede ray macOS 15'te de 56 px'lik simge şeridine iniyor. Klasik kaydırma çubuklu sistemlerde (Windows, Linux) sayfa artık 1 px taşıp kaydırma çubuğu göstermiyor. Hub, bağlantı hazır denmeden önce izleniyor; arada düşen hub artık fark ediliyor.

#1035: pencere 960 px'in altına inince ya da üstüne çıkınca dar ray o an değişiyor. 900 px'te rayın sohbetin üstüne satır olarak düştüğü ara görünüm kalktı.

Fifty (50 ajan) ölçüsü, #1069'dan sonra: bir satırın durumu hub'ın sözünden sonra yerelde 2–5 ms'de değişiyor. Linux CI'da üç ajanın ortancası ~12–13 ms (×10 koşu, test tek başına, loadavg 4–8). Koşuların ~1/10'u runner yükünden kırmızı; bu bilinen bir flaky, 16.7 ms sınırı aynı kaldı. Satırın anahtarını yalnız gösterdiği alanlardan kurmak ölçüde kazanç getirmedi (önce 12.5, sonra 13.0 ms): çalışan sohbetin satırı zaten yeniden kurulmuyor.

#1080: macOS 15'te ray 960 px çizgisinde iki yönde de doğru değişiyor (gizli, gösterilmiş, küçültülmüş, başka pencerenin arkasında); arama odağı, kelimeleri ve listenin kaydırması yerinde kalıyor.

#1081: ray baştan kurulunca aramadaki metin seçimi de kalıyor. Bilinen açık yok.

#1080: macOS 15'te pencere 960 px'ten genişken ray yeniden 240 px'lik tam raya dönüyor; dar pencerede arama kullanılınca genişliyor, bırakılınca 56 px'lik şeride iniyor. Pencere gizli, küçültülmüş ya da başka pencerenin arkasında olsa da böyle. Çizgi geçilirken aramanın odağı, yazılan kelimeler ve listenin kaydırması yerinde kalıyor.

#1081: rayın aramasında bir kelimenin bir kısmı seçiliyken pencere 960 px çizgisini geçince seçim yerinde kalıyor; imleç artık sona atlamıyor.

#1095: ray dar ve geniş arasında geçerken listenin en üstündeki sohbet yerinde kalıyor; macOS, Linux ve Windows'ta aynı.

Pencere boyutu değişince sohbet doğru yerde (#1109): macOS 15'te ve Windows'ta pencere büyütülüp küçültülünce sohbet bölümü bazen eski yerinde kalıyor, yanlış boyda görünüyordu; artık sayfanın yeni düzenindeki yerine gidiyor, önce yanlış yere de uğramıyor.

#1171 (v3 dbf040ae, c98tv5): 50 ajanlı rayda bir satırın durumu değişince satır daha çabuk değişiyor. Ekran okuyucu etiketleri artık yalnız değişen satırlar için yeniden hesaplanıyor. Hub'ın sözünden satırın değişmesine kadar Linux'ta 15, 13 ve 12 ms (üç koşunun ortancası, sınır 16,7 ms); macOS'ta 7–10 ms, Windows'ta 4–8 ms.
