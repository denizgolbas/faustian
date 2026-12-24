---
id: btdpg3
parent: sks0er
order: zzzzzzzzz
title: "Ajan araçları ve girişler: bağdaştırıcılar, hesap başına tarayıcı profili, MCP sunucu girişleri"
status: todo
flags: [p1, hub, opus]
blockedBy: [j7br22, xxn13c]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:24:03Z
updated: 2026-12-24T10:52:21Z
rev: 2
account: claude-altay-ea-claude
effort: high
mode: acceptEdits
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: M
tool: claude
---
v2 her sekmede Claude Code, Codex, Gemini CLI, Grok, OpenCode, DeepSeek ve Antigravity çalıştırabiliyor (ürün özelliği; bu planın kendi ajanları yalnız Claude ve DeepSeek kullanır). Giriş sayfaları hesap başına ayrı tarayıcı profilinde (~/.faustian/browser) açılıyor; MCP sunucu girişleri hesap başına. Kimlik bilgisi işi olduğu için acceptEdits.

Kapsadığı eşitlik satırları: SOH-01, HES-06, HES-07, HES-08 (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: bağımlı
- Önce bitmesi gerekenler: Hesaplar hizmeti faustiand'da: kartlar, kullan… (j7br22); Oturum açma kartı ve docker exec arka ucu (xxn13c)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q); CLI · Ekransız sunucu: hesap ekleme (cihaz kod… (90xbrh)
- Dalga: 15 (P1) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/17-v2-v3-esitlik-denetimi-tr.md (Tur 4). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Her araç için sahte araçla sohbet açılıyor, mesaj ve izin kartı çalışıyor (v2 session ve stub-agent testleri faustiand'a karşı)
- [ ] Giriş, hesabın kendi tarayıcı profilinde açılıyor; Claude e-posta önerisi ve Codex cihaz kodu akışı v2 ile aynı (test)
- [ ] MCP sunucu girişi hesap başına: girişli / girişsiz / süresi dolmuş görünüyor; Giriş yap, Yeniden giriş, Çıkış çalışıyor (test)
- [ ] Bağdaştırıcıları kur komutu eksik araçları kuruyor; OpenCode ücretsiz modellerle girişsiz açılıyor (opencode-signin testi)
