---
id: ftzhrg
parent: sks0er
order: zzzzzzw
title: "Ses · Hub: dikkat durumu, bildirim yönlendirici, teslim kaydı ve CLI komutları"
status: todo
flags: [p1, ses, hub, cli, sonnet]
blockedBy: [srgfc4, ptvskp, et1qss, egt6g1]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T10:36:52Z
rev: 5
account: claude-altay-ea-claude
effort: high
mode: auto
model: sonnet
reviewAccount: claude-ravenbord
reviewModel: opus
size: M
tool: claude
---
Bir öğe tek kanaldan gider: sesle duyulan öğe için telefon bildirimi gitmez. Her yeni işlemin bir CLI komutu var.

Alt işler:
- **SES-07** Hub: dikkat durumu, bildirim yönlendirici, teslim kaydı (tek öğe tek kanal) — M, P1; bağlı: HUB-14, HUB-24
- **SES-17** `faustian voice …` ve `faustian attention` komutları, `ops_coverage` — S, P1; bağlı: SES-07, SES-08, CLI-1.2

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-ses/03-etkilesim-tasarimi.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Oturumları hub'a taşı (session.js, acp.js, age… (srgfc4); Oturum durum makinesi, izin kartları v3, kalıc… (ptvskp); Ses · faustian-voice istemcisi: voice rolü, ye… (et1qss); CLI çekirdeği: komut ağacı, çıktı katmanı, çık… (egt6g1)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 19 (P1) · süre: ~1,2 kişi-hafta (insan ölçeği) · **ajan ~26 saat** (aralık 10–64 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] SES-07: `attention.set` bütün istemcilerde görünür; sesle duyulan öğe için telefon bildirimi 0 (S-10); duyulmayan öğe 10 dk sonra telefona tek bildirim olarak gider.
- [ ] SES-17: Her yeni ses işleminin CLI komutu ve altın testi var; `ops_coverage` yeşil.
- [ ] Ses STT motoru (Apple / whisper.cpp / Vosk) ve TTS sesi Ayarlar'dan, `faustian voice engine` ile ve telefondan seçiliyor; kullanılan motor görünüyor; seçilen motor yoksa sessizce başkasına geçmiyor, söylüyor (test)
- [ ] Bildirim kanalları (masaüstü, telefon, ses, CLI olayları) kanal ve olay türü başına açılıp kapanıyor; UI ve CLI aynı değeri gösteriyor (test)
