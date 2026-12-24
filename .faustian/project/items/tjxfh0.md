---
id: tjxfh0
parent: zy2eac
order: wy
title: "Test T-2.8: işletim sistemi girdi paketi ve erişilebilirlik"
status: todo
flags: [sonnet]
createdBy: agent
draft: true
created: 2026-12-23T21:36:19Z
updated: 2026-12-24T10:24:03Z
rev: 5
account: claude-retrocket
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-ravenboard
reviewModel: opus
size: S
tool: claude
---
Türkçe Q ve ölü tuşlar; editörde ve sohbet kutusunda Japonca/Çince IME; yerel ↔ web odak geçişi; dosya penceresi; bildirimdeki "İzin ver"; dosya sürükleme; URL şeması. Erişilebilirlik ağacı denetimleri (S2 geçtiyse) ya da işletim sistemi başına 30 dakikalık elle ekran okuyucu betiği.

Kaynak: plan/00-master-plan.md §5 P2 madde 8 ve §8 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/10-testing.md §8. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-retrocket` (retrocket)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımsız
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g)
- Dalga: 23 (P2) · süre: ~0,5 kişi-hafta (insan ölçeği) · **ajan ~13 saat** (aralık 5–32 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Girdi paketi referans makinelerde her gece yeşil
- [ ] Erişilebilirlik paketi ya da elle betik G2 için yapıldı
- [ ] Yüksek karşıtlık teması ve yazı boyutu büyütme çalışıyor; telefonun VoiceOver etiketleri v3 hub'la da okunuyor (denetim)
