// Interface strings of the preview's browser cards (previewbrowser.js, media/browsercard.js), in
// English and Turkish. Kept apart from i18n.js, which merges them in, so the feature's words stay together.
module.exports = {
  en: {
    browserTitle: 'Browser', browserNew: 'New Browser', browserNewTip: 'Open a web page beside the chat',
    browserBack: 'Back', browserForward: 'Forward', browserReload: 'Reload', browserAddress: 'Type an address or search',
    browserCopy: 'Copy Address', browserShot: 'Screenshot To Chat', browserExternal: 'Open In Browser', browserClose: 'Close',
    browserBlank: 'New page', browserLoading: 'Loading…', browserFailed: 'The page did not load: {0}',
    browserCovered: 'The page is paused while something of the editor covers it.',
    browserFallback: 'Shown in a frame: some sites do not let themselves be shown this way. Use Open In Browser for those.',
    browserBadAddress: 'This is not a web address the preview can open: {0}', browserTooMany: 'This chat has as many browser cards as it can keep open; close one first.',
    browserShotAdded: 'Screenshot added to the message box: {0}', browserShotSaved: 'Screenshot saved to the Desktop: {0}', browserShotFailed: 'The screenshot could not be taken: {0}',
  },
  tr: {
    browserTitle: 'Tarayıcı', browserNew: 'Yeni Tarayıcı', browserNewTip: 'Sohbetin yanında bir web sayfası aç',
    browserBack: 'Geri', browserForward: 'İleri', browserReload: 'Yenile', browserAddress: 'Adres yazın ya da arayın',
    browserCopy: 'Adresi Kopyala', browserShot: 'Ekran Görüntüsünü Sohbete Ekle', browserExternal: 'Tarayıcıda Aç', browserClose: 'Kapat',
    browserBlank: 'Yeni sayfa', browserLoading: 'Yükleniyor…', browserFailed: 'Sayfa yüklenmedi: {0}',
    browserCovered: 'Editörden bir şey üstünü kapattığı için sayfa duraklatıldı.',
    browserFallback: 'Bir çerçevede gösteriliyor: bazı siteler böyle gösterilmeye izin vermez. Onları Tarayıcıda Aç ile açın.',
    browserBadAddress: 'Önizlemenin açabileceği bir web adresi değil: {0}', browserTooMany: 'Bu sohbette açık tutulabilecek kadar tarayıcı kartı var; önce birini kapatın.',
    browserShotAdded: 'Ekran görüntüsü mesaj kutusuna eklendi: {0}', browserShotSaved: 'Ekran görüntüsü Masaüstüne kaydedildi: {0}', browserShotFailed: 'Ekran görüntüsü alınamadı: {0}',
  },
};
