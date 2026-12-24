---
id: ptvskp
parent: sks0er
order: zw
title: "Oturum durum makinesi, izin kartları v3, kalıcı kuyruk ve limit/bakiye"
status: todo
flags: [p1, hub, opus]
blockedBy: [srgfc4, drtzqw]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:39:44Z
rev: 7
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: L
tool: claude
---
Açık durum makinesi (başlıyor, boşta, çalışıyor, izin, iptal, uyuyor, uyanıyor, engelli, hata, kapalı); izin kartları veri olarak, ilk yanıt kazanır; kuyruk hub yeniden başlasa da korunur; hesap limiti ya da bakiye bitince "engelli" durumu, sıfırlanınca yeniden deneme (CLI çıkış 12).

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,7 kişi-hafta):
- **HUB-23** Açık oturum durum makinesi ve v2 durum eşlemesi — M, P1; bağlı: HUB-14
- **HUB-24** İzin kartları v3: ask olayı, ilk cevap kazanır, decidedBy, iptal — M, P1; bağlı: HUB-23
- **HUB-25** Kuyruğun hub yeniden başlamasında korunması — S, P1; bağlı: HUB-16
- **HUB-26** Limit/bakiye hataları: blocked durumu, limit öğesi, sıfırlanınca yeniden dene — M, P1; bağlı: HUB-23

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/05-agents-terminal-hub-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — hub çekirdek zinciri
- Önce bitmesi gerekenler: Oturumları hub'a taşı (session.js, acp.js, age… (srgfc4); Transkript deposu ve günlük (hafif/tam biçim, … (drtzqw)
- Bunu bekleyenler: Ses · Güvenlik katları T0–T3, okuma-geri ve ka… (5j249t); Ses · Bitti cümlesi: "ne bitti, senden ne isti… (c5jpnq); Ses · Bekleyen sorular kuyruğu ve çok ajan özeti (e3zy5s); Sohbet · Gerçek durumlar: alt işler, yarım kal… (forgt9) ve 3 madde daha
- Dalga: 15 (P1) · süre: ~2,8 kişi-hafta (insan ölçeği) · **ajan ~60 saat** (aralık 22–150 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] HUB-23: A table test per transition in §4.2 with the stub agent; wire mapping to v2 `state` strings tested
- [ ] HUB-24: Two clients answer at once → one decision and one "already answered"; stop cancels open cards; phone `ask` still works
- [ ] HUB-25: `kill -9` with 3 queued messages → after restart all 3 are sent in order; `onDone` senders told `restarted`
- [ ] HUB-26: Fixtures for Claude, Codex, DeepSeek errors map to `LimitInfo`; the queue is held; fake clock passes `resetsAt` → retry; CLI exits 12
- [ ] Olağan miktar aşılınca 'İzin verilsin mi?' (8 otomatik mesaj, saatte 30 mesaj, 4 bekleyen, 3 başlatma, iç içe başlatma, 50/200 madde) bilgisayarda ve telefonda soruluyor; 2 dk cevapsızlık reddediyor (v2 mcp-agents ve phone-ask testleri)
- [ ] Ajan 'olağan miktarları' (oto mesaj 8, saatte 30, bekleyen 4, başlatma 3, zincir 4, saatte 60 bilgisayarlar arası mesaj) limit kaydından okunuyor; Ayarlar, `faustian limit set` ya da MCP `set_limit` ile değişince yeniden başlatmadan uygulanıyor (test)
