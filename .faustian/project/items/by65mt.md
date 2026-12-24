---
id: by65mt
parent: vrgd9z
order: mnnnn
title: "Docker · Arayüz: editörde Docker sayfası (konteyner, imaj, volume, ağ, compose), canlı log ve istatistik; telefonda Docker görünümü"
status: todo
flags: [p2, ui, sonnet, dgw]
blockedBy: [zzkypd, d3yj51]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:58:00Z
updated: 2026-12-24T10:58:00Z
rev: 1
account: claude-retrocket
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-ravenboard
reviewModel: opus
size: M
tool: claude
---
d3yj51'in Docker ekranı v2'yi taşır; bu madde yeni işlemleri ve telefon görünümünü ekler. v2'nin 'Docker eklentilerini kur' komutunun v3'teki karşılığı bu yerleşik sayfadır.

Kapsadığı eşitlik satırları: DGW-02, DGW-03 (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-retrocket` (retrocket)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Docker · Hizmet genişletme: imaj, volume, ağ, … (zzkypd); İşler, Docker, Cihazlar ve Kullanım ekranları (d3yj51)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g)
- Dalga: 26 (P2) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/13 'Docker, Git ve worktree yönetimi birinci sınıf'; plan/17 §10 (Tur 4e). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Editörde Docker sayfası: konteyner, imaj, volume, ağ ve compose sekmeleri; canlı log ve istatistik; yıkıcı işlem onay kartı (E2E)
- [ ] Konteyner terminali seçilen yerde açılıyor (docker.terminalLocation) (E2E)
- [ ] Telefonda Docker görünümü: liste, log, yeniden başlat; yıkıcı işlem onay kartı (sahte telefon testi)
- [ ] Editör, CLI (`--json`), MCP ve telefon aynı hub işlemlerini kullanıyor; ekransız sunucuda (6nq8bx hattı) da çalışıyor (yüzey tablo testi)
