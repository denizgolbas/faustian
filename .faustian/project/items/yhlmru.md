---
id: yhlmru
parent: sks0er
order: "zzzzzzzzzzr"
title: "Windows: oturum ya da makine kapanırken hub'a haber gitmiyor (konsolsuz, ctrl_* gelmez)"
status: accepted
flags: [p2, hub, opus]
createdBy: agent Uşak 100 (koordinatör)
created: 2026-12-30T15:15:45Z
updated: 2026-12-31T04:00:00Z
rev: 3
account: claude-ravenbord
---
5bzzdj sırasında (dvvkc0 yazarı, 30 Ara) bulundu: Windows'ta hub `hub-client` start.rs:751'de DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW ile başlıyor; konsolu yok, ctrl_c / ctrl_close / ctrl_shutdown hiç gelmez. Oturum kapanırken ya da makine kapanırken hub'a haber gitmiyor, sistem en sonda öldürüyor; ajanlar ve terminaller düzgün kapanmıyor, açık yazmalar yarıda kalabilir.

- [x] Hub oturum sonu ve kapanışı haber alıyor (ör. WM_QUERYENDSESSION / WM_ENDSESSION alan gizli pencere, ya da eşdeğer); 5bzzdj'deki aynı durdurma yolu (~2 sn) çalışıyor
- [x] Kayıt dosyaları bu yolda tutarlı kalıyor (atomik yazma; test)
- [x] Test: Windows'ta oturum sonu iletisi benzetilince hub birkaç saniyede kapanıyor (eski hâlde kırmızı)
