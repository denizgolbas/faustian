---
id: j2czny
parent: gwwwkc
order: zzyn
title: "CLI · Etkileşimli terminal arayüzü (TUI): sohbet listesi, sohbet görünümü, onay kartları, dürüst durumlar"
status: todo
flags: [cli, p2, sonnet]
blockedBy: [hnka7x, s8svxg, erfmnc, 79sv81, forgt9, kji5r2]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:52:21Z
updated: 2026-12-24T11:51:23Z
rev: 2
account: claude-ravenboard
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: L
tool: claude
---
Sahibin kararı (plan/13, 'Faustian editörsüz, yalnız CLI ile tam çalışır'): `faustian` tek başına çalıştırılınca bir terminal arayüzü açılır. Sol listede ana sohbetler, alt ajanlar altında katlı. Sohbet görünümü, onay kartları, dürüst durumlar (alt işler, yarım kaldı, limit doldu, bitti), Pano özeti. Hub'a CLI ile aynı işlemlerle bağlanır; kendi durumu yoktur.

Kapsadığı eşitlik satırları:  (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Okuma komutları: status, chat list/show, perm … (hnka7x); chat follow akışı: seq ile sürdürme, yeniden b… (s8svxg); Yönlendirme: chat send/start/stop/wait, --wait… (erfmnc); Sohbet seçenekleri: mode/model/effort/auto-app… (79sv81); Sohbet · Gerçek durumlar: alt işler, yarım kal… (forgt9); Sohbet · Sol listede yalnız sahibin sohbetleri… (kji5r2)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g)
- Dalga: 19 (CLI) · süre: ~2,0 kişi-hafta (insan ölçeği) · **ajan ~45 saat** (aralık 16–113 sa; plan/15 Tur 3b)

Kaynak: plan/13 'Faustian editörsüz, yalnız CLI ile tam çalışır' ve 'Sunucuya yalnız CLI kurmak yeter'; plan/17 §9 CLI sütunu (Tur 4d). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] `faustian` (argümansız, TTY'de) TUI'yi açıyor; TTY yoksa yardım basıp 2 ile çıkıyor (test)
- [ ] Sol liste ana sohbetleri gösteriyor, alt ajanlar 'N alt ajan' satırında katlı, bekleyen ve çalışan rozetleri var; `--flat` düz liste (kji5r2 ile aynı ağaç; altın ekran testi)
- [ ] Sohbet görünümü follow akışıyla canlı; mesaj yazma, ↑ ile kuyruktaki mesajı gönderme, Devam et ve Başka hesapla devam et çalışıyor (sahte ajan senaryosu)
- [ ] Onay kartı TUI'de çıkıyor; izin ver / reddet tek tuşla; başka yüzeyden cevaplanınca 1 sn içinde kapanıyor (test)
- [ ] Model, efor, kip ve hesap seçicileri TUI'de var, kullanılan değer başlıkta (0tp3s2 selectors.yaml'da 'tui' yüzeyi)
- [ ] Tamamen klavyeyle; `?` tuş listesini gösteriyor; `--plain` ekran okuyucu için düz metin, `--no-color` renksiz (test)
- [ ] TUI'de yıldız ve Önemli: 'Takipte' grubu üstte, Önemli önce; tek tuşla yıldızla / bayrakla (altın ekran testi)
