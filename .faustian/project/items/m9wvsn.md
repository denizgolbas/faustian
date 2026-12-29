---
id: m9wvsn
parent: b353bx
order: t
title: ui rolü; pencere protokolünün kaldırılması
status: todo
flags: [p1, hub, opus]
blockedBy: [srgfc4]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T10:07:40Z
rev: 2
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: M
tool: claude
---
faustiand: oturumlar hub'a taşınır, UI protokolü v4 maddesinin alt işi.

Alt işler:
- **HUB-15** ui rolü; pencere protokolünün kaldırılması — M, P1; bağlı: HUB-14

Kaynak: üst madde (b353bx); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — faustiand alt işleri
- Önce bitmesi gerekenler: Oturumları hub'a taşı (session.js, acp.js, age… (srgfc4)
- Bunu bekleyenler: Bağlantı · faustian-net üretim: uç nokta, yere… (1kbrgt); CLI daemon ve hub komutları: başsız kip, servi… (460n92); Test T-1.3: v2 hub ve oturum testleri faustian… (j66e58); Sohbet · Sol listede yalnız sahibin sohbetleri… (kji5r2) ve 4 madde daha
- Dalga: 14 (P1) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] HUB-15: `role:'window'` gets `bye V3_OWNS`; every former window `answer` kind is a hub op; v2 Link CLI still works
  - v3 never served the window; `role:window` → `bye V3_OWNS` (crates/faustian-hub-wire/src/server.rs:443; #962, #975). v2 Link CLI: crates/faustian-hub-wire/tests/wire.rs `a_window_or_an_old_protocol_gets_bye_protocol` (role client → protocol 3), crates/faustiand/tests/link_hub.rs.
  - Every kind: crates/faustiand/tests/window_kinds.rs (#979, #983, #1001, #1003). Still Later: `file.list` (previews, fileList; maddesi yok), `file.read` (maddesi yok), `device.erase`/`device.delete` (va2qqd), `docker.` (va2qqd, zzkypd), `chat.reveal` (maddesi yok), `browser.` (n7aczp), `machine.` (machineAccounts, machineMark; 2fv6gv). Still Missing: moreItems (dvvkc0).
