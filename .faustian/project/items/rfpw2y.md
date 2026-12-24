---
id: rfpw2y
parent: bgrx3g
order: v
title: "Test T-3.5: betikli geçiş provası (üç işletim sistemi)"
status: todo
flags: [sonnet]
createdBy: agent
draft: true
created: 2026-12-23T21:36:19Z
updated: 2026-12-24T07:54:00Z
rev: 2
size: M
---
v2 biçiminde gerçekçi veriyle bir sanal makine → v3'e güncelle → denetimler → v2'ye geri dön → denetimler. MSIX 2.x → 3.x yükseltmesi uygulama verisini koruyor. 08 risk 4 listesindeki (v2'nin ~/.faustian dışına yazdığı) her yerin bir denetimi var.

Kaynak: plan/00-master-plan.md §5 P3 madde 6 ve §8 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/10-testing.md §8. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: medium
- Hesap önerisi: Altay Gmail (yedek: retrocket). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), retrocket hesabında; yazandan farklı model ve hesap.
- İş türü: bağımsız
- Bunu bekleyenler: Kapı G3: açık beta tamam, geçişe hazır (k6wbhb)
- Dalga: 24 (P3)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] Prova macOS, Windows ve Linux'ta yeşil
- [ ] MSIX yükseltmesinde veri korunuyor
- [ ] v2 yuvaları listesinin her satırı denetleniyor
