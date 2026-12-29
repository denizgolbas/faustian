---
id: vrspw0
parent: sks0er
order: "zzzzzzzzzu"
title: "Ada yöneticisi bir ılık yedek sohbet adası tutar"
status: todo
createdBy: agent Uşak 100 (koordinatör)
created: 2026-12-29T13:36:44Z
updated: 2026-12-29T13:36:44Z
rev: 1
account: claude-retrocket
---
UI-S3.4'ün (psd1cs) kabulü buna bağlı. Ada yöneticisi, bir geçiş bitince arkada bir yedek sohbet adası (web süreci, sayfa, köprü hazır, sohbetsiz) açık tutar; bir sonraki geçişte sohbet bu yedeğe verilir. Ölçüm (Uşak 93, koşu 52510871500, macos-15 arm64, 5 iş × 5 tur): soğuk medyan 573,6 ms (10/25 ≤ 500), yedekle 360,7 ms (19/25 ≤ 500, en kötü 662,7). Yedeğin bedeli: web süreci 20,6–22,1 MB, makine toplamı +5,4–10,2 MB; hazır olması 182–574 ms.

- [ ] Bir geçiş bitince yedek ada açılır; sohbet geçişte yedeğe verilir ve yeni yedek arkadan kurulur (test)
- [ ] Yedek ada ada bütçesine sayılır; bellek sınırına yaklaşınca ilk kapanan odur (test)
- [ ] Yarım saniyeden kısa arayla iki geçişte ikincisi yedek yoksa bugünkü soğuk yoldan açılır, hata vermez (test)
- [ ] macos-15 arm64'te donuktan canlıya medyan ≤ 500 ms, uygulamanın kendisinde ölçülmüş
