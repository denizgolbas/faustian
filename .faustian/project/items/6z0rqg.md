---
id: 6z0rqg
parent: sks0er
order: su
title: "Güncelleyici: imzalı akış, kanallar, sürdürülebilir indirme ve ilerleme"
status: toReview
owner: agent Opus (6z0rqg)
pr: https://github.com/denizgolbas/faustian/pull/158
flags: [p1, release, cli, opus]
blockedBy: [wbs1te]
createdBy: agent
created: 2026-12-23T20:59:13Z
updated: 2026-12-25T01:07:58Z
rev: 11
account: claude-ravenboard
effort: high
mode: acceptEdits
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: fable
size: M
tool: claude
---
Ed25519 imzalı akış (iki düzey anahtar: çevrimdışı kök + yıllık sürüm anahtarı), ana sürüm sınırını geçmeme kuralı, kanallar, kademeli dağıtım kovası, acil durdurma; kaldığı yerden süren parçalı indirme ve uygulamada, CLI'de (`faustian update apply --json`) ilerleme. Çökme raporları ayrı maddede (tur 2).

Kaynak: plan/00-master-plan.md §5 P1 madde 8 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/08-platforms-release.md §5, §7. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 2,4 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **REL-1.4** Akış (feed) biçimi, şema, imza zinciri (kök + sürüm anahtarı), `xtask feed` — M, P1; bağlı: REL-0.4
- **REL-1.5** `faustian-update` crate'i: denetim, kanal kuralları, yayılım kovası, ana sürüm kapısı — M, P1; bağlı: REL-1.4
- **REL-1.6** Sürdürülebilir indirme ve ilerleme: uygulama bildirimi, CLI JSONL, hub olayı — M, P1; bağlı: REL-1.5

Kaynak (tur 2): plan/12-round2-decisions.md; plan/08-platforms-release-deep.md.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: sıralı — güncelleyici zinciri
- Önce bitmesi gerekenler: Deneme: sürdürülebilir güncelleyici, dosya baş… (wbs1te)
- Bunu bekleyenler: faustian-server paketi, imzalı kurulum betikle… (5xfp0y); Kapı G1: iç kullanım tamam (w8cq5q); Güncelleme: update status/check/apply/channel (xgnyww); Hazırla ve değiştir: macOS, Windows zip (sürüm… (k3mpm5)
- Dalga: 11 (P1) · süre: ~2,4 kişi-hafta (insan ölçeği) · **ajan ~53 saat** (aralık 19–134 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Üç ardışık Preview sürümünde güncelleme macOS, Windows ve Linux'ta kendiliğinden kuruldu (sürüm duman testi)
- [ ] Bilerek çökertilen test derlemesinin raporu, sahip onayından sonra sembollerle çözülmüş olarak ulaştı
- [ ] T-1.5: güncelleyici testleri (iyi güncelleme, kötü imza, yarım indirme, geri dönüş, ana sürüm atlamama)
- [ ] T-1.6: panik, hub öldürme ve takılma için çökme raporu testi üç işletim sisteminde
- [ ] REL-1.4: `schema/update-feed.v1.json` exists. `xtask feed add|pull|rollout` edits and re-signs. Clients verify the `keys.json` chain; expired and revoked keys are refused (tests). The key ceremony is written down and done once.
- [x] REL-1.5: Unit tests cover the channel moves, the rollout bucket (stable per install, 10% ± 1% over 100k ids), pulled versions, the major gate and the managed install kinds (each gives `managed`).
- [ ] REL-1.6: Throttled to 1 Mbit/s, the app notice shows MB, rate and ETA within 1 s, and Pause/Cancel work. Quitting at 60% resumes at the next start. `faustian update apply --json` streams `update.progress`. Metered networks wait or ask.
- [ ] Güncelleme kanalı (kararlı / beta) Ayarlar'dan ve `faustian update channel` ile seçiliyor; kullanılan kanal Hakkında'da ve `faustian update status`'ta görünüyor (test)
- [ ] Güncelleme denetim aralığı (6 sa) ve denetim açık/kapalı limit kaydında (test)

- **wbs1te incelemesinden şart (24 Aralık 2026):** delta uygulama sembolik bağ üzerinden yazmamalı (hedef yolun her parçası denetlenir), ve delta arşivi imzalı feed ile bağlanmalı (feed, delta dosyasının özetini taşır; özet tutmayan delta uygulanmaz). Ayrıntı: PR #122 inceleme yorumu.
