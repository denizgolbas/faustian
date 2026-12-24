---
id: cdm56e
parent: 37fmyg
order: my
title: "Deneme S6: faustian-term ile PTY ve giriş kartı"
status: todo
flags: [p0, hub, sonnet]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T07:54:00Z
rev: 3
size: S
---
Atılacak deneme kodu (ayrı, geçici bir depoda). portable-pty + alacritty_terminal ile bir hesabın giriş komutu küçük bir terminalde çalışır. Tur 2: PTY'ler hub'ın yanındaki Rust yan süreci `faustian-term`'de; sahibi olan süreç yeniden başlasa da terminal yaşar (plan/12 §4).

Kaynak: plan/00-master-plan.md §5 P0, S6 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/05-agents-terminal-hub.md. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 0,8 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **HUB-03** faustian-term spike'ı: portable-pty + alacritty_terminal, hub yeniden başlarken PTY yaşar — M, P0

Kaynak (tur 2): plan/12-round2-decisions.md; plan/05-agents-terminal-hub-deep.md.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay EA Claude (yedek: ravenbord). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), ravenbord hesabında; yazandan farklı model ve hesap.
- İş türü: bağımsız
- Bunu bekleyenler: faustian-term: terminaller hub'da, giriş kartı… (b02v7z); Kapı G0: yapıma geç / geçme (pekyk9)
- Dalga: 1 (P0)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] macOS, Windows ve Linux üzerinde giriş tamamlanıyor
- [ ] HUB-03: On macOS, Windows and Linux: open a shell, kill and restart the owner process, re-attach and see the screen snapshot plus new output; ConPTY under MSIX noted
