---
id: jgysjx
parent: zy2eac
order: v
title: "Test T-2.1: \"her v2 özelliği hâlâ çalışıyor\" kabul paketi, P2 satırları"
status: todo
flags: []
blockedBy: [73tcpn]
createdBy: agent
draft: true
created: 2026-12-23T21:36:19Z
updated: 2026-12-23T21:36:19Z
rev: 1
size: M
---
v2 dondurulur ve o etiketteki PASS listesi acceptance/v2-parity.yaml'a alınır. Her satırın v3 kanıtı (test kimliği ya da elle betik) vardır; durumu CI hesaplar; silinen ya da karantinadaki test satırı kırmızıya çevirir. Satırı yalnız sahip "dropped" yapabilir. G2'yi bu paket kapılar.

Kaynak: plan/00-master-plan.md §5 P2 madde 8 ve §8 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/10-testing.md §8. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Acceptance

- [ ] phase: P2 olan her satır auto-green ya da manual-pass
- [ ] CI tabloyu her çalışmada basıyor
- [ ] "dropped" satırların hepsinde sahibin adı ve nedeni var
