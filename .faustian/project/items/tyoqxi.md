---
id: tyoqxi
parent: sks0er
order: zzzzzzzzd
title: "Ajan · Başlatırken model, efor, kip; hesap başına varsayılan model; DeepSeek ve logolar"
status: todo
flags: [p1, hub, cli, sonnet]
blockedBy: [srgfc4, m9wvsn, 63d8g9, hnka7x, s8svxg, erfmnc, 79sv81, rfmv8x, 7yk7kf, zrwa3g]
createdBy: agent Kayıkçı Nuri
draft: true
created: 2026-12-24T09:42:41Z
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
`start_agent`/CLI model, efor, kip alır; açık sohbetin modeli değişir. DeepSeek her zaman DeepSeek modeliyle (boş bakiyede ücretsiz model). DeepSeek kendi hesap seçeneği, anahtar kaydederken denenir. Yönlendiricide modelin sahibinin logosu.

Kaynak: plan/16-sahip-istekleri-beta22-tr.md (v2 beta.22'de yapılan sahip istekleri). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Oturumları hub'a taşı (session.js, acp.js, age… (srgfc4); ui rolü; pencere protokolünün kaldırılması (m9wvsn); v2 ile birlikte yaşama: Preview soket adları, … (63d8g9); Okuma komutları: status, chat list/show, perm … (hnka7x) ve 6 madde daha
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q); Seçici sözleşmesi: her otomatik seçimin elle s… (0tp3s2)
- Dalga: 16 (P1) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] start_agent model: sonnet, effort: low, mode: plan ile açılan sohbetin ilk turu bu üç değerle çalışıyor (sahte araç testi)
- [ ] Açık sohbetin modeli değiştirilince sonraki tur yeni modelle çalışıyor (test)
- [ ] Bakiyesi 0 olan DeepSeek hesabında sohbet opencode/deepseek-v4.1-flash-free ile açılıyor; başka modele düşme 0 (test)
- [ ] Geçersiz DeepSeek anahtarı kaydedilince hesap 'girişli' görünmüyor ve ne yapılacağını söyleyen ileti çıkıyor (birim testi)
- [ ] Yönlendirici sohbetlerinde modelin sahibinin logosu; Hesaplar'da her limit kendi satırında, tam genişlik çubukla (vendors testi, E2E)
- [ ] Hesabın varsayılan modeli yeni ajan seçicisinde, list_accounts'ta ve `faustian accounts --json`'da görünüyor; sohbet başlığı modelin varsayılandan mı elle mi geldiğini gösteriyor (E2E + CLI)
