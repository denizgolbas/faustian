/* Uydurma veri. Gerçek kişi, makine, yol ya da sohbet yok. */
(function () {
  const { t } = F;
  const TOOLS = {
    cc: { name: 'Claude Code', mark: 'CC' },
    cx: { name: 'Codex', mark: 'CX' },
    gm: { name: 'Gemini CLI', mark: 'GM' },
    oc: { name: 'OpenCode', mark: 'OC' },
  };
  const ACCOUNTS = [
    { id: 'kc', name: t('Kişisel · Claude', 'Personal · Claude'), tool: 'cc', h5: 62, wk: 41, model: 'opus-5.5', reset: '21:40' },
    { id: 'ic', name: t('İş · Claude', 'Work · Claude'), tool: 'cc', h5: 18, wk: 33, model: 'sonnet-5.5', reset: '23:10' },
    { id: 'ix', name: t('İş · Codex', 'Work · Codex'), tool: 'cx', h5: 91, wk: 77, model: 'gpt-5-codex', reset: '19:50' },
    { id: 'gk', name: t('Kişisel · Gemini', 'Personal · Gemini'), tool: 'gm', h5: 12, wk: 9, model: 'gemini-3-pro', reset: '—' },
    { id: 'ds', name: t('DeepSeek · ücretsiz', 'DeepSeek · free'), tool: 'oc', h5: 0, wk: 0, model: 'deepseek-v4.1-flash-free', reset: '—', free: true },
  ];
  const acc = id => ACCOUNTS.find(a => a.id === id);
  // state: run | wait | q | sub | halt | limit | done | err | idle
  const CHATS = [
    { id: 'odeme', proj: 'kumbara', c: 'c1', ini: 'ÖA', name: t('Ödeme akışı', 'Checkout flow'), tool: 'cc', acc: 'kc', model: 'opus-5.5', effort: t('yüksek', 'high'), state: 'run', line: t('Düzenliyor sepet.ts', 'Editing sepet.ts'), wt: 'ajan/odeme-akisi', key: '⌘1', star: true },
    { id: 'test', proj: 'kumbara', c: 'c2', ini: 'TO', name: t('Test onarımı', 'Flaky test fix'), tool: 'cx', acc: 'ix', model: 'gpt-5-codex', effort: t('orta', 'medium'), state: 'wait', line: t('İzin istiyor · 2 dk', 'Needs permission · 2 min'), wt: 'ajan/test-onarimi', key: '⌘2', flag: true },
    { id: 'erisim', proj: 'kumbara', c: 'c3', ini: 'EP', name: t('Erişilebilirlik taraması', 'Accessibility pass'), tool: 'gm', acc: 'gk', model: 'gemini-3-pro', effort: t('orta', 'medium'), state: 'done', line: t('Bitti · 3 dosya incelenecek', 'Done · 3 files to review'), wt: 'main', key: '⌘3' },
    { id: 'belge', proj: 'kumbara', c: 'c5', ini: 'BG', name: t('Belge güncelleme', 'Docs refresh'), tool: 'cc', acc: 'ic', model: 'sonnet-5.5', effort: t('düşük', 'low'), state: 'sub', line: t('Alt işler yürütülüyor · 2', 'Sub-tasks running · 2'), wt: 'ajan/belge', key: '⌘4', subs: [
      { id: 'b1', c: 'c5', ini: 'b1', name: t('API sayfaları', 'API pages'), state: 'run' },
      { id: 'b2', c: 'c5', ini: 'b2', name: t('Örnek kodlar', 'Code samples'), state: 'wait' },
    ] },
    { id: 'bagimlilik', proj: 'kumbara', c: 'c6', ini: 'BY', name: t('Bağımlılık yükseltme', 'Dependency upgrade'), tool: 'cx', acc: 'ix', model: 'gpt-5-codex', effort: t('orta', 'medium'), state: 'limit', line: t('Limit doldu · 19:50\'de açılır', 'Limit reached · resets 19:50'), wt: 'ajan/bagimlilik', key: '⌘5' },
    { id: 'harita', proj: 'harita', c: 'c4', ini: 'HB', name: t('Harita bileşeni', 'Map component'), tool: 'oc', acc: 'ds', model: 'deepseek-v4.1-flash-free', effort: t('orta', 'medium'), state: 'run', line: t('Okuyor MapView.tsx', 'Reading MapView.tsx'), wt: 'ajan/harita', key: '⌘6' },
    { id: 'notlar', proj: 'harita', c: 'c8', ini: 'SN', name: t('Sürüm notları', 'Release notes'), tool: 'cc', acc: 'kc', model: 'sonnet-5.5', effort: t('düşük', 'low'), state: 'q', line: t('Soru soruyor', 'Asking a question'), wt: 'main', key: '⌘7' },
    { id: 'onbellek', proj: 'harita', c: 'c7', ini: 'KÖ', name: t('Karo önbelleği', 'Tile cache'), tool: 'cc', acc: 'ic', model: 'opus-5.5', effort: t('yüksek', 'high'), state: 'halt', line: t('Yarım kaldı · uygulama kapandı', 'Interrupted · app closed'), wt: 'ajan/karo', key: '⌘8', machine: 'ofis-linux' },
  ];
  for (const c of CHATS) { c.toolMark = TOOLS[c.tool].mark; c.toolName = TOOLS[c.tool].name; c.accName = acc(c.acc).name; }
  const PROJECTS = [
    { id: 'kumbara', name: 'kumbara', c: 'c2', mark: 'K', branch: 'main', path: '~/kod/kumbara' },
    { id: 'harita', name: 'harita-servisi', c: 'c3', mark: 'H', branch: 'main', path: '~/kod/harita-servisi' },
    { id: 'belge', name: 'belge-sitesi', c: 'c6', mark: 'B', branch: 'main', path: '~/kod/belge-sitesi' },
  ];
  const MACHINES = [
    { id: 'bu', name: t('Bu Mac', 'This Mac'), route: null },
    { id: 'ofis-linux', name: 'ofis-linux', route: 'iroh' },
  ];
  /** Durum adları (sahip, plan/16): bitti yalnız gerçekten bitince. */
  const STATE_TEXT = {
    run: () => t('Çalışıyor', 'Working'),
    wait: () => t('İzin istiyor', 'Needs permission'),
    q: () => t('Soru soruyor', 'Asking'),
    sub: () => t('Alt işler yürütülüyor', 'Sub-tasks running'),
    halt: () => t('Yarım kaldı', 'Interrupted'),
    limit: () => t('Limit doldu', 'Limit reached'),
    done: () => t('Bitti', 'Done'),
    err: () => t('Hata', 'Error'),
    idle: () => t('Boşta', 'Idle'),
  };
  // Çok veri durumu için ek sohbetler (uydurma).
  const MORE = [
    [t('Giriş sayfası', 'Sign-in page'), 'run'], [t('Bildirim servisi', 'Notification service'), 'done'], [t('Çeviri dosyaları', 'Translation files'), 'run'],
    [t('Veritabanı göçü', 'Database migration'), 'wait'], [t('Önbellek temizliği', 'Cache cleanup'), 'done'], [t('Grafik bileşeni', 'Chart component'), 'run'],
    [t('Hata kayıtları', 'Error logging'), 'halt'], [t('Arama dizini', 'Search index'), 'sub'], [t('Mobil menü', 'Mobile menu'), 'done'],
    [t('Ödeme webhook\'u', 'Payment webhook'), 'err'], [t('Yük testi', 'Load test'), 'limit'], [t('Tema renkleri', 'Theme colours'), 'done'],
    [t('CI hızlandırma', 'CI speed-up'), 'run'], [t('Kullanıcı ayarları', 'User settings'), 'q'], [t('Dosya yükleme', 'File upload'), 'run'],
    [t('PDF dışa aktarma', 'PDF export'), 'done'], [t('Oturum süresi', 'Session timeout'), 'run'], [t('Sayfalama', 'Pagination'), 'done'],
  ];
  const tools = ['cc', 'cx', 'gm', 'oc'];
  const MANY = MORE.map(([name, state], i) => {
    const words = F.stripTags(name).split(/\s+/);
    return { id: 'm' + i, proj: i % 3 === 0 ? 'belge' : i % 3 === 1 ? 'harita' : 'kumbara', c: 'c' + ((i % 8) + 1), ini: (words[0][0] + (words[1] ? words[1][0] : words[0][1])).toUpperCase(), name, tool: tools[i % 4], toolMark: TOOLS[tools[i % 4]].mark, toolName: TOOLS[tools[i % 4]].name, acc: 'kc', accName: acc('kc').name, model: 'sonnet-5.5', state, line: STATE_TEXT[state](), wt: 'ajan/' + i, key: null };
  });
  F.D = { TOOLS, ACCOUNTS, acc, CHATS, PROJECTS, MACHINES, STATE_TEXT, MANY, chat: id => CHATS.find(c => c.id === id), proj: id => PROJECTS.find(p => p.id === id) };
})();
