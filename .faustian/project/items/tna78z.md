---
id: tna78z
parent: vrgd9z
order: mnnnnnnn
title: "Git · Editör: kaynak denetimi paneli, log grafiği, blame, üç yönlü çakışma ekranı ve 'ajana çöz', sohbet başına değişiklik özeti"
status: todo
flags: [p2, editor, sonnet, dgw]
blockedBy: [c2yqgm, m9v7bv, p7tnh0]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:58:00Z
updated: 2026-12-24T10:58:00Z
rev: 1
account: claude-ravenbord
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: L
tool: claude
---
Editörde git arayüzü. m9v7bv dal görünümünü ve dosya geçmişini taşır; p7tnh0 yan yana farkı. Bu madde stage/commit paneli, log grafiği, blame, üç yönlü çakışma ekranı ve sohbet başına değişiklik özetini ekler.

Kapsadığı eşitlik satırları: DGW-10, DGW-11 (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — kritik yolda
- Önce bitmesi gerekenler: Git · Hizmet ve CLI: durum, fark, hunk stage, … (c2yqgm); Kod alanı eşliği: Kod başlığı, dal görünümü, d… (m9v7bv); Yan yana diff, ajan işaretleri ve satır içi ça… (p7tnh0)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g)
- Dalga: 33 (P2) · süre: ~2,0 kişi-hafta (insan ölçeği) · **ajan ~45 saat** (aralık 16–113 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/13 'Docker, Git ve worktree yönetimi birinci sınıf'; plan/17 §10 (Tur 4e). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Kaynak denetimi paneli: durum, hunk stage, commit, amend, dal değiştirme (E2E)
- [ ] Log grafiği ve blame satır başında yazar ve commit gösteriyor (E2E)
- [ ] Üç yönlü çakışma ekranı çakışmayı çözüyor; 'Ajana çöz' düğmesi çakışmayı sohbete veriyor ve sonucu inceleme olarak getiriyor (sahte ajan)
- [ ] Sohbet başına değişiklik özeti: ajanın bu turda değiştirdiği dosyalar, dosya dosya kabul / geri al (E2E)
