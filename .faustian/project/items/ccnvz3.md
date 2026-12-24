---
id: ccnvz3
parent: zy2eac
order: zzzzznnnn
title: "Esnek arayüz · Serbest yerleştirme: her panel her yere, bölmeler ve sekme grupları, pencereye/monitöre koparma, ray sol/sağ/gizli, taşınabilir çekmece"
status: todo
flags: [p2, ui, opus, secici]
blockedBy: [9k7wqw, 3d71k6, ydm9g7, hmas36]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T11:51:23Z
updated: 2026-12-24T11:51:23Z
rev: 1
account: claude-ravenbord
effort: medium
mode: auto
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: fable
size: L
tool: claude
---
Sahibin kararı (plan/13 'Karar: esnek arayüz'): sabit 6 bölme, yalnız Izgara/Yığın/Odak ve sabit boyutlar kalkar. Her panel (sohbet, editör, terminal, önizleme, Docker, Git, işler, Pano, Bilgisayarlar…) sürüklenip her yere bırakılır. Düzen panelleri kararlı kimlik ve türle saklar; çizim yolu (web adası ya da GPUI) düzene girmez, böylece bir yüzey ileride değişse de düzen bozulmaz. Bölme sınırı `ui.maxPanes` limit kaydından (plan/18); görünmeyen sohbetler uyur.

Kapsadığı eşitlik satırları:  (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Ray (Filo) ve tuval: Izgara/Yığın/Odak, 6 bölm… (9k7wqw); Ada yöneticisi (canlı/ılık/donuk, bütçe) ve kö… (3d71k6); Uygulama, pencere, Workspace varlıkları; state… (ydm9g7); İşletim sistemine göre pencere çerçevesi (traf… (hmas36)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Esnek arayüz · Kayıtlı ve betiklenebilir düzen… (dg59ey)
- Dalga: 23 (P2) · süre: ~2,0 kişi-hafta (insan ölçeği) · **ajan ~45 saat** (aralık 16–113 sa; plan/15 Tur 3b)

Kaynak: plan/13 'Karar: esnek arayüz' ve plan/03 sahip kararı (Tur 4h). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Her panel türü sürüklenip başka bir bölmenin kenarına (yatay / dikey bölme) ya da sekme grubuna bırakılıyor; boyutlar sürükleyerek değişiyor ve kaydediliyor (E2E, 3 OS)
- [ ] Panel yeni pencereye ve ikinci monitöre koparılıyor; geri bırakılabiliyor; yeniden başlatmada yerinde açılıyor (E2E)
- [ ] Ray solda, sağda ya da gizli; alt çekmece taşınabiliyor; seçim Ayarlar, `faustian ui` ve MCP'den (0tp3s2 tablo testi)
- [ ] Bölme sayısı `ui.maxPanes` limitinden; aşılınca panel sekme olarak açılıyor ve limitin adı söyleniyor; görünmeyen sohbetler uyuyor, canlı ada sayısı `ui.liveIslands` ile sınırlı (bellek testi)
- [ ] Yüzey değiştirme testi: bir panel türünün çizim yolu web adasından GPUI'ye çevrilince kayıtlı düzenler değişmeden açılıyor (düzen altın testi)
- [ ] Izgara / Yığın / Odak hazır şablonlar olarak kalıyor (9k7wqw testleri yeşil)
