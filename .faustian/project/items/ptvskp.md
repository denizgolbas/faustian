---
id: ptvskp
parent: sks0er
order: zw
title: "Oturum durum makinesi, izin kartları v3, kalıcı kuyruk ve limit/bakiye"
status: todo
flags: [p1, hub, opus]
blockedBy: [b353bx, srhsf7]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:58:44Z
rev: 3
size: L
---
Açık durum makinesi (başlıyor, boşta, çalışıyor, izin, iptal, uyuyor, uyanıyor, engelli, hata, kapalı); izin kartları veri olarak, ilk yanıt kazanır; kuyruk hub yeniden başlasa da korunur; hesap limiti ya da bakiye bitince "engelli" durumu, sıfırlanınca yeniden deneme (CLI çıkış 12).

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,7 kişi-hafta):
- **HUB-23** Açık oturum durum makinesi ve v2 durum eşlemesi — M, P1; bağlı: HUB-14
- **HUB-24** İzin kartları v3: ask olayı, ilk cevap kazanır, decidedBy, iptal — M, P1; bağlı: HUB-23
- **HUB-25** Kuyruğun hub yeniden başlamasında korunması — S, P1; bağlı: HUB-16
- **HUB-26** Limit/bakiye hataları: blocked durumu, limit öğesi, sıfırlanınca yeniden dene — M, P1; bağlı: HUB-23

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/05-agents-terminal-hub-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay EA Claude (yedek: ravenbord). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Fable 5.2 (efor: high), ravenbord hesabında; yazandan farklı model ve hesap.
- İş türü: sıralı — hub çekirdek zinciri: Protokol crate'leri ve faustia → faustiand tel katmanı ve gözle → faustiand → Transkript deposu ve sayfalama → **bu iş**
- Önce bitmesi gerekenler: faustiand: oturumlar hub'a taşınır, UI protoko… (b353bx); Transkript deposu ve sayfalama: chat.subscribe… (srhsf7)
- Bunu bekleyenler: Ses · Güvenlik katları T0–T3, okuma-geri ve ka… (5j249t); Ses · Bitti cümlesi: "ne bitti, senden ne isti… (c5jpnq); Ses · Bekleyen sorular kuyruğu ve çok ajan özeti (e3zy5s); Ses · Hub: dikkat durumu, bildirim yönlendiric… (ftzhrg); Ses · İzin sorusu ve sesli cevap; tekrar, anla… (gg70kv); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 10 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] HUB-23: A table test per transition in §4.2 with the stub agent; wire mapping to v2 `state` strings tested
- [ ] HUB-24: Two clients answer at once → one decision and one "already answered"; stop cancels open cards; phone `ask` still works
- [ ] HUB-25: `kill -9` with 3 queued messages → after restart all 3 are sent in order; `onDone` senders told `restarted`
- [ ] HUB-26: Fixtures for Claude, Codex, DeepSeek errors map to `LimitInfo`; the queue is held; fake clock passes `resetsAt` → retry; CLI exits 12
