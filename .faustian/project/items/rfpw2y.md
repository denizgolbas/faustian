---
id: rfpw2y
parent: bgrx3g
order: v
title: "Test T-3.5: betikli geçiş provası (üç işletim sistemi)"
status: todo
flags: []
createdBy: agent
draft: true
created: 2026-12-23T21:36:19Z
updated: 2026-12-23T21:36:19Z
rev: 1
size: M
---
v2 biçiminde gerçekçi veriyle bir sanal makine → v3'e güncelle → denetimler → v2'ye geri dön → denetimler. MSIX 2.x → 3.x yükseltmesi uygulama verisini koruyor. 08 risk 4 listesindeki (v2'nin ~/.faustian dışına yazdığı) her yerin bir denetimi var.

Kaynak: plan/00-master-plan.md §5 P3 madde 6 ve §8 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/10-testing.md §8. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Acceptance

- [ ] Prova macOS, Windows ve Linux'ta yeşil
- [ ] MSIX yükseltmesinde veri korunuyor
- [ ] v2 yuvaları listesinin her satırı denetleniyor
