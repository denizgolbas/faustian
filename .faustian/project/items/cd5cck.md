---
id: cd5cck
parent: sks0er
order: "zzzzzzzzzzt"
title: "GPUI metin alanı: dosya yapıştırınca yol yazılıyor (Windows), Linux'ta boş; tek davranış seçilmeli"
status: accepted
flags: [p3, editor, sonnet]
createdBy: agent Uşak 100 (koordinatör)
created: 2026-12-30T17:19:31Z
updated: 2026-12-31T12:00:00Z
rev: 2
account: claude-ravenbord
pr: 1282
---
y78ybh D3'te (2mwct1, 30 Ara) görüldü: Windows'ta panodaki dosya (CF_HDROP) GPUI alanına yapıştırılınca dosyanın yolu yazılıyor ("D:\a\_temp\ime-clip-820\yapıştırılan.txt"); RichEdit ve composer boş kalıyor. Linux'ta GPUI alanı boş. Sebep GPUI 0.3.0: ClipboardItem::text() metin yoksa dosya yollarına düşüyor (platform.rs:3427), Windows istemcisi CF_HDROP'u ExternalPaths okuyor. Editörde yolu yapıştırmak işe yarar (Zed ve VS Code öyle), ama tek satırlık alanlarda (arama, ad) beklenmez ve işletim sistemleri arasında fark var.

- [x] Karar yazıldı: editör tamponunda yol yapıştırılır mı, tek satırlık alanlarda boş mu kalır; üç işletim sisteminde aynı
- [x] Karar uygulandı; IME/pano matrisinde gpui uris hücresi üç işletim sisteminde aynı sonucu veriyor (EXPECTED_RED'den çıktı ya da referans güncellendi)
