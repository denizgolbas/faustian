---
id: v57vpn
parent: sks0er
order: zzn
title: "Belirteç hattı, zorunlu a11y/test_id'li bileşenler, tema ve i18n"
status: toReview
flags: [p1, ui, sonnet]
blockedBy: [yz9pm4, 3d71k6]
createdBy: agent
owner: agent Sonnet yazar
pr: https://github.com/denizgolbas/faustian/pull/170
created: 2026-12-23T23:39:37Z
updated: 2026-12-25T18:20:09Z
rev: 12
account: claude-ravenboard
effort: high
mode: auto
model: sonnet
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: M
tool: claude
---
Crate düzeni ve erişilebilir adı ve `test_id`'si olmayan bileşeni reddeden lint; `tokens.json` → Rust ve CSS, karşıtlık denetimi; açık/koyu/yüksek karşıtlık tema geçişi (adalara da); Rust'ta TR/EN metin tabloları ve sözde dil. Onaylanan tasarıma göre (Kapı D-G).

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,2 kişi-hafta):
- **UI-1.1** Crate düzeni ve zorunlu a11y/test_id'li fa-ui bileşenleri — M, P1; bağlı: G0
- **UI-1.2** Belirteç hattı: tokens.json → tokens.rs + tokens.css + karşıtlık denetimi — M, P1; bağlı: G0
- **UI-1.3** Tema çalışma zamanı: açık/koyu/yüksek karşıtlık, sistemi izleme, adalara canlı geçiş — S, P1; bağlı: UI-1.2, UI-1.14
- **UI-1.29** i18n: Rust'ta TR/EN tabloları, adalara locale.set, sözde dil — S, P1; bağlı: UI-1.1

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/03-ui-stack-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — kısayol zinciri
- Önce bitmesi gerekenler: Kapı D-G: sahip tasarımı inceler ve onaylar (yz9pm4); Ada yöneticisi (canlı/ılık/donuk, bütçe) ve kö… (3d71k6)
- Bunu bekleyenler: Eylem kaydı, VS Code tabanlı kısayol motoru ve… (00fyzh); Komut paleti ve bildirim/onay/seçici bileşenleri (gymy0f); Kapı G1: iç kullanım tamam (w8cq5q); Uygulama, pencere, Workspace varlıkları; state… (ydm9g7); Esnek arayüz · Özelleştirme: her kısayolu yeni… (m2d5mg)
- Dalga: 13 (P1) · süre: ~2,4 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 18–123 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Yazar notu (PR #170, son tur)

Sahip kararıyla inceleme turları kalktı; yapılanlar: onaylı TR/EN ekranlarını değiştiren taşma kuralları geri alındı ve `design/i18n/PSEUDO-KIRPMALAR.md`'ye "önerilen düzeltme, sahip kararı bekliyor" diye yazıldı; `fa-ui` yerelde derleniyor ve testleri yeşil. Yapılmayanlar/açık: `same-as-base` yerelde tam kapsamla (8 birleşim) sonuna kadar koşturulmadı (hızlı kip ve selftest yeşil); `accessibility_id` GPUI ağaç dökümünde görünmediği için denetlenemiyor (README'de de yazılı); sistemin yüksek karşıtlık bayrağı işletim sisteminden okunmuyor; adalara canlı tema/locale geçişi 3d71k6'yı bekliyor.

## Acceptance

- [x] UI-1.1: a11y/test_id'siz bileşende lint kırılıyor (PR #170: tür sistemi + spec lint + GPUI ağaç dökümü lint, mutasyon sınaması CI'da)
- [x] UI-1.2: `xtask tokens --check` CI'da; bütün çiftler WCAG AA'yı geçiyor (1435 çift, 5 tema)
- [ ] UI-1.3: geçiş yerelde 1 karede (ölçüldü, testte), adalarda 1 mesajda — AÇIK: adaya canlı geçiş 3d71k6'yı bekliyor; sistemin yüksek karşıtlık bayrağı işletim sisteminden okunmuyor (GPUI 0.3.0'da API yok)
- [ ] UI-1.29: sözde dil ekran görüntülerinde kesilen metin yok — AÇIK: onaylı TR/EN tasarımı değiştirilmedi; 208 kırpma (çoğu ray satırı) design/i18n/PSEUDO-KIRPMALAR.md'de sahibe listelendi
