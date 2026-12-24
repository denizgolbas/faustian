---
id: kji5r2
parent: sks0er
order: zzzzzzzzb
title: "Sohbet · Sol listede yalnız sahibin sohbetleri, alt ajanlar ve devirde kapanma"
status: todo
flags: [p1, ui, sonnet]
blockedBy: [srgfc4, m9wvsn, 63d8g9, nn6yff, g3y7t7, 6ywhky, d8514d]
createdBy: agent Kayıkçı Nuri
draft: true
created: 2026-12-24T09:42:41Z
updated: 2026-12-24T11:51:23Z
rev: 8
account: claude-ravenbord
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-ravenboard
reviewModel: opus
size: M
tool: claude
---
Ajanların açtığı sohbetler başlatanın altında kapalı durur; bekleyen alt sohbet işaretlenir; düz liste ayarı; `list_chats` ağacı. Devirden sonra eski sohbet kendiliğinden kapanır, kayıt yeni sohbetten erişilir.

Kaynak: plan/16-sahip-istekleri-beta22-tr.md (v2 beta.22'de yapılan sahip istekleri). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Oturumları hub'a taşı (session.js, acp.js, age… (srgfc4); ui rolü; pencere protokolünün kaldırılması (m9wvsn); v2 ile birlikte yaşama: Preview soket adları, … (63d8g9); Hesap devri, çökme kurtarma ve yerinde güncell… (nn6yff) ve 3 madde daha
- Bunu bekleyenler: CLI · Etkileşimli terminal arayüzü (TUI): sohb… (j2czny); Kapı G1: iç kullanım tamam (w8cq5q); Worktree · Başlangıç seçicisi (Aynı klasör / Y… (tn8v3t)
- Dalga: 18 (P1) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] 1 sahip sohbeti 2 alt ajan açınca sol listede 1 satır ve '2 alt ajan' yazıyor (E2E)
- [ ] İzin bekleyen alt sohbet 1 sn içinde zilde ve ana sohbet satırında işaretle görünüyor (E2E)
- [ ] Devirden sonra eski sohbet, yeni sohbet ilk turunu bitirince kapanıyor; bekleyen izin varsa izin cevaplanınca kapanıyor; kayıt silinmiyor (E2E)
- [ ] Düz liste ayarı açılınca bütün sohbetler tek seviyede; `list_chats` ağaç döndürüyor (birim testi)
- [ ] faustian.chats.flatList ayarı ve Ayarlar'daki anahtar düz listeyi her yerde geri getiriyor (chat-tree testi)
- [ ] Takip edilen (yıldızlı) sohbetler sol listenin en üstünde 'Takipte' grubunda; Önemli bayraklı sohbetler önce sıralanıyor; v2 beta.22 davranışıyla aynı (chat-tree testi)
