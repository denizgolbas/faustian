---
id: zna5th
parent: 37fmyg
order: fo
title: "Deneme S2: GPUI ile ekran okuyucu"
status: done
flags: [p0, ui, opus]
blockedBy: [gnqk3g]
createdBy: agent
created: 2026-12-23T20:59:13Z
updated: 2026-12-29T08:32:51Z
rev: 13
owner: agent Maraba Faik
pr: https://github.com/denizgolbas/faustian/pull/151
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenboard
reviewModel: sonnet
size: L
tool: claude
---
Atılacak deneme kodu (ayrı, geçici bir depoda). Liste, düğme ve metin alanı olan bir pencere; VoiceOver, Narrator/NVDA ve Orca ile denenir.

Kaynak: plan/00-master-plan.md §5 P0, S2 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/03-ui-stack.md. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 3,8 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **UI-S2.1** Anlamsal ağaç + AccessKit macOS (VoiceOver) — M, P0; bağlı: UI-S1.1
- **UI-S2.2** Windows UIA (Narrator, NVDA) — M, P0; bağlı: UI-S2.1
- **UI-S2.3** Linux AT-SPI (Orca) — M, P0; bağlı: UI-S2.1
- **UI-S2.4** Ada alt ağacının birleşmesi ve odak sırası — S, P0; bağlı: UI-S2.1, UI-S1.7
- **UI-S2.5** Editör satır metni düğümü denemesi — M, P0; bağlı: UI-S2.1
- **UI-S2.6** Ekran okuyucu için yazılı cevap + CI ağaç yoklama betiği — S, P0; bağlı: UI-S2.2…UI-S2.5

Kaynak (tur 2): plan/12-round2-decisions.md; plan/03-ui-stack-deep.md.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: GPUI sürümünü sabitle; 6 hedefte merhaba pence… (gnqk3g); Odak devri: focus.enter/leave, ayrılmış kısayo… (h5mf9j)
- Bunu bekleyenler: Kapı G0: yapıma geç / geçme (pekyk9); Erişilebilirlik iskeleti: AccessKit ağacı ve c… (vzc23z)
- Dalga: 5 (P0) · süre: ~4,0 kişi-hafta (insan ölçeği) · **ajan ~83 saat** (aralık 30–210 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] Üç işletim sisteminde sonuç yazıldı
- [x] Sahip için bir sayfalık özet: üç sistemde okunan ve okunmayan öğe sayısı ve öneri
- [x] T-0.8: işletim sistemi erişilebilirlik ağacı betikle okundu; B test paketinin olup olmayacağına karar verildi
- [ ] UI-S2.1: VoiceOver liste, düğme ve metin alanını rol ve adıyla okuyor
- [ ] UI-S2.2: aynı denetimler Narrator ve NVDA'da geçiyor
- [ ] UI-S2.3: aynı denetimler Orca'da geçiyor
- [ ] UI-S2.4: okuyucu bölme adından sonra adaya giriyor; Tab sırası planla aynı
- [ ] UI-S2.5: üç işletim sisteminde geçerli satır ve imleç hareketi okunuyor
- [x] UI-S2.6: sahip çıtayı kabul etti (Q17); yoklama CI'da koşuyor

UI-S2.6: Q17 çıtası kabul (koordinatör, sahip onayları 29 Aralık'ta devredildi): yerel parçalarda ekran okuyucu ilk sürümde temel düzeyde (odak ve metin) geçişe kadar, tam destek 3.0'dan sonra. Linux yoklaması #1183 (v3 140180d8, Uşak 93) ile odağı bekliyor; CI'da yeşil (koşu 52471973225). Gerçek ekran okuyucularla dinleme (S2.1–S2.5) insan oturumunda.
