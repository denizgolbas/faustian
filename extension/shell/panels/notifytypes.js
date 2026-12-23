// Which notifications go where: per kind of event, the bell on this computer (masaüstü), the phone
// and a sound (17-ayarlar "Bildirim türleri", 15-bildirimler's phone switch). The bell follows the
// desktop column now; the phone and sound columns are kept as chosen, for when they are sent.
const KEY = 'faustian.shell.notifyTypes';
/** The kinds, as the bell names its rows (shell/panels/bell.js), with their words. */
const EVENTS = [
  ['perm', 'İzin istedi'],
  ['question', 'Soru sordu'],
  ['review', 'İnceleme bekliyor'],
  ['job', 'Bir iş çalışması seni bekliyor'],
  ['done', 'Bitti'],
  ['error', 'Hata, oturum düştü'],
  ['limit', 'Hesap doldu'],
  ['notice', 'Düzenleyiciden bildirim'],
];
const WAYS = ['desktop', 'phone', 'sound'];
const DEFAULTS = {
  perm: { desktop: true, phone: true, sound: true },
  question: { desktop: true, phone: true, sound: false },
  review: { desktop: true, phone: false, sound: false },
  job: { desktop: true, phone: false, sound: false },
  error: { desktop: true, phone: true, sound: false },
  limit: { desktop: true, phone: false, sound: false },
  done: { desktop: true, phone: false, sound: false },
  notice: { desktop: true, phone: false, sound: false },
};

/** The table as kept, every cell a boolean (the defaults where none was chosen). */
function read(store) {
  const raw = (store && store.get(KEY)) || {};
  const out = {};
  for (const [k] of EVENTS) {
    const row = raw && typeof raw[k] === 'object' && raw[k] ? raw[k] : {};
    out[k] = {};
    for (const w of WAYS) { out[k][w] = typeof row[w] === 'boolean' ? row[w] : DEFAULTS[k][w]; }
  }
  return out;
}

/** One cell changed; false when the kind or the way is not known. */
function set(store, kind, way, on) {
  if (!DEFAULTS[kind] || !WAYS.includes(way) || typeof on !== 'boolean') { return false; }
  const t = read(store);
  t[kind][way] = on;
  if (store) { store.update(KEY, t); }
  return true;
}

/** "İzin ve hatalar telefona da gitsin": the phone cells of permissions and errors together. */
const phoneOn = (t) => t.perm.phone && t.error.phone;
function setPhone(store, on) { set(store, 'perm', 'phone', on); return set(store, 'error', 'phone', on); }

module.exports = { KEY, EVENTS, WAYS, DEFAULTS, read, set, phoneOn, setPhone };
