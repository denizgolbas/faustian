---
id: ftzhrg
parent: sks0er
order: zzzzzzw
title: "Ses · Hub: dikkat durumu, bildirim yönlendirici, teslim kaydı ve CLI komutları"
status: todo
flags: [p1, ses, hub, cli, sonnet]
blockedBy: [b353bx, ptvskp, et1qss, egt6g1]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T07:58:44Z
rev: 2
size: M
---
Bir öğe tek kanaldan gider: sesle duyulan öğe için telefon bildirimi gitmez. Her yeni işlemin bir CLI komutu var.

Alt işler:
- **SES-07** Hub: dikkat durumu, bildirim yönlendirici, teslim kaydı (tek öğe tek kanal) — M, P1; bağlı: HUB-14, HUB-24
- **SES-17** `faustian voice …` ve `faustian attention` komutları, `ops_coverage` — S, P1; bağlı: SES-07, SES-08, CLI-1.2

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-ses/03-etkilesim-tasarimi.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay EA Claude (yedek: ravenbord). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), ravenbord hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: faustiand: oturumlar hub'a taşınır, UI protoko… (b353bx); Oturum durum makinesi, izin kartları v3, kalıc… (ptvskp); Ses · faustian-voice istemcisi: voice rolü, ye… (et1qss); CLI çekirdeği: komut ağacı, çıktı katmanı, çık… (egt6g1)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 13 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] SES-07: `attention.set` bütün istemcilerde görünür; sesle duyulan öğe için telefon bildirimi 0 (S-10); duyulmayan öğe 10 dk sonra telefona tek bildirim olarak gider.
- [ ] SES-17: Her yeni ses işleminin CLI komutu ve altın testi var; `ops_coverage` yeşil.
