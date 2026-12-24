---
id: wzrxzy
parent: sks0er
order: hb
title: Bugünkü kabuk ve sohbetler web adasında
status: todo
flags: [p1, ui, sonnet]
blockedBy: [yz9pm4, 3d71k6, 9k7wqw]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T07:54:00Z
rev: 4
size: L
---
media/shell ve chat.js web görünümlerinde açılır (her görünen sohbet bölmesi kendi görünümünde, plan/12 §4): postMessage köprüsü, özel varlık şeması, yeni CSP, tema sınıfları.

Onaylanan tasarıma göre yapılır (Kapı D-G).

Kaynak: plan/00-master-plan.md §5 P1 madde 3 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/03-ui-stack.md. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 3,2 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **UI-1.17** Sohbet bölmesi: yerel başlık + sohbet adası, chat.* bağdaştırıcısı — L, P1; bağlı: UI-1.14, UI-1.8
- **UI-1.18** Kabuk adası: sayfaların taşınması ve yeni tasarıma uyarlanması — L, P1; bağlı: UI-1.14, D-G
- **UI-1.19** Pano hizmeti: yerel düzen komutları, clip.write, dosya yapıştırma — M, P1; bağlı: UI-1.17

Kaynak (tur 2): plan/12-round2-decisions.md; plan/03-ui-stack-deep.md.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: high
- Hesap önerisi: retrocket (yedek: Altay Gmail). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), Altay Gmail hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Kapı D-G: sahip tasarımı inceler ve onaylar (yz9pm4); Ada yöneticisi (canlı/ılık/donuk, bütçe) ve kö… (3d71k6); Ray (Filo) ve tuval: Izgara/Yığın/Odak, 6 bölm… (9k7wqw)
- Bunu bekleyenler: Bekleyenler (⌘I), kullanıcı önizleme bölmesi v… (n0da5z); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 11 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] Pano, Ajanlar, Projeler, İşler çalışıyor
- [ ] Sohbetler kum havuzlu çerçevelerde akıyor
- [ ] WKWebView, WebView2 ve WebKitGTK üzerinde denendi
- [ ] UI-1.17: 10'daki F-CHAT senaryoları geçiyor
- [ ] UI-1.18: her sayfa kendi sahnesiyle açılıyor
- [ ] UI-1.19: P1 için IME/pano matrisi satırları üç işletim sisteminde geçiyor
