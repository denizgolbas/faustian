---
id: ydm9g7
parent: pwfs1v
order: "n"
title: "Uygulama, pencere, Workspace varlıkları; state.json ve geri yükleme"
status: running
flags: [p1, ui, opus]
blockedBy: [v57vpn, yz9pm4]
createdBy: agent Planlayıcı
created: 2026-12-24T10:00:56Z
updated: 2026-12-25T18:44:09Z
rev: 6
account: claude-retrocket
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenboard
reviewModel: sonnet
size: L
tool: claude
---
Pencere, üst çubuk, komut çubuğu, ayarlar, tuşlar maddesinin alt işi.

Alt işler:
- **UI-1.4** Uygulama, pencere, Workspace varlıkları; state.json ve geri yükleme — L, P1; bağlı: UI-1.1, D-G

Kaynak: üst madde (pwfs1v); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Pencere, üst çubuk, komut çubuğu, ayarla alt işleri
- Önce bitmesi gerekenler: Belirteç hattı, zorunlu a11y/test_id'li bileşe… (v57vpn); Kapı D-G: sahip tasarımı inceler ve onaylar (yz9pm4)
- Bunu bekleyenler: Ray (Filo) ve tuval: Izgara/Yığın/Odak, 6 bölm… (9k7wqw); İşletim sistemine göre pencere çerçevesi (traf… (hmas36); Taşıma: VS Code durumu ve ayarları, Store ayar… (nxx60h); Çoklu pencere, proje seçici, faustian-preview:… (qcvmj2) ve 3 madde daha
- Dalga: 14 (P1) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] UI-1.4: yeniden başlatınca düzen geri geliyor; bozuk dosyada .bak'a dönülüyor

Düzen yeniden açılışta geri geliyor: bölmeler ve dizilişleri (`app/panes.json`, drive testi `the_panes_and_their_layout_come_back_when_the_app_opens_again`), pencerenin yeri ve boyu (`app/window.json`). #1102 ile: okunamayan window.json, panes.json ve last-chat.json `.bak`'a taşınıyor, uygulama o kısmı temiz açıyor (drive testi `files_of_the_app_that_cannot_be_read_are_moved_aside_and_the_app_opens_clean`). Anlam, koordinatörün kararıyla: kenara koy, temiz başla; son sağlam kopyaya dönülmez. Snapshot cache bu kutunun dışında.
