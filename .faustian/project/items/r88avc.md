---
id: r88avc
parent: gwwwkc
order: zzynnnn
title: "CLI v2 eşliği III-a: sohbet ve hesap komutları (geçmiş, arama, Notlar, devir, dosya, MCP yenile, varsayılan model, grup, Pano, adlar, yedek)"
status: todo
flags: [cli, p1, sonnet]
blockedBy: [hnka7x, erfmnc, zrwa3g, 7mbds8, j7br22, 9m2nc5]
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
plan/17 CLI sütununda karşılığı olmayan sohbet ve hesap özellikleri. Editörsüz tam Faustian kararı (plan/13) için her biri `--json` ve sabit çıkış kodlarıyla CLI'de olmalı.

Kapsadığı eşitlik satırları:  (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — kritik yolda
- Önce bitmesi gerekenler: Okuma komutları: status, chat list/show, perm … (hnka7x); Yönlendirme: chat send/start/stop/wait, --wait… (erfmnc); Hesaplar ve kullanım: account add/remove/login… (zrwa3g); Sohbet geçmişi, hızlı arama (⌘⌥J), Notlar ve y… (7mbds8); Hesaplar hizmeti faustiand'da: kartlar, kullan… (j7br22); Sohbet girdisi ve sohbet içi davranışlar: bıra… (9m2nc5)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 19 (CLI) · süre: ~2,0 kişi-hafta (insan ölçeği) · **ajan ~45 saat** (aralık 16–113 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/13 'Faustian editörsüz, yalnız CLI ile tam çalışır' ve 'Sunucuya yalnız CLI kurmak yeter'; plan/17 §9 CLI sütunu (Tur 4d). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] `faustian history`, `faustian chat search`, `faustian chat continue <eski>` geçmiş panelindekiyle aynı sonucu veriyor (altın test)
- [ ] `faustian notes list/show/edit/search` ve `faustian backup` / `restore` çalışıyor; gidiş-dönüş aynı (test)
- [ ] `faustian chat handover <sohbet> --account <hesap> --from summary|transcript` eski sohbeti kapatıyor (test)
- [ ] `faustian send --file <yol>` (HEIC → JPEG dahil), `send --now` (çalışan tura katılma), `faustian chat mcp-refresh`, `faustian chat wake` çalışıyor (sahte ajan)
- [ ] `faustian account default-model`, `account group`, `account refresh`, `faustian names style/custom`, `faustian board` (Pano) çalışıyor; hepsi `--json` şemasında (altın test)
- [ ] `faustian chat star|unstar|flag|unflag <sohbet>` ve `faustian chats --starred` çalışıyor; Link işlemi `chat.setFlag` ile telefon ve pencereyle aynı değer (CLI altın testi)
