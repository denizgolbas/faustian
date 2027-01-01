---
id: fpbz85
parent: b02v7z
order: "n"
title: "faustian-term üretim: term.* işlemleri, ikili çerçeveler, geri kaydırma, anlık görüntü"
status: accepted
flags: [p1, hub, ui, opus]
blockedBy: [cdm56e, zzweap]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-30T12:05:48Z
rev: 4
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenbord
reviewModel: sonnet
size: L
tool: claude
---
faustian-term: terminaller hub'da, giriş kartı ve terminal paneli maddesinin alt işi.

Alt işler:
- **HUB-33** faustian-term üretim: term.* işlemleri, ikili çerçeveler, geri kaydırma, anlık görüntü — L, P1; bağlı: HUB-03, HUB-13

Kaynak: üst madde (b02v7z); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — faustian-term alt işleri
- Önce bitmesi gerekenler: Deneme S6: faustian-term ile PTY ve giriş kartı (cdm56e); faustiand tel katmanı ve gözlem: çerçeveler, ş… (zzweap)
- Bunu bekleyenler: CLI daemon ve hub komutları: başsız kip, servi… (460n92); Hesap devri, çökme kurtarma ve yerinde güncell… (nn6yff); Sayfalama istemcilerde: telefon, sohbet adası,… (vax89e); Kapı G1: iç kullanım tamam (w8cq5q); Oturum açma kartı ve docker exec arka ucu (xxn13c)
- Dalga: 13 (P1) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] HUB-33: `term.*` ops per schema; snapshot for late attach; slow viewer → gap; kill tree on 3 OSes (koşu 52202634264, 3dc762aa: Windows pty 11/11, faustiand::term 12/12, giriş testleri yeşil, `a_sign_in_terminal_gets_its_tools_folder` dahil; Linux pty 16/16, faustiand::term 12/12, giriş yeşil; macOS yerelde pty 16/16, term 13/13)
- Sonraya (küçük): macOS 15'te pencere yeniden boyutlanınca kabuk sayfası sohbetlerin yerini (`chat_slots`) resize olayında eski stille ölçüp gönderiyor, sohbetler bir kare (~50 ms) yanlış yerde kalıyor; compat.js bir sonraki kareden (rAF) sonra ölçüp göndersin (gösterilen pencere probe'u, run 52241614901).
