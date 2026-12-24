---
id: 9k7wqw
parent: sks0er
order: zzt
title: "Ray (Filo) ve tuval: Izgara/Yığın/Odak, 6 bölme kuralı"
status: todo
flags: [p1, ui, sonnet]
blockedBy: [yz9pm4, ydm9g7]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T11:51:23Z
rev: 7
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

- [ ] UI-1.7: 50 ajan akıcı kayıyor; durum olaydan ≤ 1 kare sonra değişiyor
- [ ] UI-1.8: bütün bölme işlemleri çalışıyor; 7. bölmede Yığın'a geçiyor
- [ ] Bölme sınırı sabit 6 değil, `ui.maxPanes` limit kaydından; Izgara / Yığın / Odak serbest yerleştirmenin hazır şablonları (test)
