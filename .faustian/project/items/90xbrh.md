---
id: 90xbrh
parent: gwwwkc
order: zzynn
title: "CLI · Ekransız sunucu: hesap ekleme (cihaz kodu / bağlantı), faustian tools install, faustian logs, faustian setup"
status: todo
flags: [cli, p2, opus, guvenlik]
blockedBy: [zrwa3g, 460n92, btdpg3, t76b31]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:52:21Z
updated: 2026-12-24T10:52:21Z
rev: 1
account: claude-ravenboard
effort: high
mode: acceptEdits
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: fable
size: L
tool: claude
---
Sahibin kararı (plan/13, 'Sunucuya yalnız CLI kurmak yeter'): ekranı olmayan bir Linux sunucusunda tam Faustian. Ajan CLI'larının hesapları ekransız eklenir (cihaz kodu ya da başka cihazda açılan bağlantı), gerekirse ajan CLI'larını kurar, servis günlüğü okunur, ilk kurulum rehberi terminalde. Kimlik bilgisi işi olduğu için acceptEdits.

Kapsadığı eşitlik satırları:  (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: bağımlı
- Önce bitmesi gerekenler: Hesaplar ve kullanım: account add/remove/login… (zrwa3g); CLI daemon ve hub komutları: başsız kip, servi… (460n92); Ajan araçları ve girişler: bağdaştırıcılar, he… (btdpg3); CLI telefon eşleme (QR), sürücü, ajan rehberi … (t76b31)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); CLI · Ekransız sunucu kabul hattı: Docker'da t… (6nq8bx)
- Dalga: 24 (CLI) · süre: ~2,0 kişi-hafta (insan ölçeği) · **ajan ~45 saat** (aralık 16–113 sa; plan/15 Tur 3b)

Kaynak: plan/13 'Faustian editörsüz, yalnız CLI ile tam çalışır' ve 'Sunucuya yalnız CLI kurmak yeter'; plan/17 §9 CLI sütunu (Tur 4d). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] `faustian account add <araç> --device-code` ve `--link` ekransız Linux'ta (DISPLAY yok) tamamlanıyor; anahtar yalnız hesabın klasöründe, izinler 0600 (Docker testi, sahte giriş sunucusu)
- [ ] `faustian mcp login <sunucu> --account <hesap> --device-code` MCP sunucu girişini ekransız yapıyor (test)
- [ ] `faustian tools install [claude|opencode|…]` ajan CLI'larını kullanıcı klasörüne kuruyor, sürümü ve sağlamayı denetliyor; root istemiyor (test)
- [ ] `faustian logs [-f] [--since]` servis günlüğünü systemd / launchd / Windows hizmetinde aynı biçimde okuyor (üç OS testi)
- [ ] Servis kendini güncelliyor: `faustian update apply` servis altında çalışırken turu bitiriyor, yeniden başlıyor, kuyruk kaybolmuyor (test)
- [ ] `faustian setup` ilk kurulumu adım adım yürütüyor: servis, hesap, araç, telefon eşleme (terminalde QR), bağlantı yolu (E2E)
