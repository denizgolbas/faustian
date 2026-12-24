---
id: cdm56e
parent: 37fmyg
order: my
title: "Deneme S6: faustian-term ile PTY ve giriş kartı"
status: accepted
flags: [p0, hub, sonnet]
createdBy: agent
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T15:53:36Z
rev: 10
account: claude-altay-ea-claude
effort: high
mode: auto
model: sonnet
reviewAccount: claude-ravenbord
reviewModel: opus
size: S
tool: claude
owner: agent cdm56e
pr: https://github.com/denizgolbas/faustian-v3/pull/6
---
Atılacak deneme kodu (ayrı, geçici bir depoda). portable-pty + alacritty_terminal ile bir hesabın giriş komutu küçük bir terminalde çalışır. Tur 2: PTY'ler hub'ın yanındaki Rust yan süreci `faustian-term`'de; sahibi olan süreç yeniden başlasa da terminal yaşar (plan/12 §4).

Kaynak: plan/00-master-plan.md §5 P0, S6 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/05-agents-terminal-hub.md. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 0,8 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **HUB-03** faustian-term spike'ı: portable-pty + alacritty_terminal, hub yeniden başlarken PTY yaşar — M, P0

Kaynak (tur 2): plan/12-round2-decisions.md; plan/05-agents-terminal-hub-deep.md.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımsız
- Bunu bekleyenler: Kapı G0: yapıma geç / geçme (pekyk9); faustian-term üretim: term.* işlemleri, ikili … (fpbz85)
- Dalga: 1 (P0) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] macOS, Windows ve Linux üzerinde giriş tamamlanıyor (sahte giriş aracıyla 3 OS'ta tamam; gerçek hesap girişi yapılmadı, bkz. spikes/cdm56e/RAPOR.md)
- [x] HUB-03: On macOS, Windows and Linux: open a shell, kill and restart the owner process, re-attach and see the screen snapshot plus new output; ConPTY under MSIX noted
