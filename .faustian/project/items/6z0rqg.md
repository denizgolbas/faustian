---
id: 6z0rqg
parent: sks0er
order: su
title: "Güncelleyici: imzalı akış, kanallar, sürdürülebilir indirme ve ilerleme"
status: todo
flags: [p1, release, cli, opus]
blockedBy: [wbs1te]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T07:54:00Z
rev: 4
size: M
---
Ed25519 imzalı akış (iki düzey anahtar: çevrimdışı kök + yıllık sürüm anahtarı), ana sürüm sınırını geçmeme kuralı, kanallar, kademeli dağıtım kovası, acil durdurma; kaldığı yerden süren parçalı indirme ve uygulamada, CLI'de (`faustian update apply --json`) ilerleme. Çökme raporları ayrı maddede (tur 2).

Kaynak: plan/00-master-plan.md §5 P1 madde 8 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/08-platforms-release.md §5, §7. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 2,4 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **REL-1.4** Akış (feed) biçimi, şema, imza zinciri (kök + sürüm anahtarı), `xtask feed` — M, P1; bağlı: REL-0.4
- **REL-1.5** `faustian-update` crate'i: denetim, kanal kuralları, yayılım kovası, ana sürüm kapısı — M, P1; bağlı: REL-1.4
- **REL-1.6** Sürdürülebilir indirme ve ilerleme: uygulama bildirimi, CLI JSONL, hub olayı — M, P1; bağlı: REL-1.5

Kaynak (tur 2): plan/12-round2-decisions.md; plan/08-platforms-release-deep.md.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay EA Claude (yedek: ravenbord). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Fable 5.2 (efor: high), ravenbord hesabında; yazandan farklı model ve hesap.
- İş türü: sıralı — güncelleyici zinciri: **bu iş** → Hazırla-değiştir kurulumu ve d → Preview paketleri ve sürüm dum
- Önce bitmesi gerekenler: Deneme: sürdürülebilir güncelleyici, dosya baş… (wbs1te)
- Bunu bekleyenler: Hazırla-değiştir kurulumu ve delta güncellemel… (3r3s9w); faustian-server paketi, imzalı kurulum betikle… (5xfp0y); CLI yönetim komutları: hesaplar ve kullanım, a… (gw19d6); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 6 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] Üç ardışık sürümde güncelleme çalıştı
- [ ] Bir çökme raporu uçtan uca ulaştı
- [ ] T-1.5: güncelleyici testleri (iyi güncelleme, kötü imza, yarım indirme, geri dönüş, ana sürüm atlamama)
- [ ] T-1.6: panik, hub öldürme ve takılma için çökme raporu testi üç işletim sisteminde
- [ ] REL-1.4: `schema/update-feed.v1.json` exists. `xtask feed add|pull|rollout` edits and re-signs. Clients verify the `keys.json` chain; expired and revoked keys are refused (tests). The key ceremony is written down and done once.
- [ ] REL-1.5: Unit tests cover the channel moves, the rollout bucket (stable per install, 10% ± 1% over 100k ids), pulled versions, the major gate and the managed install kinds (each gives `managed`).
- [ ] REL-1.6: Throttled to 1 Mbit/s, the app notice shows MB, rate and ETA within 1 s, and Pause/Cancel work. Quitting at 60% resumes at the next start. `faustian update apply --json` streams `update.progress`. Metered networks wait or ask.
