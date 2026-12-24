---
id: zna5th
parent: 37fmyg
order: fo
title: "Deneme S2: GPUI ile ekran okuyucu"
status: todo
flags: [p0, ui, opus]
blockedBy: [63sd4d, p62aa8]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T07:54:00Z
rev: 4
size: L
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

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: retrocket (yedek: Altay Gmail). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Sonnet 5.5 (efor: medium), Altay Gmail hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Deneme S1: GPUI penceresinde web görünümü adası (63sd4d); Deneme S1-b: odak devri, IME ve pano matrisi, … (p62aa8)
- Bunu bekleyenler: Kapı G0: yapıma geç / geçme (pekyk9); Erişilebilirlik iskeleti: AccessKit ağacı ve c… (vzc23z)
- Dalga: 4 (P0)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] Üç işletim sisteminde sonuç yazıldı
- [ ] Sahibe "yeterli mi" sorusu için net bir özet var
- [ ] T-0.8: işletim sistemi erişilebilirlik ağacı betikle okundu; B test paketinin olup olmayacağına karar verildi
- [ ] UI-S2.1: VoiceOver liste, düğme ve metin alanını rol ve adıyla okuyor
- [ ] UI-S2.2: aynı denetimler Narrator ve NVDA'da geçiyor
- [ ] UI-S2.3: aynı denetimler Orca'da geçiyor
- [ ] UI-S2.4: okuyucu bölme adından sonra adaya giriyor; Tab sırası planla aynı
- [ ] UI-S2.5: üç işletim sisteminde geçerli satır ve imleç hareketi okunuyor
- [ ] UI-S2.6: sahip çıtayı kabul etti (Q17); yoklama CI'da koşuyor
