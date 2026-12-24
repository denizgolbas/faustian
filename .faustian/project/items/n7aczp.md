---
id: n7aczp
parent: zy2eac
order: lo
title: Ajan tarayıcısı tamam (8 araç)
status: todo
flags: [sonnet]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T10:36:52Z
rev: 6
account: claude-altay-ea-claude
effort: high
mode: auto
model: sonnet
reviewAccount: claude-ravenbord
reviewModel: opus
size: M
tool: claude
---
Sekiz MCP tarayıcı aracı CDP üzerinde; önizlemede ekran akışı; sohbet başına bellekte profil; kullanıcının oturumu asla kullanılmaz.

Kaynak: plan/00-master-plan.md §5 P2 madde 4 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/05-agents-terminal-hub.md §5. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımsız
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); CLI cihaz, Docker, ajan tarayıcısı ve önizleme… (rc0bns)
- Dalga: 23 (P2) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Sekiz aracın hepsi üç sistemde çalışıyor
- [ ] Chrome yoksa onayla Chrome for Testing indiriliyor
- [ ] Tarayıcı kartları ve ajanın sohbet önizlemesinde sayfa açıp okuması v2 ile aynı (agent-browser, preview-browser testleri)
- [ ] Ajan tarayıcısı ya da önizleme: sohbet başına seçilebiliyor (browser.agents), kullanılan görünüyor; CLI ve MCP'den de okunup değişiyor (test)
